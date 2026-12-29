use super::*;
use std::collections::VecDeque;
#[derive(Default)]
pub(super) struct Center {
    entries: Vec<String>,
    pub(super) unread: usize,
    open: bool,
    pub(super) queue: VecDeque<String>,
    start: Option<Instant>,
}
fn ease(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
impl Center {
    fn clear(&mut self) {
        self.entries.clear();
        self.queue.clear();
        self.unread = 0;
    }

    pub(super) fn add(&mut self, text: String, toast: bool) {
        let lower = text.to_lowercase();
        let tag = if ["falha", "erro", "interromp", "bloque", "negado", "inválid"]
            .iter()
            .any(|s| lower.contains(s))
        {
            "!  Falha"
        } else if lower.contains("cancel") {
            "⚠  Aviso"
        } else if lower.contains("concluída") || lower.contains("válida") {
            "✓  Sucesso"
        } else {
            "i  Informação"
        };
        let entry = format!("{tag}\n{text}");
        if toast && self.queue.contains(&entry) {
            return;
        }
        self.entries.insert(0, entry.clone());
        self.unread += 1;
        if toast {
            if self.queue.is_empty() {
                self.start = None
            }
            self.queue.push_back(entry)
        }
    }
    pub(super) fn bell(&mut self, ui: &mut Ui, compact: bool) {
        let text = if compact {
            String::new()
        } else {
            format!("     Notificações  {}", self.unread)
        };
        let r = ui
            .add_sized(
                [ui.available_width(), 36.],
                Button::new(text).frame(self.open),
            )
            .on_hover_text("Notificações");
        r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Notificações"));
        let c = r.rect.left_center() + vec2(21., 0.);
        let p = ui.painter();
        let ink = ui.visuals().text_color();
        let pts = [
            (-8., 5.),
            (-6., 2.),
            (-6., -3.),
            (-4., -7.),
            (0., -9.),
            (4., -7.),
            (6., -3.),
            (6., 2.),
            (8., 5.),
            (-8., 5.),
        ];
        p.add(Shape::line(
            pts.map(|(x, y)| c + vec2(x, y)).to_vec(),
            Stroke::new(1.6_f32, ink),
        ));
        p.circle_filled(c + vec2(0., 8.), 1.8, ink);
        if self.unread > 0 {
            p.circle_filled(c + vec2(7., -7.), 4., ui.visuals().selection.bg_fill);
        }
        if r.clicked() {
            self.open = !self.open;
            self.queue.clear()
        }
    }
    pub(super) fn show(&mut self, ctx: &Context) {
        let t = ctx.animate_bool(Id::new("center-open"), self.open);
        if t > 0. {
            Area::new(Id::new("center"))
                .order(Order::Foreground)
                .constrain(false)
                .anchor(Align2::RIGHT_TOP, [375. * (1. - t) - 12., 54.])
                .show(ctx, |ui| {
                    Frame::popup(ui.style()).inner_margin(14).show(ui, |ui| {
                        ui.set_width(330.);
                        ui.horizontal(|ui| {
                            ui.heading("Notificações");
                            if ui.button("×").clicked() || ui.input(|i| i.key_pressed(Key::Escape))
                            {
                                self.open = false
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.button("Marcar como lidas").clicked() {
                                self.unread = 0
                            }
                            if ui.button("Limpar").clicked() {
                                self.clear()
                            }
                        });
                        ScrollArea::vertical()
                            .max_height(ctx.screen_rect().height() - 200.)
                            .show(ui, |ui| {
                                if self.entries.is_empty() {
                                    ui.label("Nenhuma notificação.");
                                }
                                for item in &self.entries {
                                    ui.separator();
                                    ui.label(item);
                                }
                            });
                    });
                });
            return;
        }
        if let Some(text) = self.queue.front() {
            let elapsed = self
                .start
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_secs_f32();
            let motion = ctx.style().animation_time > 0.;
            let t = if motion {
                ease(elapsed.min(5. - elapsed) / 0.2)
            } else {
                1.
            };
            let mut dismiss = false;
            Area::new(Id::new("toast"))
                .order(Order::Foreground)
                .constrain(false)
                .anchor(Align2::RIGHT_BOTTOM, [390. * (1. - t) - 15., -15.])
                .show(ctx, |ui| {
                    Frame::popup(ui.style()).inner_margin(14).show(ui, |ui| {
                        ui.set_width(330.);
                        ui.horizontal_top(|ui| {
                            dismiss = ui.button("×").clicked();
                            ui.add(Label::new(text).wrap());
                        });
                    });
                });
            if elapsed >= 5. || dismiss {
                self.queue.pop_front();
                self.start = None;
                ctx.request_repaint()
            } else if motion && t < 1. {
                ctx.request_repaint()
            } else {
                ctx.request_repaint_after(Duration::from_secs_f32((4.81 - elapsed).max(0.02)))
            }
        }
    }
}
impl App {
    pub(super) fn result_dialog(&mut self, ctx: &Context) {
        let Some(result) = &self.outcome else { return };
        let progress = if ctx.style().animation_time == 0. {
            1.
        } else {
            ease(self.result_since.elapsed().as_secs_f32() / if self.leaving { 0.2 } else { 0.25 })
        };
        if progress < 1. {
            ctx.request_repaint()
        }
        if self.leaving && progress >= 1. {
            self.outcome = None;
            self.rows.clear();
            if let Some(id) = self.focus_before.take() {
                ctx.memory_mut(|m| m.request_focus(id))
            }
            return;
        }
        let t = if self.leaving {
            1. - progress
        } else {
            progress
        };
        let mut close = ctx.input(|i| i.key_pressed(Key::Escape));
        let dialog = Modal::new(Id::new("final"))
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                ui.set_opacity(t);
                Frame::popup(ui.style())
                    .inner_margin(20)
                    .corner_radius(theme::POPUP)
                    .show(ui, |ui| {
                        ui.set_width(480_f32.min(ctx.screen_rect().width() - 80.));
                        ui.horizontal(|ui| {
                            ui.heading("Resultado");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let x = ui.button("×").on_hover_text("Fechar resultado");
                                if self.first_result {
                                    x.request_focus();
                                    self.first_result = false
                                }
                                close |= x.clicked();
                            });
                        });
                        ui.separator();
                        ScrollArea::vertical()
                            .max_height(ctx.screen_rect().height() - 155.)
                            .show(ui, |ui| match result {
                                Err(e) => {
                                    ui.strong("Operação interrompida");
                                    ui.label(e.to_string());
                                }
                                Ok(o) => {
                                    let s = &o.stats;
                                    ui.strong(&o.status);
                                    ui.label(o.mode.label());
                                    let amount = |n: u64| match self.settings.unit {
                                        1 => format!("{n} B"),
                                        u @ 2..=4 => format!(
                                            "{:.2} {}",
                                            n as f64 / 1024f64.powi(u as i32 - 1),
                                            ["KiB", "MiB", "GiB"][u - 2]
                                        ),
                                        _ => size(n),
                                    };
                                    card(ui, |ui| {
                                        ui.label(format!(
                                            "Arquivos analisados   {}   •   {}",
                                            s.found,
                                            amount(s.bytes)
                                        ));
                                        if o.mode.clean {
                                            ui.label(format!(
                                                "Excluídos   {}   •   {} estimados",
                                                s.deleted,
                                                amount(s.freed)
                                            ));
                                        }
                                        ui.label(format!(
                                            "Pastas ignoradas   {}   •   Ausentes   {}",
                                            s.ignored, s.missing
                                        ));
                                        ui.label(format!(
                                            "Links ignorados   {}   •   Falhas   {}",
                                            s.links, s.errors
                                        ));
                                        if !s.bin.is_empty() {
                                            ui.label(&s.bin);
                                        }
                                    });
                                }
                            });
                    });
            });
        let center = ctx.screen_rect().center().to_vec2();
        let scaling = 0.85 + 0.15 * t;
        ctx.transform_layer_shapes(
            dialog.response.layer_id,
            emath::TSTransform {
                scaling,
                translation: center * (1. - scaling),
            },
        );
        if close && !self.leaving {
            self.leaving = true;
            self.result_since = Instant::now();
            ctx.request_repaint()
        }
    }
}

