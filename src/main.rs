#[cfg(target_os = "linux")]
#[path = "capture.rs"]
mod capture;
#[cfg(target_os = "linux")]
#[path = "editor.rs"]
mod editor;
#[cfg(target_os = "linux")]
#[path = "graphics.rs"]
mod graphics;
#[cfg(target_os = "linux")]
#[path = "icons.rs"]
mod icons;
#[cfg(target_os = "linux")]
#[path = "linux_main.rs"]
mod linux_main;
#[cfg(target_os = "linux")]
#[path = "native.rs"]
mod native;
#[cfg(target_os = "linux")]
#[path = "output.rs"]
mod output;
#[cfg(target_os = "linux")]
#[path = "panel.rs"]
mod panel;
#[cfg(target_os = "linux")]
#[path = "platform/mod.rs"]
mod platform;
#[cfg(target_os = "linux")]
#[path = "preferences.rs"]
mod preferences;
#[cfg(target_os = "linux")]
#[path = "scroll.rs"]
mod scroll;
#[cfg(target_os = "linux")]
#[path = "settings.rs"]
mod settings;
#[cfg(target_os = "linux")]
#[path = "shortcuts.rs"]
mod shortcuts;
#[cfg(target_os = "linux")]
#[path = "tray.rs"]
mod tray;
#[cfg(target_os = "linux")]
#[path = "window.rs"]
mod window;
#[cfg(target_os = "linux")]
#[path = "x11.rs"]
mod x11;

#[cfg(target_os = "linux")]
fn main() {
    linux_main::start();
}

#[cfg(not(target_os = "linux"))]
#[path = "platform/mod.rs"]
mod platform;

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("NuxShot native provider host is not wired for this target yet");
    std::process::exit(2);
}
