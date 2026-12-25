mod capture;
mod editor;
mod graphics;
mod icons;
mod native;
mod output;
mod panel;
mod platform;
mod preferences;
mod scroll;
mod settings;
mod shortcuts;
mod tray;
mod window;
mod x11;

use anyhow::{Context, Result, bail, ensure};
use capture::{KWin, Screen, Target};
use editor::Action;
use graphics::{Image, pt};
use std::{
    env,
    fs::File,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use window::{Event, Window};

fn lock(name: &str) -> Result<File> {
    let dir = PathBuf::from(env::var_os("XDG_RUNTIME_DIR").context("未找到桌面运行目录")?);
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(format!("nuxshot-{name}.lock")))?;
    file.try_lock().context("NuxShot 已在运行")?;
    Ok(file)
}

fn capture_ui(screens: &[Screen], initial: Option<Image>) -> Result<()> {
    let _lock = lock("capture")?;
    let loaded = initial.is_some();
    let images = match initial {
        Some(image) => vec![image],
        None => capture::freeze(screens)?,
    };
    let windows: Vec<_> = screens
        .iter()
        .zip(images)
        .map(|(s, image)| Window::new(s, image, window::Role::Capture))
        .collect();
    let mut current = 0;
    for win in &windows {
        if loaded {
            let mut e = win.edit();
            e.selection = Some(e.bounds)
        }
        win.present();
    }
    windows[0].activate(true);
    loop {
        window::step(true);
        for (id, source) in windows.iter().enumerate() {
            while let Some(event) = source.next() {
                if id != current
                    && matches!(
                        event,
                        Event::Press(..) | Event::Motion(_) | Event::Activate(_)
                    )
                {
                    let old = &windows[current];
                    if !old.edit().idle() {
                        continue;
                    }
                    old.finish_text(true);
                    old.activate(false);
                    current = id;
                    source.activate(true);
                }
                let win = &windows[current];
                if win.typing() {
                    match event {
                        Event::Activate(action) => win.finish_text(action != Action::Cancel),
                        Event::Text | Event::Press(..) => {
                            win.finish_text(true);
                            continue;
                        }
                        Event::Key(0xff1b, ..) | Event::Right => {
                            win.finish_text(false);
                            continue;
                        }
                        Event::Close => return Ok(()),
                        _ => continue,
                    }
                }
                let mut e = win.edit();
                let action = match event {
                    Event::Activate(action) => Some(action),
                    Event::Key(key, ctrl, shift) => e.key(key, ctrl, shift),
                    Event::Motion(p) => {
                        e.motion(p);
                        None
                    }
                    Event::Press(p, double) => e.press(p, double),
                    Event::Release(p) => {
                        if current == id {
                            e.release(p)
                        }
                        None
                    }
                    Event::Wheel(dy, _) => Some(Action::Size(-dy.signum() as i32)),
                    Event::Right if e.selection.is_some() => {
                        e.reset();
                        None
                    }
                    Event::Close | Event::Right => return Ok(()),
                    Event::Text => None,
                };
                win.redraw();
                let Some(a) = action.and_then(|a| e.act(a)) else {
                    continue;
                };
                if a == Action::Cancel {
                    return Ok(());
                }
                if let Action::Type(p) = a {
                    drop(e);
                    win.start_text(p);
                    continue;
                }
                let r = e.selection.unwrap_or(e.bounds);
                let scale = 1. / e.sx;
                let color = e.color();
                let image = if matches!(a, Action::Scroll | Action::Color) {
                    None
                } else {
                    Some(e.export()?)
                };
                drop(e);
                for w in &windows {
                    w.hide()
                }
                while window::step(false) {}
                let result = (|| -> Result<()> {
                    if a == Action::Color {
                        return output::text(&color);
                    }
                    if a == Action::Scroll {
                        ensure!(!loaded, "文件编辑模式无法滚动截屏");
                        std::thread::sleep(Duration::from_millis(250));
                        if let Some(long) = scroll::run(&screens[current], r)? {
                            output::copy(&long)?;
                            output::success(&format!("已复制长截图  {} × {}", long.w, long.h));
                        }
                        return Ok(());
                    }
                    let image = image.context("导出截图失败")?;
                    match a {
                        Action::Copy => output::copy(&image)?,
                        Action::Save => {
                            output::save(&image)?;
                        }
                        Action::Pin => output::pin(&image, r.x as i32, r.y as i32, current, scale)?,
                        Action::Ocr | Action::Qr => {
                            let text = if a == Action::Qr {
                                output::qr(&image)?
                            } else {
                                output::ocr(&image)?
                            };
                            output::text(&text)?;
                            output::success(&format!("已复制 {} 个字符", text.chars().count()));
                        }
                        _ => bail!("未知操作"),
                    }
                    Ok(())
                })();
                if let Err(err) = result {
                    eprintln!("{err:#}");
                    output::notify(&format!("{err:#}"));
                    for w in &windows {
                        w.present()
                    }
                } else {
                    return Ok(());
                }
            }
        }
    }
}