#[test]
fn clearing_center_preserves_history() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let history = temp.path().join("history_sample.log");
    std::fs::write(&history, "registro")?;
    let mut center = Center::default();
    center.add("Falha".into(), true);
    center.add("Falha".into(), true);
    assert_eq!(center.queue.len(), 1);
    center.add("Simulação concluída".into(), false);
    assert_eq!(center.unread, 2);
    assert_eq!(center.queue.len(), 1);
    center.clear();
    assert!(center.entries.is_empty() && center.queue.is_empty() && center.unread == 0);
    assert_eq!(std::fs::read_to_string(history)?, "registro");
    Ok(())
}
#[test]
fn result_states_and_reverse_transition() {
    let ctx = Context::default();
    let tmp = tempfile::tempdir().unwrap();
    let mut app = App::at(tmp.path().to_owned());
    ctx.style_mut(|style| style.animation_time = 0.);
    for label in [
        "Cancelada",
        "Limpeza concluída",
        "Simulação concluída",
        "Limpeza concluída com falhas",
    ] {
        app.outcome = Some(Ok(Outcome {
            status: label.into(),
            stats: Stats::default(),
            id: String::new(),
            mode: Mode::default(),
        }));
        app.leaving = false;
        let _ = ctx.run(Default::default(), |ctx| app.result_dialog(ctx));
        assert!(app.outcome.is_some());
        app.leaving = true;
        let _ = ctx.run(Default::default(), |ctx| app.result_dialog(ctx));
        assert!(app.outcome.is_none());
    }
    assert_eq!(ease(0.), 0.);
    assert_eq!(ease(1.), 1.);
    assert!(ease(0.4) < ease(0.6));
}
