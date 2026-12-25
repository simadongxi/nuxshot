#![allow(dead_code)]

//! Platform-neutral contracts shared by the host and platform providers.
//!
//! These types intentionally contain data and user intent only. Native handles
//! (GTK widgets, X11 IDs, D-Bus proxies, HWNDs and NSViews) stay inside the
//! provider that owns them.

use std::{path::PathBuf, time::Duration};

pub type DisplayId = String;
pub type WindowId = String;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PixelBuffer {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionKind {
    Wayland,
    X11,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DisplayInfo {
    pub id: DisplayId,
    pub name: String,
    pub bounds: Rect,
    pub scale: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CaptureTarget {
    Desktop,
    Display(DisplayId),
    Window(WindowId),
    Area(Rect),
}

#[derive(Clone, Debug, PartialEq)]
pub struct CaptureRequest {
    pub target: CaptureTarget,
    pub include_cursor: bool,
    pub include_decoration: bool,
}

pub struct CapturedFrame {
    pub pixels: PixelBuffer,
    pub origin: Point,
    pub scale: f64,
    pub source: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability {
    ScreenCapture,
    WindowCapture,
    GlobalShortcuts,
    Clipboard,
    Notifications,
    Tray,
    FileSystem,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlatformError {
    PermissionDenied(Capability),
    UserCancelled,
    Unsupported(&'static str),
    Unavailable(String),
}

pub trait CaptureProvider {
    fn id(&self) -> &'static str;
    fn displays(&self) -> Result<Vec<DisplayInfo>, PlatformError>;
    fn capture(&self, request: CaptureRequest) -> Result<CapturedFrame, PlatformError>;
}

pub trait ClipboardProvider {
    fn id(&self) -> &'static str;
    fn read_image(&self) -> Result<Option<PixelBuffer>, PlatformError>;
    fn write_image(&self, image: &PixelBuffer) -> Result<(), PlatformError>;
}

pub trait ShortcutProvider {
    fn id(&self) -> &'static str;
    fn register(&self, shortcut: &str, action: &str) -> Result<(), PlatformError>;
}

pub trait DesktopServices {
    fn config_dir(&self) -> Result<PathBuf, PlatformError>;
    fn notify(&self, title: &str, body: &str) -> Result<(), PlatformError>;
    fn open_path(&self, path: &std::path::Path) -> Result<(), PlatformError>;
}

/// Services injected by the host into the application layer.
///
/// The first migration keeps the legacy Linux implementations behind this
/// boundary. Later backends can be selected without changing the editor or
/// command dispatcher.
pub struct PlatformServices {
    pub capture: Box<dyn CaptureProvider>,
    pub clipboard: Box<dyn ClipboardProvider>,
    pub shortcuts: Box<dyn ShortcutProvider>,
    pub desktop: Box<dyn DesktopServices>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetryPolicy {
    pub timeout: Duration,
    pub retries: u8,
}
