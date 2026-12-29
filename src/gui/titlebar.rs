use super::*;
pub fn show(ctx: &Context) {
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let toggle = || ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    TopBottomPanel::top("title")
        .exact_height(46.)
        .frame(
            Frame::new()
                .fill(ctx.style().visuals.panel_fill)
                .inner_margin(Margin::symmetric(12, 5)),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                logo(ui, 29.);
                ui.strong("CleanUp");
                let (_, drag) = ui.allocate_exact_size(
                    vec2((ui.available_width() - 158.).max(0.), 34.),
                    Sense::click_and_drag(),
                );
                if drag.double_clicked() {
                    toggle()
                } else if drag.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag)
                }
                for (i, (mark, label)) in [
                    ("−", "Minimizar"),
                    (if maximized { "❐" } else { "□" }, "Maximizar ou restaurar"),
                    ("×", "Fechar"),
                ]
                .iter()
                .enumerate()
                {
                    let r = ui
                        .add_sized(
                            [41., 32.],
                            Button::new(RichText::new(*mark).size(19.)).frame(false),
                        )
                        .on_hover_text(*label);
                    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, *label));
                    if r.clicked() {
                        match i {
                            0 => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                            1 => toggle(),
                            _ => ctx.send_viewport_cmd(ViewportCommand::Close),
                        }
                    }
                }
            });
        });
    if maximized {
        return;
    }
    if let Some(p) = ctx.pointer_hover_pos() {
        let rect = ctx.screen_rect();
        let x = p.x;
        let y = p.y;
        use eframe::egui::viewport::ResizeDirection::*;
        let direction = match (
            x < 5.,
            x > rect.right() - 5.,
            y < 5.,
            y > rect.bottom() - 5.,
        ) {
            (true, _, true, _) => NorthWest,
            (_, true, true, _) => NorthEast,
            (true, _, _, true) => SouthWest,
            (_, true, _, true) => SouthEast,
            (true, _, _, _) => West,
            (_, true, _, _) => East,
            (_, _, true, _) => North,
            (_, _, _, true) => South,
            _ => return,
        };
        ctx.set_cursor_icon(match direction {
            North | South => CursorIcon::ResizeVertical,
            West | East => CursorIcon::ResizeHorizontal,
            NorthWest | SouthEast => CursorIcon::ResizeNwSe,
            _ => CursorIcon::ResizeNeSw,
        });
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction))
        }
    }
}
