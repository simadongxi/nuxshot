//! macOS provider boundary.
//!
//! ScreenCaptureKit, NSEvent hotkeys, NSPasteboard and NSUserNotification
//! bindings plug into these contracts. No fake success path is provided.

use super::{
    core::{
        CaptureRequest, CapturedFrame, DisplayInfo, PixelBuffer, PlatformError, ShortcutBinding,
        UserPaths,
    },
    sdk::{CaptureProvider, ClipboardProvider, DesktopServices, ShortcutProvider},
};
use std::path::Path;

pub struct MacOsCapture;
impl CaptureProvider for MacOsCapture {
    fn id(&self) -> &'static str {
        "macos-screencapturekit"
    }
    fn displays(&self) -> Result<Vec<DisplayInfo>, PlatformError> {
        Err(PlatformError::Unsupported("macOS display enumeration"))
    }
    fn capture(&self, _: CaptureRequest) -> Result<CapturedFrame, PlatformError> {
        Err(PlatformError::Unsupported("macOS ScreenCaptureKit"))
    }
}
pub struct MacOsClipboard;
impl ClipboardProvider for MacOsClipboard {
    fn id(&self) -> &'static str {
        "macos-nspasteboard"
    }
    fn read_image(&self) -> Result<Option<PixelBuffer>, PlatformError> {
        Err(PlatformError::Unsupported("macOS NSPasteboard"))
    }
    fn write_image(&self, _: &PixelBuffer) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("macOS NSPasteboard"))
    }
    fn write_text(&self, _: &str) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("macOS NSPasteboard"))
    }
}
pub struct MacOsShortcuts;
impl ShortcutProvider for MacOsShortcuts {
    fn id(&self) -> &'static str {
        "macos-global-hotkeys"
    }
    fn register(&self, _: &[ShortcutBinding]) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("macOS global shortcuts"))
    }
}
pub struct MacOsDesktop;
impl DesktopServices for MacOsDesktop {
    fn paths(&self) -> Result<UserPaths, PlatformError> {
        Err(PlatformError::Unsupported("macOS desktop paths"))
    }
    fn notify(&self, _: &str, _: &str) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("macOS notifications"))
    }
    fn open_path(&self, _: &Path) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("macOS workspace open"))
    }
}
