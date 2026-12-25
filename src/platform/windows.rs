//! Windows provider boundary.
//!
//! The type-level surface is present so the host can select a native provider
//! without changing contracts. Native Graphics Capture/RegisterHotKey/Win32
//! calls are intentionally the next implementation slice, not simulated here.

use super::{
    core::{
        CaptureRequest, CapturedFrame, DisplayInfo, PixelBuffer, PlatformError, ShortcutBinding,
        UserPaths,
    },
    sdk::{CaptureProvider, ClipboardProvider, DesktopServices, ShortcutProvider},
};
use std::path::Path;

pub struct WindowsCapture;
impl CaptureProvider for WindowsCapture {
    fn id(&self) -> &'static str {
        "windows-graphics-capture"
    }
    fn displays(&self) -> Result<Vec<DisplayInfo>, PlatformError> {
        Err(PlatformError::Unsupported("Windows display enumeration"))
    }
    fn capture(&self, _: CaptureRequest) -> Result<CapturedFrame, PlatformError> {
        Err(PlatformError::Unsupported("Windows Graphics Capture"))
    }
}
pub struct WindowsClipboard;
impl ClipboardProvider for WindowsClipboard {
    fn id(&self) -> &'static str {
        "windows-clipboard"
    }
    fn read_image(&self) -> Result<Option<PixelBuffer>, PlatformError> {
        Err(PlatformError::Unsupported("Windows clipboard"))
    }
    fn write_image(&self, _: &PixelBuffer) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("Windows clipboard"))
    }
    fn write_text(&self, _: &str) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("Windows clipboard"))
    }
}
pub struct WindowsShortcuts;
impl ShortcutProvider for WindowsShortcuts {
    fn id(&self) -> &'static str {
        "windows-register-hotkey"
    }
    fn register(&self, _: &[ShortcutBinding]) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("Windows RegisterHotKey"))
    }
}
pub struct WindowsDesktop;
impl DesktopServices for WindowsDesktop {
    fn paths(&self) -> Result<UserPaths, PlatformError> {
        Err(PlatformError::Unsupported("Windows desktop paths"))
    }
    fn notify(&self, _: &str, _: &str) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("Windows notifications"))
    }
    fn open_path(&self, _: &Path) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("Windows shell open"))
    }
}
