use nsh_platform_linux::gtk4::{
    self as gtk, gdk,
    gdk_pixbuf::{Pixbuf, PixbufLoader},
    glib,
    prelude::*,
};

const MAIN: &[u8] = include_bytes!("../assets/icons/nuxshot.svg");

fn render(svg: &[u8], size: i32) -> Option<Pixbuf> {
    let loader = PixbufLoader::with_type("svg").ok()?;
    loader.set_size(size, size);
    loader.write(svg).ok()?;
    loader.close().ok()?;
    loader.pixbuf()
}

pub fn logo() -> Option<String> {
    let png = render(MAIN, 96)?.save_to_bufferv("png", &[]).ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        glib::base64_encode(&png)
    ))
}

pub fn attach(window: &gtk::Window) {
    // Local builds have no installed icon theme entry. Supply the pixels to the WM.
    window.connect_realize(|window| {
        let Some(surface) = window
            .surface()
            .and_then(|s| s.dynamic_cast::<gdk::Toplevel>().ok())
        else {
            return;
        };
        let icons: Vec<_> = [32, 64, 128, 256]
            .into_iter()
            .filter_map(|size| render(MAIN, size))
            .map(|image| gdk::Texture::for_pixbuf(&image))
            .collect();
        if !icons.is_empty() {
            surface.set_icon_list(&icons);
        }
    });
}

pub fn tray(name: &str) -> Vec<ksni::Icon> {
    let svg: &[u8] = match name {
        "nuxshot-tray-dark" => include_bytes!("../assets/icons/nuxshot-tray-dark.svg"),
        "nuxshot-tray-light" => include_bytes!("../assets/icons/nuxshot-tray-light.svg"),
        _ => return Vec::new(),
    };
    [24, 48]
        .into_iter()
        .filter_map(|size| {
            let image = render(svg, size)?;
            let width = image.width();
            let height = image.height();
            let channels = image.n_channels() as usize;
            let mut data = Vec::with_capacity((width * height * 4) as usize);
            // StatusNotifierItem uses network-order ARGB, without row padding.
            for row in image.read_pixel_bytes().chunks(image.rowstride() as usize) {
                for pixel in row.chunks_exact(channels).take(width as usize) {
                    data.push(pixel.get(3).copied().unwrap_or(255));
                    data.extend_from_slice(&pixel[..3]);
                }
            }
            Some(ksni::Icon {
                width,
                height,
                data,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_icons_work_without_an_installed_theme() {
        assert!(logo().unwrap().starts_with("data:image/png;base64,iVBOR"));
        let dark = tray("nuxshot-tray-dark");
        let light = tray("nuxshot-tray-light");
        for icons in [&dark, &light] {
            assert_eq!(icons.len(), 2);
            for (icon, size) in icons.iter().zip([24, 48]) {
                assert_eq!((icon.width, icon.height), (size, size));
                assert_eq!(icon.data.len(), (size * size * 4) as usize);
                assert_eq!(icon.data[0], 0);
            }
        }
        assert!(dark[0].data.as_chunks::<4>().0.contains(&[255, 36, 38, 48]));
        assert_ne!(dark[0].data, light[0].data);
    }
}
