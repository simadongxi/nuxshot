//! macOS providers using the system capture, pasteboard and shell bridges.

use super::{
    core::{
        CaptureRequest, CaptureTarget, CapturedFrame, DisplayInfo, PixelBuffer, PlatformError,
        Point, ShortcutBinding, UserPaths,
    },
    sdk::{CaptureProvider, ClipboardProvider, DesktopServices, ShortcutProvider},
};
use crate::graphics::Image;
use std::{
    env,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
use tempfile::NamedTempFile;

fn frame(path: &Path, source: &str) -> Result<CapturedFrame, PlatformError> {
    let image = Image::load(path).map_err(|error| PlatformError::Unavailable(error.to_string()))?;
    Ok(CapturedFrame {
        pixels: PixelBuffer::new(image.w as u32, image.h as u32, image.pixels().to_vec())?,
        origin: Point::default(),
        scale: 1.,
        source: source.into(),
    })
}

pub struct MacOsCapture;
impl CaptureProvider for MacOsCapture {
    fn id(&self) -> &'static str {
        "macos-screencapture"
    }
    fn displays(&self) -> Result<Vec<DisplayInfo>, PlatformError> {
        Err(PlatformError::Unsupported("macOS display enumeration"))
    }
    fn capture(&self, request: CaptureRequest) -> Result<CapturedFrame, PlatformError> {
        let file =
            NamedTempFile::new().map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        let mut command = Command::new("screencapture");
        command.args(["-x", "-t", "png"]);
        if !matches!(request.target, CaptureTarget::Desktop) {
            command.arg("-i");
        }
        let status = command.arg(file.path()).status().map_err(|error| {
            PlatformError::Unavailable(format!("screencapture unavailable: {error}"))
        })?;
        if !status.success() {
            return Err(PlatformError::UserCancelled);
        }
        frame(file.path(), "macos/screencapture")
    }
}

pub struct MacOsClipboard;
impl ClipboardProvider for MacOsClipboard {
    fn id(&self) -> &'static str {
        "macos-pasteboard"
    }
    fn read_image(&self) -> Result<Option<PixelBuffer>, PlatformError> {
        let output = Command::new("pbpaste")
            .args(["-Prefer", "png"])
            .output()
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        if !output.status.success() || output.stdout.is_empty() {
            return Ok(None);
        }
        let mut file =
            NamedTempFile::new().map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        file.write_all(&output.stdout)
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        Ok(Some(frame(file.path(), "macos/pasteboard")?.pixels))
    }
    fn write_image(&self, image: &PixelBuffer) -> Result<(), PlatformError> {
        let image = Image::from_bytes(image.width as i32, image.height as i32, &image.rgba)
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        let file =
            NamedTempFile::new().map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        image
            .save(file.path())
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        let path = file.path().to_string_lossy().replace('"', "\\\"");
        let script = format!("set the clipboard to (read (POSIX file \"{path}\") as «class PNGf»)");
        let status = Command::new("osascript")
            .args(["-e", &script])
            .status()
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::Unavailable("无法写入 macOS 剪贴板".into()))
        }
    }
    fn write_text(&self, value: &str) -> Result<(), PlatformError> {
        let mut child = Command::new("pbcopy")
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        child
            .stdin
            .take()
            .ok_or(PlatformError::Unavailable(
                "pbcopy stdin unavailable".into(),
            ))?
            .write_all(value.as_bytes())
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        let status = child
            .wait()
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::Unavailable("无法写入 macOS 剪贴板".into()))
        }
    }
}

pub struct MacOsShortcuts;
impl ShortcutProvider for MacOsShortcuts {
    fn id(&self) -> &'static str {
        "macos-global-hotkeys"
    }
    fn register(&self, _: &[ShortcutBinding]) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(
            "macOS global hotkeys need an event tap",
        ))
    }
}

pub struct MacOsDesktop;
impl DesktopServices for MacOsDesktop {
    fn paths(&self) -> Result<UserPaths, PlatformError> {
        let home = env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .ok_or(PlatformError::Unavailable("未设置 HOME".into()))?;
        Ok(UserPaths {
            config_dir: home.join("Library/Preferences"),
            data_dir: home.join("Library/Application Support/NuxShot"),
            pictures_dir: home.join("Pictures"),
        })
    }
    fn notify(&self, title: &str, body: &str) -> Result<(), PlatformError> {
        let escape = |value: &str| value.replace('"', "\\\"");
        let script = format!(
            "display notification \"{}\" with title \"{}\"",
            escape(body),
            escape(title)
        );
        let status = Command::new("osascript")
            .args(["-e", &script])
            .status()
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::Unavailable("通知失败".into()))
        }
    }
    fn open_path(&self, path: &Path) -> Result<(), PlatformError> {
        let status = Command::new("open")
            .arg(path)
            .status()
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::Unavailable("无法打开路径".into()))
        }
    }
}
