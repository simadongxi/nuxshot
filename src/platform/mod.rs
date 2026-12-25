//! Host-facing platform boundary.

#[cfg(target_os = "linux")]
pub mod contracts;
pub mod core;
#[cfg(target_os = "linux")]
pub mod host;
pub mod plugins;
pub mod sdk;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub mod linux_clipboard;
#[cfg(target_os = "linux")]
pub mod linux_desktop;
#[cfg(target_os = "linux")]
pub mod linux_legacy;
#[cfg(target_os = "linux")]
pub mod linux_portal;
#[cfg(target_os = "linux")]
pub mod linux_shortcuts;
#[cfg(target_os = "linux")]
pub mod linux_tray;

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(windows)]
pub mod windows;

#[cfg(target_os = "linux")]
pub use linux::current_status;
