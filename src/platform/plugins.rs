#![allow(dead_code)] // manifest loading lands with the out-of-process plugin host.

//! Plugin manifests and capability grants.

use super::core::Capability;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct PluginManifest {
    pub id: String,
    pub version: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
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
    UnknownCapability(String),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilityGrant {
    granted: BTreeSet<Capability>,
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
}
