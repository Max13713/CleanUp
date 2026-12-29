use super::*;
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
    v.window_corner_radius = 12.into();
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
        w.corner_radius = 8.into();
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
    surface(bg)
}
pub(super) fn ink(color: Color32) -> Color32 {
    if Rgba::from(color).intensity() > 0.19 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}
