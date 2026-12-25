#![allow(dead_code)] // manifest loading lands with the out-of-process plugin host.

//! Plugin manifests and capability grants.

use super::core::Capability;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    io::{self, BufRead, BufReader, BufWriter, Write},
    path::{Component, Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    time::Duration,
};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct PluginManifest {
    pub id: String,
    pub version: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default, alias = "entry")]
    pub entrypoint: Option<String>,
}
impl PluginManifest {
    pub fn validate(&self) -> Result<(), ManifestError> {
        if !is_identifier(&self.id) {
            return Err(ManifestError::InvalidId);
        }
        if self.version.trim().is_empty() {
            return Err(ManifestError::MissingVersion);
        }
        if self
            .entrypoint
            .as_deref()
            .is_some_and(|path| path.trim().is_empty())
        {
            return Err(ManifestError::EmptyEntrypoint);
        }
        for capability in &self.capabilities {
            if parse_capability(capability).is_none() {
                return Err(ManifestError::UnknownCapability(capability.clone()));
            }
        }
        Ok(())
    }

    /// Resolve an entrypoint without allowing it to escape the plugin
    /// directory. The host, not the plugin, owns this path decision.
    pub fn entrypoint_path(&self, plugin_dir: &Path) -> Result<PathBuf, ManifestError> {
        let entrypoint = self
            .entrypoint
            .as_deref()
            .ok_or(ManifestError::MissingEntrypoint)?;
        let path = Path::new(entrypoint);
        if path.is_absolute()
            || path.components().any(|component| {
                matches!(
                    component,
                    Component::ParentDir | Component::RootDir | Component::Prefix(_)
                )
            })
        {
            return Err(ManifestError::EntrypointTraversal);
        }
        let candidate = plugin_dir.join(path);
        if !candidate.is_file() {
            return Err(ManifestError::EntrypointNotFound);
        }
        Ok(candidate)
    }

    pub fn requested_capabilities(&self) -> BTreeSet<Capability> {
        self.capabilities
            .iter()
            .filter_map(|capability| parse_capability(capability))
            .collect()
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManifestError {
    InvalidId,
    MissingVersion,
    EmptyEntrypoint,
    MissingEntrypoint,
    EntrypointTraversal,
    EntrypointNotFound,
    UnknownCapability(String),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilityGrant {
    granted: BTreeSet<Capability>,
}

pub const PROTOCOL_VERSION: u16 = 1;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PluginMessage {
    Hello {
        protocol: u16,
        manifest: PluginManifest,
    },
    Call {
        id: u64,
        capability: String,
        method: String,
        payload: Value,
    },
    Result {
        id: u64,
        payload: Value,
    },
    Error {
        id: Option<u64>,
        code: String,
        message: String,
    },
    Shutdown,
}

pub fn validate_hello(message: &PluginMessage) -> Result<&PluginManifest, ProtocolError> {
    let PluginMessage::Hello { protocol, manifest } = message else {
        return Err(ProtocolError::ExpectedHello);
    };
    if *protocol != PROTOCOL_VERSION {
        return Err(ProtocolError::VersionMismatch(*protocol));
    }
    manifest
        .validate()
        .map_err(ProtocolError::InvalidManifest)?;
    Ok(manifest)
}

pub fn authorize_call(
    grant: &CapabilityGrant,
    message: &PluginMessage,
) -> Result<(), ProtocolError> {
    let PluginMessage::Call { capability, .. } = message else {
        return Err(ProtocolError::ExpectedCall);
    };
    let capability = parse_capability(capability)
        .ok_or_else(|| ProtocolError::UnknownCapability(capability.clone()))?;
    if grant.allows(capability) {
        Ok(())
    } else {
        Err(ProtocolError::Denied(capability))
    }
}

#[derive(Clone, Debug)]
pub struct PluginSession {
    manifest: PluginManifest,
    grant: CapabilityGrant,
    closed: bool,
}

/// Newline-delimited JSON transport for an out-of-process plugin.
pub struct PluginProcess {
    child: Child,
    stdin: BufWriter<ChildStdin>,
    responses: Receiver<io::Result<PluginMessage>>,
}

pub struct PluginSupervisor {
    process: PluginProcess,
    session: PluginSession,
    next_request: u64,
}

#[derive(Debug)]
pub enum SupervisorError {
    Io(io::Error),
    Protocol(ProtocolError),
    Plugin { code: String, message: String },
    UnexpectedResponse { expected: u64, received: u64 },
    ProcessExited { code: Option<i32> },
}

impl std::fmt::Display for SupervisorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "plugin I/O: {error}"),
            Self::Protocol(error) => write!(f, "plugin protocol: {error:?}"),
            Self::Plugin { code, message } => write!(f, "plugin {code}: {message}"),
            Self::UnexpectedResponse { expected, received } => {
                write!(f, "plugin response id {received}, expected {expected}")
            }
            Self::ProcessExited { code } => write!(f, "plugin exited (code {code:?})"),
        }
    }
}
impl std::error::Error for SupervisorError {}

