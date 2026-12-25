//! Root-window capture and floating-window placement for X11 sessions.
use crate::graphics::{Image, Raw, Rect};
use anyhow::{Result, ensure};
unsafe extern "C" {
    fn gdk_display_get_default() -> Raw;
    fn gdk_x11_display_get_xdisplay(display: Raw) -> Raw;
    fn gdk_x11_surface_get_xid(surface: Raw) -> u64;
    fn gtk_native_get_surface(window: Raw) -> Raw;
    fn XDefaultScreen(d: Raw) -> i32;
    fn XDefaultRootWindow(d: Raw) -> u64;
    fn XDefaultVisual(d: Raw, s: i32) -> Raw;
    fn XDisplayWidth(d: Raw, s: i32) -> i32;
    fn XDisplayHeight(d: Raw, s: i32) -> i32;
    fn XMoveWindow(d: Raw, id: u64, x: i32, y: i32) -> i32;
    fn XInternAtom(d: Raw, name: *const i8, only: i32) -> u64;
    fn XSendEvent(d: Raw, target: u64, propagate: i32, mask: i64, event: *const u64) -> i32;
    fn XFlush(d: Raw) -> i32;
    fn cairo_xlib_surface_create(d: Raw, id: u64, visual: Raw, w: i32, h: i32) -> Raw;
    fn cairo_surface_status(s: Raw) -> i32;
    fn cairo_surface_destroy(s: Raw);
}
pub fn grab(r: Rect, scale: i32) -> Result<Image> {
    let mut image = Image::new(r.w as i32 * scale, r.h as i32 * scale)?;
    unsafe {
        let d = gdk_x11_display_get_xdisplay(gdk_display_get_default());
        let s = XDefaultScreen(d);
        let root = cairo_xlib_surface_create(
            d,
            XDefaultRootWindow(d),
            XDefaultVisual(d, s),
            XDisplayWidth(d, s),
            XDisplayHeight(d, s),
        );
        let status = cairo_surface_status(root);
        image
            .canvas()
            .surface(root, -r.x * scale as f64, -r.y * scale as f64, false);
        cairo_surface_destroy(root);
        ensure!(status == 0, "无法读取 X11 根窗口");
    }
    Ok(image)
}
pub fn place(win: Raw, x: i32, y: i32, raise: bool) {
    unsafe {
        let surface = gtk_native_get_surface(win);
        if surface.is_null() {
            return;
        }
        let id = gdk_x11_surface_get_xid(surface);
        let d = gdk_x11_display_get_xdisplay(gdk_display_get_default());
        XMoveWindow(d, id, x, y);
        if raise {
            // XClientMessageEvent on LP64, EWMH _NET_WM_STATE_ADD.
            let mut msg = [0u64; 24];
            msg[0] = 33;
            msg[3] = d as u64;
            msg[4] = id;
            msg[5] = XInternAtom(d, c"_NET_WM_STATE".as_ptr(), 0);
            msg[6] = 32;
            msg[7] = 1;
            msg[8] = XInternAtom(d, c"_NET_WM_STATE_ABOVE".as_ptr(), 0);
            msg[10] = 1;
            XSendEvent(
                d,
                XDefaultRootWindow(d),
                0,
                (1 << 20) | (1 << 19),
                msg.as_ptr(),
            );
        }
        XFlush(d);
    }
}
