//! Windows providers using PowerShell/.NET system bridges.

use super::{
    core::{
        CaptureRequest, CapturedFrame, DisplayInfo, PixelBuffer, PlatformError, ShortcutBinding,
        UserPaths,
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

fn powershell(script: &str) -> Result<(), PlatformError> {
    let status = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .status()
        .map_err(|error| PlatformError::Unavailable(format!("PowerShell unavailable: {error}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(PlatformError::Unavailable(
            "PowerShell operation failed".into(),
        ))
    }
}
fn frame(path: &Path, source: &str) -> Result<CapturedFrame, PlatformError> {
    let image = Image::load(path).map_err(|error| PlatformError::Unavailable(error.to_string()))?;
    Ok(CapturedFrame {
        pixels: PixelBuffer::new(image.w as u32, image.h as u32, image.pixels().to_vec())?,
        origin: super::core::Point::default(),
        scale: 1.,
        source: source.into(),
    })
}

pub struct WindowsCapture;
impl CaptureProvider for WindowsCapture {
    fn id(&self) -> &'static str {
        "windows-gdi-capture"
    }
    fn displays(&self) -> Result<Vec<DisplayInfo>, PlatformError> {
        Err(PlatformError::Unsupported("Windows display enumeration"))
    }
    fn capture(&self, _: CaptureRequest) -> Result<CapturedFrame, PlatformError> {
        let file =
            NamedTempFile::new().map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        let path = file
            .path()
            .to_string_lossy()
            .replace('\\', "\\\\")
            .replace('"', "\\\"");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.SystemInformation]::VirtualScreen; $bmp=New-Object Drawing.Bitmap $b.Width,$b.Height; $g=[Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Left,$b.Top,0,0,$bmp.Size); $bmp.Save(\"{path}\",[Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()"
        );
        powershell(&script)?;
        frame(file.path(), "windows/gdi")
    }
}

pub struct WindowsClipboard;
impl ClipboardProvider for WindowsClipboard {
    fn id(&self) -> &'static str {
        "windows-clipboard"
    }
    fn read_image(&self) -> Result<Option<PixelBuffer>, PlatformError> {
        let file =
            NamedTempFile::new().map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        let path = file
            .path()
            .to_string_lossy()
            .replace('\\', "\\\\")
            .replace('"', "\\\"");
        powershell(&format!(
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; if ([Windows.Forms.Clipboard]::ContainsImage()) {{ [Windows.Forms.Clipboard]::GetImage().Save(\"{path}\",[Drawing.Imaging.ImageFormat]::Png) }}"
        ))?;
        if file
            .path()
            .metadata()
            .map(|metadata| metadata.len())
            .unwrap_or(0)
            == 0
        {
            return Ok(None);
        }
        Ok(Some(frame(file.path(), "windows/clipboard")?.pixels))
    }
    fn write_image(&self, image: &PixelBuffer) -> Result<(), PlatformError> {
        let file =
            NamedTempFile::new().map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        let image = Image::from_bytes(image.width as i32, image.height as i32, &image.rgba)
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        image
            .save(file.path())
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        let path = file
            .path()
            .to_string_lossy()
            .replace('\\', "\\\\")
            .replace('"', "\\\"");
        powershell(&format!(
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $img=[Drawing.Image]::FromFile(\"{path}\"); [Windows.Forms.Clipboard]::SetImage($img); $img.Dispose()"
        ))
    }
    fn write_text(&self, value: &str) -> Result<(), PlatformError> {
        let encoded = value.replace('`', "``").replace('"', "`\"");
        powershell(&format!("Set-Clipboard -Value \"{encoded}\""))
    }
}

pub struct WindowsShortcuts;
impl ShortcutProvider for WindowsShortcuts {
    fn id(&self) -> &'static str {
        "windows-register-hotkey"
    }
    fn register(&self, _: &[ShortcutBinding]) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(
            "Windows RegisterHotKey message loop",
        ))
    }
}

pub struct WindowsDesktop;
impl DesktopServices for WindowsDesktop {
    fn paths(&self) -> Result<UserPaths, PlatformError> {
        let home = env::var_os("USERPROFILE")
            .map(std::path::PathBuf::from)
            .ok_or(PlatformError::Unavailable("未设置 USERPROFILE".into()))?;
        Ok(UserPaths {
            config_dir: home.join("AppData/Roaming/NuxShot"),
            data_dir: home.join("AppData/Local/NuxShot"),
            pictures_dir: home.join("Pictures"),
        })
    }
    fn notify(&self, _: &str, _: &str) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(
            "Windows toast notification registration",
        ))
    }
    fn open_path(&self, path: &Path) -> Result<(), PlatformError> {
        let status = Command::new("cmd")
            .args(["/C", "start", "", &path.to_string_lossy()])
            .status()
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::Unavailable("无法打开路径".into()))
        }
    }
}