impl PluginSupervisor {
    pub fn launch_from_manifest(
        plugin_dir: &Path,
        args: &[&str],
        manifest: PluginManifest,
        allowed: impl IntoIterator<Item = Capability>,
    ) -> Result<Self, SupervisorError> {
        manifest
            .validate()
            .map_err(ProtocolError::InvalidManifest)
            .map_err(SupervisorError::Protocol)?;
        let program = manifest
            .entrypoint_path(plugin_dir)
            .map_err(ProtocolError::InvalidManifest)
            .map_err(SupervisorError::Protocol)?;
        Self::launch(&program, args, manifest, allowed)
    }

    pub fn launch(
        program: &std::path::Path,
        args: &[&str],
        manifest: PluginManifest,
        allowed: impl IntoIterator<Item = Capability>,
    ) -> Result<Self, SupervisorError> {
        manifest
            .validate()
            .map_err(ProtocolError::InvalidManifest)
            .map_err(SupervisorError::Protocol)?;
        let mut process = PluginProcess::spawn(program, args).map_err(SupervisorError::Io)?;
        process
            .send(&PluginMessage::Hello {
                protocol: PROTOCOL_VERSION,
                manifest: manifest.clone(),
            })
            .map_err(SupervisorError::Io)?;
        let session = PluginSession::handshake(
            &PluginMessage::Hello {
                protocol: PROTOCOL_VERSION,
                manifest,
            },
            allowed,
        )
        .map_err(SupervisorError::Protocol)?;
        Ok(Self {
            process,
            session,
            next_request: 1,
        })
    }

    pub fn call(
        &mut self,
        capability: &str,
        method: &str,
        payload: Value,
    ) -> Result<Value, SupervisorError> {
        self.ensure_running()?;
        let id = self.next_request;
        self.next_request = self
            .next_request
            .checked_add(1)
            .ok_or_else(|| SupervisorError::Io(io::Error::other("plugin request id overflow")))?;
        let message = PluginMessage::Call {
            id,
            capability: capability.into(),
            method: method.into(),
            payload,
        };
        self.session
            .authorize(&message)
            .map_err(SupervisorError::Protocol)?;
        self.process.send(&message).map_err(SupervisorError::Io)?;
        match self
            .process
            .receive_timeout(Duration::from_secs(30))
            .map_err(SupervisorError::Io)?
        {
            PluginMessage::Result {
                id: received,
                payload,
            } if received == id => Ok(payload),
            PluginMessage::Result { id: received, .. } => {
                Err(SupervisorError::UnexpectedResponse {
                    expected: id,
                    received,
                })
            }
            PluginMessage::Error { code, message, .. } => {
                Err(SupervisorError::Plugin { code, message })
            }
            _ => Err(SupervisorError::Protocol(ProtocolError::ExpectedCall)),
        }
    }

    pub fn shutdown(&mut self) -> Result<(), SupervisorError> {
        if self.session.is_closed() {
            return Ok(());
        }
        if self
            .process
            .try_wait()
            .map_err(SupervisorError::Io)?
            .is_some()
        {
            self.session.closed = true;
            return Ok(());
        }
        self.session
            .authorize(&PluginMessage::Shutdown)
            .map_err(SupervisorError::Protocol)?;
        self.process
            .send(&PluginMessage::Shutdown)
            .map_err(SupervisorError::Io)
    }

    pub fn is_running(&mut self) -> Result<bool, SupervisorError> {
        self.process
            .try_wait()
            .map(|status| status.is_none())
            .map_err(SupervisorError::Io)
    }

    fn ensure_running(&mut self) -> Result<(), SupervisorError> {
        match self.process.try_wait().map_err(SupervisorError::Io)? {
            Some(status) => Err(SupervisorError::ProcessExited {
                code: status.code(),
            }),
            None => Ok(()),
        }
    }

