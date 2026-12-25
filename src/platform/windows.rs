//! Windows providers built on Win32/.NET system bridges.

use super::{
    core::{
        CaptureRequest, CaptureTarget, CapturedFrame, DisplayInfo, PixelBuffer, PlatformError,
        Rect, ShortcutBinding, UserPaths,
    },
    sdk::{CaptureProvider, ClipboardProvider, DesktopServices, ShortcutProvider, TrayProvider},
};
use crate::graphics::Image;
use serde_json::Value;
use std::{
    env,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
};
use tempfile::NamedTempFile;

fn ps_quote(value: &str) -> String {
    value.replace('`', "``").replace('"', "`\"")
}
fn powershell_status(script: &str) -> Result<(), PlatformError> {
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
    status
        .success()
        .then_some(())
        .ok_or_else(|| PlatformError::Unavailable("PowerShell operation failed".into()))
}
fn powershell_output(script: &str) -> Result<String, PlatformError> {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .output()
        .map_err(|error| PlatformError::Unavailable(format!("PowerShell unavailable: {error}")))?;
    if output.status.success() {
        String::from_utf8(output.stdout).map_err(|error| {
            PlatformError::Unavailable(format!("PowerShell output is not UTF-8: {error}"))
        })
    } else {
        Err(PlatformError::Unavailable(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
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
fn capture_script(request: &CaptureRequest, path: &str) -> String {
    let path = ps_quote(path);
    let bounds = match &request.target {
        CaptureTarget::Desktop => "$b=[System.Windows.Forms.SystemInformation]::VirtualScreen; $x=$b.Left; $y=$b.Top; $w=$b.Width; $h=$b.Height".to_owned(),
        CaptureTarget::Display(id) => format!("$s=[Windows.Forms.Screen]::AllScreens | Where-Object {{$_.DeviceName -eq \"{}\"}} | Select-Object -First 1; if ($null -eq $s) {{ throw 'display not found' }}; $b=$s.Bounds; $x=$b.Left; $y=$b.Top; $w=$b.Width; $h=$b.Height", ps_quote(id)),
        CaptureTarget::Area(rect) => format!("$x={}; $y={}; $w={}; $h={}", rect.x.round(), rect.y.round(), rect.w.round().max(1.), rect.h.round().max(1.)),
        CaptureTarget::Window(_) => "$sig='using System; using System.Runtime.InteropServices; public static class NuxShotWin { [DllImport(\"user32.dll\")] public static extern IntPtr GetForegroundWindow(); [DllImport(\"user32.dll\")] public static extern bool GetWindowRect(IntPtr h, out RECT r); public struct RECT { public int Left; public int Top; public int Right; public int Bottom; } }'; Add-Type $sig; $r=New-Object NuxShotWin+RECT; [NuxShotWin]::GetWindowRect([NuxShotWin]::GetForegroundWindow(), [ref]$r) | Out-Null; $x=$r.Left; $y=$r.Top; $w=$r.Right-$r.Left; $h=$r.Bottom-$r.Top".to_owned(),
    };
    format!("Add-Type -AssemblyName System.Windows.Forms,System.Drawing; {}; if ($w -le 0 -or $h -le 0) {{ throw 'invalid capture bounds' }}; $bmp=New-Object Drawing.Bitmap $w,$h; $g=[Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($x,$y,0,0,$bmp.Size); $bmp.Save(\"{}\",[Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()", bounds, path)
}

pub struct WindowsCapture;
impl CaptureProvider for WindowsCapture {
    fn id(&self) -> &'static str {
        "windows-gdi-capture"
    }
    fn displays(&self) -> Result<Vec<DisplayInfo>, PlatformError> {
        let json = powershell_output("Add-Type -AssemblyName System.Windows.Forms; [Windows.Forms.Screen]::AllScreens | ForEach-Object { [PSCustomObject]@{ id=$_.DeviceName; name=$_.DeviceName; x=$_.Bounds.Left; y=$_.Bounds.Top; w=$_.Bounds.Width; h=$_.Bounds.Height; scale=1.0 } } | ConvertTo-Json -Compress")?;
        let values: Vec<Value> = match serde_json::from_str(&json) {
            Ok(Value::Array(values)) => values,
            Ok(value) => vec![value],
            Err(error) => {
                return Err(PlatformError::Unavailable(format!(
                    "invalid display list: {error}"
                )))
            }
        };
        values
            .into_iter()
            .map(|value| {
                let number = |key: &str| value.get(key).and_then(Value::as_f64).unwrap_or_default();
                let text = |key: &str| {
                    value
                        .get(key)
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                };
                Ok(DisplayInfo {
                    id: text("id"),
                    name: text("name"),
                    bounds: Rect {
                        x: number("x"),
                        y: number("y"),
                        w: number("w"),
                        h: number("h"),
                    },
                    scale: number("scale").max(1.),
                })
            })
            .collect()
    }
    fn capture(&self, request: CaptureRequest) -> Result<CapturedFrame, PlatformError> {
        let file =
            NamedTempFile::new().map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        powershell_status(&capture_script(&request, &file.path().to_string_lossy()))?;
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
        let path = ps_quote(&file.path().to_string_lossy());
        powershell_status(&format!("Add-Type -AssemblyName System.Windows.Forms,System.Drawing; if ([Windows.Forms.Clipboard]::ContainsImage()) {{ [Windows.Forms.Clipboard]::GetImage().Save(\"{path}\",[Drawing.Imaging.ImageFormat]::Png) }}"))?;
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
        Image::from_bytes(image.width as i32, image.height as i32, &image.rgba)
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?
            .save(file.path())
            .map_err(|error| PlatformError::Unavailable(error.to_string()))?;
        let path = ps_quote(&file.path().to_string_lossy());
        powershell_status(&format!("Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $img=[Drawing.Image]::FromFile(\"{path}\"); [Windows.Forms.Clipboard]::SetImage($img); $img.Dispose()"))
    }
    fn write_text(&self, value: &str) -> Result<(), PlatformError> {
        powershell_status(&format!("Set-Clipboard -Value \"{}\"", ps_quote(value)))
    }
}

#[cfg(windows)]
unsafe extern "system" {
    fn RegisterHotKey(hwnd: *mut std::ffi::c_void, id: i32, modifiers: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: *mut std::ffi::c_void, id: i32) -> i32;
}
fn windows_hotkey(value: &str) -> Option<(u32, u32)> {
    let mut modifiers = 0;
    let mut key = None;
    for part in value
        .split('+')
        .map(|part| part.trim().to_ascii_lowercase())
    {
        match part.as_str() {
            "alt" => modifiers |= 1,
            "ctrl" | "control" => modifiers |= 2,
            "shift" => modifiers |= 4,
            "win" | "meta" | "super" => modifiers |= 8,
            single if single.len() == 1 => key = single.as_bytes().first().copied().map(u32::from),
            _ => return None,
        }
    }
    key.map(|key| (modifiers, key))
}
pub struct WindowsShortcuts {
    ids: Mutex<Vec<i32>>,
}
impl WindowsShortcuts {
    pub fn new() -> Self {
        Self::default()
    }
}
impl Default for WindowsShortcuts {
    fn default() -> Self {
        Self {
            ids: Mutex::new(Vec::new()),
        }
    }
}
impl ShortcutProvider for WindowsShortcuts {
    fn id(&self) -> &'static str {
        "windows-register-hotkey"
    }
    fn register(&self, bindings: &[ShortcutBinding]) -> Result<(), PlatformError> {
        #[cfg(windows)]
        {
            let mut ids = self
                .ids
                .lock()
                .map_err(|_| PlatformError::Unavailable("hotkey lock poisoned".into()))?;
            for (index, binding) in bindings.iter().enumerate() {
                let Some((modifiers, key)) = windows_hotkey(&binding.accelerator) else {
                    return Err(PlatformError::InvalidData("invalid Windows accelerator"));
                };
                if unsafe {
                    RegisterHotKey(std::ptr::null_mut(), 0x4e00 + index as i32, modifiers, key)
                } == 0
                {
                    return Err(PlatformError::Unavailable(format!(
                        "unable to register hotkey {}",
                        binding.accelerator
                    )));
                }
                ids.push(0x4e00 + index as i32);
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = bindings;
            Err(PlatformError::Unsupported("Windows only"))
        }
    }

    fn unregister(&self) -> Result<(), PlatformError> {
        #[cfg(windows)]
        {
            let mut ids = self
                .ids
                .lock()
                .map_err(|_| PlatformError::Unavailable("hotkey lock poisoned".into()))?;
            for id in ids.drain(..) {
                unsafe { UnregisterHotKey(std::ptr::null_mut(), id) };
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            Ok(())
        }
    }
}

pub struct WindowsDesktop;
impl DesktopServices for WindowsDesktop {
    fn paths(&self) -> Result<UserPaths, PlatformError> {
        let home = env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .ok_or(PlatformError::Unavailable("未设置 USERPROFILE".into()))?;
        Ok(UserPaths {
            config_dir: home.join("AppData/Roaming/NuxShot"),
            data_dir: home.join("AppData/Local/NuxShot"),
            pictures_dir: home.join("Pictures"),
        })
    }
    fn notify(&self, title: &str, body: &str) -> Result<(), PlatformError> {
        powershell_status(&format!("Add-Type -AssemblyName System.Windows.Forms; $n=New-Object Windows.Forms.NotifyIcon; $n.Icon=[Drawing.SystemIcons]::Information; $n.Visible=$true; $n.ShowBalloonTip(3000,\"{}\",\"{}\",[Windows.Forms.ToolTipIcon]::Info); Start-Sleep -Seconds 3; $n.Dispose()", ps_quote(title), ps_quote(body)))
    }
    fn open_path(&self, path: &Path) -> Result<(), PlatformError> {
        powershell_status(&format!(
            "Start-Process -FilePath \"{}\"",
            ps_quote(&path.to_string_lossy())
        ))
    }
}

pub struct WindowsTray;
impl TrayProvider for WindowsTray {
    fn id(&self) -> &'static str {
        "windows-notifyicon-tray"
    }
    fn start(&self) -> Result<Box<dyn std::any::Any + Send>, PlatformError> {
        let script = "Add-Type -AssemblyName System.Windows.Forms; $n=New-Object Windows.Forms.NotifyIcon; $n.Icon=[Drawing.SystemIcons]::Application; $n.Text='NuxShot'; $n.Visible=$true; while ($true) { Start-Sleep -Seconds 60 }";
        let child = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| PlatformError::Unavailable(format!("tray unavailable: {error}")))?;
        Ok(Box::new(child) as Box<dyn std::any::Any + Send>)
    }
}
