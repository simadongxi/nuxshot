use crate::{capture, graphics::Image};
use anyhow::{Context, Result, bail, ensure};
use std::{
    ffi::{CStr, c_void},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::SystemTime,
};
use tempfile::{Builder, NamedTempFile};

pub fn notify(message: &str) {
    if let Ok(mut child) = Command::new("notify-send")
        .args([
            "-a", "NuxShot", "-i", "nuxshot", "-t", "2800", "NuxShot", message,
        ])
        .spawn()
    {
        // A missing notification daemon may take seconds to time out.
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}
pub fn success(message: &str) {
    if crate::preferences::current().notifications {
        notify(message);
    }
}
pub fn directory() -> Result<PathBuf> {
    let configured = &crate::preferences::current().directory;
    if !configured.as_os_str().is_empty() {
        std::fs::create_dir_all(configured)?;
        return Ok(configured.clone());
    }
    let dir = Command::new("xdg-user-dir")
        .arg("PICTURES")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
        .filter(|p| p.is_absolute())
        .unwrap_or(PathBuf::from(std::env::var_os("HOME").context("未设置 HOME")?).join("Pictures"))
        .join("NuxShot");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}
pub fn save(image: &Image) -> Result<PathBuf> {
    let dir = directory()?;
    let temp = NamedTempFile::new_in(&dir)?;
    image.save(temp.path())?;
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)?
        .as_micros();
    let name = dir.join(format!("NuxShot-{stamp}.png"));
    temp.persist_noclobber(&name)?;
    success(&format!("已保存至 {}", name.display()));
    Ok(name)
}
pub fn png(image: &Image) -> Result<NamedTempFile> {
    let file = Builder::new().suffix(".png").tempfile()?;
    image.save(file.path())?;
    Ok(file)
}
fn clipboard(mime: &str, source: Stdio) -> Result<()> {
    let mut cmd = if capture::x11() {
        let mut c = Command::new("xclip");
        c.args(["-selection", "clipboard", "-t", mime]);
        c
    } else {
        let mut c = Command::new("wl-copy");
        c.args(["--type", mime]);
        c
    };
    ensure!(
        cmd.stdin(source)
            .status()
            .context("需要 wl-clipboard 或 X11 的 xclip")?
            .success(),
        "无法复制到剪贴板"
    );
    Ok(())
}
pub fn copy(image: &Image) -> Result<()> {
    let file = png(image)?;
    clipboard("image/png", file.reopen()?.into())?;
    if crate::preferences::current().auto_save {
        save(image)?;
    }
    Ok(())
}
pub fn text(value: &str) -> Result<()> {
    ensure!(!value.trim().is_empty(), "选区内未识别到文字");
    let mut f = NamedTempFile::new()?;
    f.write_all(value.as_bytes())?;
    clipboard(
        if capture::x11() {
            "UTF8_STRING"
        } else {
            "text/plain;charset=utf-8"
        },
        f.reopen()?.into(),
    )
}
pub fn paste() -> Result<Image> {
    let f = NamedTempFile::new()?;
    let mut cmd = if capture::x11() {
        let mut c = Command::new("xclip");
        c.args(["-selection", "clipboard", "-t", "image/png", "-o"]);
        c
    } else {
        let mut c = Command::new("wl-paste");
        c.args(["-n", "--type", "image/png"]);
        c
    };
    ensure!(
        cmd.stdout(f.reopen()?).status()?.success(),
        "剪贴板里没有 PNG 图像"
    );
    Image::load(f.path())
}
pub fn ocr(image: &Image) -> Result<String> {
    let file = png(image)?;
    let list = Command::new("tesseract")
        .arg("--list-langs")
        .output()
        .context("请安装 tesseract-ocr")?;
    let available = String::from_utf8_lossy(&list.stdout);
    let requested = &crate::preferences::current().language;
    let langs = ["chi_sim", "eng", "chi_tra"]
        .into_iter()
        .filter(|lang| requested == "auto" || requested == *lang)
        .filter(|lang| available.lines().any(|s| s == *lang))
        .collect::<Vec<_>>()
        .join("+");
    ensure!(
        !langs.is_empty(),
        "缺少所选 OCR 语言包，请安装对应的 Tesseract 语言包或选择自动"
    );
    let result = Command::new("tesseract")
        .arg(file.path())
        .args(["stdout", "-l", &langs, "--psm", "6"])
        .output()?;
    ensure!(
        result.status.success(),
        "OCR 失败，{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let value = String::from_utf8(result.stdout)?;
    ensure!(!value.trim().is_empty(), "未识别到文字。可用语言 {langs}");
    Ok(value.trim().into())
}

unsafe extern "C" {
    fn ZXing_ImageView_new(
        data: *const u8,
        width: i32,
        height: i32,
        format: u32,
        row: i32,
        pixel: i32,
    ) -> *mut c_void;
    fn ZXing_ImageView_delete(view: *mut c_void);
    fn ZXing_ReadBarcodes(view: *mut c_void, options: *const c_void) -> *mut c_void;
    fn ZXing_Barcodes_size(codes: *const c_void) -> i32;
    fn ZXing_Barcodes_at(codes: *const c_void, index: i32) -> *const c_void;
    fn ZXing_Barcode_text(code: *const c_void) -> *mut i8;
    fn ZXing_Barcodes_delete(codes: *mut c_void);
    fn ZXing_free(ptr: *mut c_void);
}
pub fn qr(image: &Image) -> Result<String> {
    let gray = image
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| ((p[0] as u32 * 29 + p[1] as u32 * 150 + p[2] as u32 * 77) >> 8) as u8)
        .collect::<Vec<_>>();
    let mut values = Vec::new();
    // ZXing-C ImageFormat::Lum. The view borrows gray for this synchronous read.
    unsafe {
        let view = ZXing_ImageView_new(gray.as_ptr(), image.w, image.h, 0x01000000, image.w, 1);
        ensure!(!view.is_null(), "扫码图像无效");
        let codes = ZXing_ReadBarcodes(view, std::ptr::null());
        ZXing_ImageView_delete(view);
        if !codes.is_null() {
            for i in 0..ZXing_Barcodes_size(codes) {
                let s = ZXing_Barcode_text(ZXing_Barcodes_at(codes, i));
                if !s.is_null() {
                    values.push(CStr::from_ptr(s).to_string_lossy().into_owned());
                    ZXing_free(s.cast());
                }
            }
            ZXing_Barcodes_delete(codes);
        }
    }
    if values.is_empty() {
        bail!("选区内没有可识别的二维码或条形码")
    }
    Ok(values.join("\n"))
}

pub fn pin(image: &Image, x: i32, y: i32, screen: usize, scale: f64) -> Result<()> {
    let file = png(image)?;
    // Hand over an open descriptor, never leave a pin bitmap on disk.
    Command::new(std::env::current_exe()?)
        .arg("pin-stdin")
        .args([
            x.to_string(),
            y.to_string(),
            screen.to_string(),
            scale.to_string(),
        ])
        .stdin(file.reopen()?)
        .spawn()?;
    Ok(())
}
pub fn stdin_image() -> Result<Image> {
    let mut f = NamedTempFile::new()?;
    std::io::copy(
        &mut std::io::Read::take(std::io::stdin(), 400_000_000),
        &mut f,
    )?;
    Image::load(f.path())
}
pub fn open(path: &Path) -> Result<()> {
    ensure!(
        Command::new("xdg-open").arg(path).status()?.success(),
        "无法打开目录"
    );
    Ok(())
}