    pub fn manifest(&self) -> &PluginManifest {
        self.session.manifest()
    }
}

impl PluginProcess {
    pub fn spawn(program: &std::path::Path, args: &[&str]) -> io::Result<Self> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let stdin = BufWriter::new(
            child
                .stdin
                .take()
                .ok_or_else(|| io::Error::other("plugin stdin unavailable"))?,
        );
        let stdout = BufReader::new(
            child
                .stdout
                .take()
                .ok_or_else(|| io::Error::other("plugin stdout unavailable"))?,
        );
        let (sender, responses) = mpsc::sync_channel(8);
        std::thread::Builder::new()
            .name("nuxshot-plugin-reader".into())
            .spawn(move || {
                let mut stdout = stdout;
                loop {
                    let mut line = String::new();
                    let result = match stdout.read_line(&mut line) {
                        Ok(0) => Err(io::Error::new(
                            io::ErrorKind::UnexpectedEof,
                            "plugin exited",
                        )),
                        Ok(_) => serde_json::from_str(line.trim_end()).map_err(io::Error::other),
                        Err(error) => Err(error),
                    };
                    let stop = result.is_err();
                    if sender.send(result).is_err() || stop {
                        break;
                    }
                }
            })
            .map_err(io::Error::other)?;
        Ok(Self {
            child,
            stdin,
            responses,
        })
    }

    pub fn send(&mut self, message: &PluginMessage) -> io::Result<()> {
        serde_json::to_writer(&mut self.stdin, message).map_err(io::Error::other)?;
        self.stdin.write_all(b"\n")?;
        self.stdin.flush()
    }

    pub fn receive(&mut self) -> io::Result<PluginMessage> {
        self.responses.recv().map_err(|_| {
            io::Error::new(io::ErrorKind::UnexpectedEof, "plugin response reader exited")
        })?
    }

    pub fn receive_timeout(&mut self, timeout: Duration) -> io::Result<PluginMessage> {
        match self.responses.recv_timeout(timeout) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => {
                Err(io::Error::new(io::ErrorKind::TimedOut, "plugin response timeout"))
            }
            Err(RecvTimeoutError::Disconnected) => Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "plugin response reader exited",
            )),
        }
    }

    pub fn try_wait(&mut self) -> io::Result<Option<std::process::ExitStatus>> {
        self.child.try_wait()
    }
}

impl Drop for PluginProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl PluginSession {
    pub fn handshake(
        message: &PluginMessage,
        allowed: impl IntoIterator<Item = Capability>,
    ) -> Result<Self, ProtocolError> {
        let manifest = validate_hello(message)?.clone();
        Ok(Self {
            grant: CapabilityGrant::least_privilege(&manifest, allowed),
            manifest,
            closed: false,
        })
    }

