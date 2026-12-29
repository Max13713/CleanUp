use super::*;
// Logical pixels. egui scales these with the viewport DPI.
pub(super) const SMALL: u8 = 8;
pub(super) const CONTROL: u8 = 12;
pub(super) const PANEL: u8 = 16;
pub(super) const POPUP: u8 = 20;
pub(super) fn pill(rect: Rect) -> CornerRadius {
    CornerRadius::same((rect.height() / 2.).round() as u8)
}

pub(super) fn palette(ctx: &Context, dark: bool, alpha: u8, accent: [u8; 3]) -> Color32 {
    let values = if dark {
        [33, 23, 48, 47, 66, 236, 180, 255]
    } else {
        [255, 249, 244, 232, 229, 13, 103, 23]
    };
    let [bg, side, panel, hover, line, text, muted, icon] = values.map(Color32::from_gray);
    let surface = |c: Color32| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha);
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let [r, g, b] = accent;
    let blue = Color32::from_rgb(r, g, b);
    v.selection.bg_fill = blue;
    v.selection.stroke = Stroke::new(1_f32, ink(blue));
    v.panel_fill = surface(side);
    v.window_fill = panel;
    v.window_stroke = Stroke::new(1_f32, line);
    v.window_corner_radius = POPUP.into();
    v.menu_corner_radius = POPUP.into();
    v.widgets.noninteractive.corner_radius = CONTROL.into();
    v.extreme_bg_color = panel;
    v.faint_bg_color = surface(panel);
    v.widgets.noninteractive.bg_stroke = v.window_stroke;
    v.widgets.noninteractive.fg_stroke.color = text;
    v.widgets.noninteractive.bg_fill = muted;
    for (w, c) in [
        (&mut v.widgets.inactive, panel),
        (&mut v.widgets.hovered, hover),
        (&mut v.widgets.active, hover),
        (&mut v.widgets.open, hover),
    ] {
        w.corner_radius = CONTROL.into();
        w.bg_fill = if c == panel { line } else { hover };
        w.weak_bg_fill = surface(c);
        w.bg_stroke = Stroke::new(1_f32, line);
        w.fg_stroke.color = text;
    }
    v.widgets.hovered.bg_stroke.color = blue;
    v.widgets.active.bg_stroke.color = blue;
    v.widgets.active.fg_stroke.color = icon;
    v.hyperlink_color = blue;
    v.override_text_color = Some(text);
    v.striped = true;
    ctx.set_visuals(v);
    if alpha == 255 {
        bg
    } else {
        Color32::TRANSPARENT
    }
}
pub(super) fn ink(color: Color32) -> Color32 {
    if Rgba::from(color).intensity() > 0.19 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

#[cfg(windows)]
pub(super) fn backdrop(frame: &eframe::Frame, glass: bool, dark: bool) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::*;
    let Ok(handle) = frame.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(win) = handle.as_raw() else {
        return false;
    };
    let set = |key: i32, value: i32| unsafe {
        DwmSetWindowAttribute(
            win.hwnd.get() as _,
            key as _,
            (&value as *const i32).cast(),
            4,
        ) == 0
    };
    let allowed = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("EnableTransparency"))
        .unwrap_or(0)
        == 1;
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, dark as i32);
    let active = glass && allowed;
    set(
        DWMWA_SYSTEMBACKDROP_TYPE,
        if active {
            DWMSBT_TRANSIENTWINDOW
        } else {
            DWMSBT_NONE
        },
    ) && active
}
pub(super) const SCALES: [f32; 3] = [0.85, 1., 1.25];
pub(super) fn preset(v: f32) -> usize {
    if v < 0.925 {
        0
    } else if v > 1.125 {
        2
    } else {
        1
    }
}
#[test]
fn legacy_scales() {
    for (v, i) in [(0.8, 0), (1., 1), (1.1, 1), (1.6, 2)] {
        assert_eq!(preset(v), i);
        assert_eq!(preset(SCALES[i]), i)
    }
}
pub(super) fn motion_allowed() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let mut enabled = 1i32;
        unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut enabled as *mut i32).cast(),
                0,
            );
        }
        enabled != 0
    }
    #[cfg(not(windows))]
    true
}