fn contract_fullscreen() -> Result<Image> {
    let runtime = platform::host::CaptureService::legacy_linux();
    let frame = runtime
        .capture(platform::core::CaptureRequest {
            target: platform::core::CaptureTarget::Desktop,
            include_cursor: false,
            include_decoration: true,
        })
        .map_err(|error| anyhow::anyhow!(error.to_string()))?;
    Image::from_bytes(
        frame.pixels.width as i32,
        frame.pixels.height as i32,
        &frame.pixels.rgba,
    )
}

fn run() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let command = args.next().unwrap_or_else(|| "open".into());
    let cmd = command.to_str().context("命令格式无效")?;
    let path = args.next().map(PathBuf::from);
    match cmd {
        "-h" | "--help" => {
            println!(
                "NuxShot · 截图与贴图
  open / settings  打开 NSH 控制中心并驻留托盘
  capture          框选、标注、取色
  delay            按设置延迟截图
  full [PNG]       复制整个桌面或保存到文件
  window           复制活动窗口
  pin [PNG]        贴出剪贴板或文件
  edit PNG         标注图片
  ocr PNG / qr PNG 识别文字或条码
  pictures         打开截图目录
  tray             仅启动托盘和全局快捷键服务"
            );
            return Ok(());
        }
        "--version" | "-V" => {
            let renderer = "NSH 0.11.0";
            println!("NuxShot {} ({renderer})", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        "ocr" | "qr" => {
            let image = Image::load(&path.context("需要 PNG 路径")?)?;
            println!(
                "{}",
                if cmd == "ocr" {
                    output::ocr(&image)?
                } else {
                    output::qr(&image)?
                }
            );
            return Ok(());
        }
        "pictures" => return output::open(&output::directory()?),
        "tray" | "open" | "settings" | "gui" => return settings::run(cmd == "tray"),
        _ => (),
    }
    if cmd == "delay" {
        std::thread::sleep(Duration::from_secs(preferences::current().delay))
    }
    window::init()?;
    // Full-screen capture now resolves through the platform contract. Avoid
    // probing the legacy screen list in the host before the provider runs.
    let screens = if cmd == "full" {
        Vec::new()
    } else {
        capture::screens()?
    };
    match cmd {
        "capture" | "delay" => capture_ui(&screens, None),
        "edit" => capture_ui(
            &screens,
            Some(Image::load(&path.context("需要 PNG 路径")?)?),
        ),
        "full" => {
            let image = contract_fullscreen()?;
            if let Some(dest) = path {
                image.save(&dest)
            } else {
                output::copy(&image)
            }
        }
        "window" => match KWin::connect().and_then(|k| k.grab(Target::Window)) {
            Ok(img) => output::copy(&img),
            Err(err) => {
                eprintln!("{err:#}");
                ensure!(
                    Command::new("spectacle")
                        .args(["-a", "-b", "-c", "-n"])
                        .status()?
                        .success(),
                    "活动窗口截取失败"
                );
                Ok(())
            }
        },
        "pin" | "pin-stdin" => {
            let (image, id, pos, scale) = if cmd == "pin-stdin" {
                let x = path
                    .and_then(|p| p.to_str()?.parse().ok())
                    .context("缺少贴图位置")?;
                let mut number = || -> Result<f64> {
                    Ok(args
                        .next()
                        .context("缺少贴图参数")?
                        .to_str()
                        .context("参数错误")?
                        .parse()?)
                };
                let y = number()?;
                let id = number()? as usize;
                let scale = number()?;
                (output::stdin_image()?, id, pt(x, y), scale)
            } else {
                let img = if let Some(path) = path {
                    Image::load(Path::new(&path))?
                } else {
                    output::paste()?
                };
                (img, 0, pt(80., 80.), 1.)
            };
            let screen = screens.get(id).unwrap_or(&screens[0]);
            Window::new(screen, image, window::Role::Pin).pin(screen, pos, scale)
        }
        _ => bail!("未知命令，请使用 nuxshot --help"),
    }
}
fn main() {
    if let Err(e) = run() {
        eprintln!("NuxShot: {e:#}");
        if !matches!(
            env::args_os().nth(1).as_deref().and_then(|s| s.to_str()),
            Some("ocr" | "qr")
        ) {
            output::notify(&format!("{e:#}"));
        }
        std::process::exit(1)
    }
}