    pub fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
    pub fn grant(&self) -> &CapabilityGrant {
        &self.grant
    }
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn authorize(&mut self, message: &PluginMessage) -> Result<(), ProtocolError> {
        if self.closed {
            return Err(ProtocolError::Closed);
        }
        if matches!(message, PluginMessage::Shutdown) {
            self.closed = true;
            return Ok(());
        }
        authorize_call(&self.grant, message)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProtocolError {
    ExpectedHello,
    ExpectedCall,
    VersionMismatch(u16),
    InvalidManifest(ManifestError),
    UnknownCapability(String),
    Denied(Capability),
    Closed,
}
impl CapabilityGrant {
    pub fn allow(capabilities: impl IntoIterator<Item = Capability>) -> Self {
        Self {
            granted: capabilities.into_iter().collect(),
        }
    }

    pub fn least_privilege(
        manifest: &PluginManifest,
        allowed: impl IntoIterator<Item = Capability>,
    ) -> Self {
        let allowed = allowed.into_iter().collect::<BTreeSet<_>>();
        Self {
            granted: manifest
                .requested_capabilities()
                .intersection(&allowed)
                .copied()
                .collect(),
        }
    }
    pub fn allows(&self, capability: Capability) -> bool {
        self.granted.contains(&capability)
    }
    pub fn iter(&self) -> impl Iterator<Item = Capability> + '_ {
        self.granted.iter().copied()
    }
}
fn is_identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}
fn parse_capability(value: &str) -> Option<Capability> {
    Some(match value {
        "screen-capture" => Capability::ScreenCapture,
        "window-capture" => Capability::WindowCapture,
        "global-shortcuts" => Capability::GlobalShortcuts,
        "clipboard" => Capability::Clipboard,
        "notifications" => Capability::Notifications,
        "tray" => Capability::Tray,
        "filesystem" => Capability::FileSystem,
        _ => return None,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn manifest(capabilities: &[&str]) -> PluginManifest {
        PluginManifest {
            id: "io.example.plugin".into(),
            version: "1.0.0".into(),
            capabilities: capabilities.iter().map(|v| (*v).into()).collect(),
            entrypoint: None,
        }
    }
    #[test]
    fn grant_is_intersection_not_union() {
        let grant = CapabilityGrant::least_privilege(
            &manifest(&["screen-capture", "filesystem"]),
            [Capability::ScreenCapture],
        );
        assert!(grant.allows(Capability::ScreenCapture));
        assert!(!grant.allows(Capability::FileSystem));
    }
    #[test]
    fn manifest_rejects_unknown_capability() {
        assert_eq!(
            manifest(&["camera"]).validate().unwrap_err(),
            ManifestError::UnknownCapability("camera".into())
        );
    }

    #[test]
    fn manifest_entrypoint_cannot_escape_plugin_directory() {
        let directory = tempfile::tempdir().unwrap();
        let entrypoint = directory.path().join("plugin");
        std::fs::write(&entrypoint, b"#!/bin/sh\n").unwrap();
        let mut plugin = manifest(&[]);
        plugin.entrypoint = Some("plugin".into());
        assert_eq!(
            plugin.entrypoint_path(directory.path()).unwrap(),
            entrypoint
        );
        plugin.entrypoint = Some("../outside".into());
        assert_eq!(
            plugin.entrypoint_path(directory.path()).unwrap_err(),
            ManifestError::EntrypointTraversal
        );
    }

    #[test]
    fn protocol_round_trip_and_capability_gate() {
        let manifest = manifest(&["screen-capture"]);
        let hello = PluginMessage::Hello {
            protocol: PROTOCOL_VERSION,
            manifest,
        };
        let encoded = serde_json::to_string(&hello).unwrap();
        let decoded: PluginMessage = serde_json::from_str(&encoded).unwrap();
        let manifest = validate_hello(&decoded).unwrap();
        let grant = CapabilityGrant::least_privilege(manifest, [Capability::ScreenCapture]);
        let call = PluginMessage::Call {
            id: 7,
            capability: "screen-capture".into(),
            method: "capture".into(),
            payload: Value::Null,
        };
        assert!(authorize_call(&grant, &call).is_ok());
    }

    #[test]
    fn protocol_denies_ungranted_call() {
        let grant = CapabilityGrant::allow([]);
        let call = PluginMessage::Call {
            id: 7,
            capability: "screen-capture".into(),
            method: "capture".into(),
            payload: Value::Null,
        };
        assert_eq!(
            authorize_call(&grant, &call),
            Err(ProtocolError::Denied(Capability::ScreenCapture))
        );
    }

    #[test]
    fn session_lifecycle_closes_explicitly() {
        let hello = PluginMessage::Hello {
            protocol: PROTOCOL_VERSION,
            manifest: manifest(&["screen-capture"]),
        };
        let mut session = PluginSession::handshake(&hello, [Capability::ScreenCapture]).unwrap();
        assert!(!session.is_closed());
        session.authorize(&PluginMessage::Shutdown).unwrap();
        assert!(session.is_closed());
        assert_eq!(
            session.authorize(&PluginMessage::Call {
                id: 1,
                capability: "screen-capture".into(),
                method: "capture".into(),
                payload: Value::Null
            }),
            Err(ProtocolError::Closed)
        );
    }

    #[cfg(unix)]
    #[test]
    fn supervisor_round_trips_one_process_call() {
        let script = r#"read line; printf '%s\n' '{"type":"result","id":1,"payload":{"ok":true}}'"#;
        let mut supervisor = PluginSupervisor::launch(
            std::path::Path::new("/bin/sh"),
            &["-c", script],
            manifest(&["screen-capture"]),
            [Capability::ScreenCapture],
        )
        .unwrap();
        assert_eq!(
            supervisor
                .call("screen-capture", "capture", Value::Null)
                .unwrap(),
            serde_json::json!({"ok": true})
        );
    }
}
