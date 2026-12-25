//! Host-facing platform boundary.
//!
//! The current Linux implementation still delegates to the legacy modules, but
//! all new code should depend on these contracts instead of importing GTK,
//! KWin, X11 or desktop-shell types directly.

pub mod contracts;
pub mod core;
pub mod host;
mod linux;
pub mod linux_clipboard;
pub mod linux_desktop;
pub mod linux_legacy;
pub mod linux_portal;
pub mod linux_shortcuts;
pub mod linux_tray;
#[cfg(target_os = "macos")]
pub mod macos;
pub mod plugins;
pub mod sdk;
#[cfg(windows)]
pub mod windows;

pub use linux::current_status;
