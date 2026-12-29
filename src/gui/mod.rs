use crate::services::*;
use cleanup::{Result, config::*, engine::*, logger::size};
use eframe::egui::*;
use std::{
    path::PathBuf,
    sync::{Arc, atomic::Ordering, mpsc},
    time::{Duration, Instant},
};
mod cleaning;
mod pages;
mod paths;
const NAV: [(&str, &str); 6] = [
    ("▦", "Visão geral"),
    ("✦", "Limpeza"),
    ("☰", "Gerenciar caminhos"),
    ("◷", "Histórico"),
    ("⚙", "Configurações"),
    ("ⓘ", "Sobre"),
];
pub struct App {
    base: PathBuf,
    settings: Settings,
    disabled: Selection,
    targets: Vec<Target>,
    page: usize,
    message: String,
    records: Vec<Record>,
    drives: Vec<(String, u64, u64)>,
    rows: Vec<Row>,
    work: Option<cleaning::Work>,
    review: Option<cleaning::Review>,
    editor: Option<paths::Editor>,
    search: String,
    filter: usize,
    state: usize,
    detail: Option<String>,
    date: String,
    status: String,
    kind: String,
    effect: Option<(usize, bool)>,
    glass_ok: bool,
    blocked: bool,
}
impl App {
    pub fn new() -> Self {
        let base = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_owned();
        Self::at(base)
    }
    fn at(base: PathBuf) -> Self {
        let mut message = String::new();
        let mut settings = Settings::default();
        let mut disabled = Selection::default();
        let mut targets = vec![];
        let result = (|| -> Result<()> {
            init(&base)?;
            settings = read(&base, "settings.json")?;
            disabled = read(&base, "selection.json")?;
            targets = read_targets(&base)?;
            Ok(())
        })();
        let blocked = result.is_err();
        if let Err(e) = result {
            message = format!("Operações bloqueadas: {e}")
        }
        settings.theme = settings.theme.min(2);
        settings.scale = settings.scale.clamp(0.8, 1.6);
        settings.glass = settings.glass.min(2);
        let records = history(&base).unwrap_or_else(|e| {
            message = e.to_string();
            vec![]
        });
        Self {
            base,
            settings,
            disabled,
            targets,
            page: 0,
            message,
            records,
            drives: drives(),
            rows: vec![],
            work: None,
            review: None,
            editor: None,
            search: String::new(),
            filter: 0,
            state: 0,
            detail: None,
            date: String::new(),
            status: String::new(),
            kind: String::new(),
            effect: None,
            glass_ok: false,
            blocked,
        }
    }
    fn persist(&mut self) {
        if let Err(e) = write(&self.base, "settings.json", &self.settings) {
            self.message = e.to_string()
        }
    }
    fn theme(&mut self, ctx: &Context, _frame: &eframe::Frame) -> Color32 {
        let s = &self.settings;
        let dark = match s.theme {
            1 => true,
            2 => false,
            _ => ctx.input(|i| i.raw.system_theme != Some(Theme::Light)),
        };
        if self.effect != Some((s.glass, dark)) {
            #[cfg(windows)]
            {
                use window_vibrancy::*;
                let _ = clear_acrylic(_frame);
                let _ = clear_mica(_frame);
                self.glass_ok = match s.glass {
                    1 => apply_acrylic(_frame, Some((20, 30, 45, 30))).is_ok(),
                    2 => apply_mica(_frame, Some(dark)).is_ok(),
                    _ => false,
                };
            }
            self.effect = Some((s.glass, dark))
        }
        let mut v = if dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        let [r, g, b] = s.accent;
        v.selection.bg_fill = Color32::from_rgb(r, g, b);
        v.panel_fill = if dark {
            Color32::from_rgb(20, 29, 45)
        } else {
            Color32::WHITE
        };
        v.window_fill = v.panel_fill;
        v.widgets.inactive.bg_fill = if dark {
            Color32::from_rgb(36, 49, 70)
        } else {
            Color32::from_rgb(226, 234, 248)
        };
        v.widgets.inactive.weak_bg_fill = v.widgets.inactive.bg_fill;
        v.override_text_color = Some(if dark {
            Color32::from_rgb(228, 236, 250)
        } else {
            Color32::from_rgb(30, 44, 68)
        });
        let alpha = if self.glass_ok {
            s.opacity.max(100)
        } else {
            255
        };
        ctx.set_visuals(v);
        ctx.style_mut(|style| {
            style.animation_time = if s.animate { 0.18 } else { 0. };
            style.spacing.item_spacing = vec2(9., 10.);
            style.spacing.button_padding = vec2(13., 9.);
        });
        if (ctx.zoom_factor() - s.scale).abs() > 0.01 {
            ctx.set_zoom_factor(s.scale)
        }
        if dark {
            Color32::from_rgba_unmultiplied(10, 17, 30, alpha)
        } else {
            Color32::from_rgba_unmultiplied(241, 246, 253, alpha)
        }
    }
}
impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        let bg = self.theme(ctx, frame);
        self.poll(ctx);
        let compact = self.settings.compact;
        SidePanel::left("nav")
            .exact_width(if compact { 68. } else { 218. })
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(21.);
                if ui
                    .button(
                        RichText::new(if compact { "☰" } else { "☰    CleanUp" })
                            .size(21.)
                            .strong(),
                    )
                    .on_hover_text("Recolher ou expandir")
                    .clicked()
                {
                    self.settings.compact = !compact;
                    self.persist()
                }
                ui.add_space(30.);
                for (i, (glyph, title)) in NAV.iter().enumerate() {
                    let label = if compact {
                        glyph.to_string()
                    } else {
                        format!("{glyph}    {title}")
                    };
                    if ui
                        .add_enabled(
                            self.work.is_none() && self.editor.is_none(),
                            Button::new(RichText::new(label).size(15.))
                                .selected(self.page == i)
                                .min_size(vec2(ui.available_width(), 43.)),
                        )
                        .on_hover_text(*title)
                        .clicked()
                    {
                        self.page = i;
                        self.search.clear();
                        self.detail = None;
                    }
                }
                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    ui.add_space(15.);
                    ui.weak(if compact {
                        "3.1"
                    } else {
                        "3.1.0  •  BETA  1"
                    });
                });
            });
        self.content(ctx, bg)
    }
}
impl App {
    fn content(&mut self, ctx: &Context, bg: Color32) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(bg).inner_margin(24))
            .show(ctx, |ui| {
                ui.heading(RichText::new(NAV[self.page].1).size(28.));
                if !self.message.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("×").clicked() {
                            self.message.clear()
                        }
                        ui.label(&self.message);
                    });
                }
                ui.separator();
                ScrollArea::vertical()
                    .id_salt(self.page)
                    .show(ui, |ui| match self.page {
                        0 => self.dashboard(ui),
                        1 => self.cleaning(ui),
                        2 => self.paths(ui),
                        3 => self.history_page(ui),
                        4 => self.preferences(ui),
                        _ => self.about(ui),
                    });
            });
    }
    fn about(&mut self, ui: &mut Ui) {
        ui.heading("CleanUp 3.1.0-beta.1");
        ui.label("Utilitário portátil para Windows x64 • Rust • Licença MIT");
        ui.label("Desenvolvido por Max. Interface com egui e eframe. Em validação nativa.");
        ui.label("Execução manual e local. Nenhum dado é enviado.");
        for name in ["README.md", "CHANGELOG.md", "LICENSE"] {
            if ui.button(name).clicked()
                && let Err(e) = open(&self.base.join(name))
            {
                self.message = e.to_string()
            }
        }
    }
}
fn card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(ui.visuals().panel_fill)
        .corner_radius(14)
        .inner_margin(18)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            body(ui);
        });
}
fn primary(ui: &mut Ui, label: &str) -> bool {
    ui.add(
        Button::new(RichText::new(label).color(Color32::WHITE).strong())
            .fill(ui.visuals().selection.bg_fill)
            .corner_radius(9),
    )
    .clicked()
}

#[test]
fn six_pages_render_without_starting_jobs() {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = App::at(tmp.path().to_owned());
    let ctx = Context::default();
    app.drives = vec![("Teste".into(), 1024, 256)];
    for page in 0..NAV.len() {
        app.page = page;
        let out = ctx.run(Default::default(), |ctx| app.content(ctx, Color32::BLACK));
        assert!(!out.shapes.is_empty());
        assert!(app.work.is_none());
    }
    assert!(!tmp.path().join("logs").exists());
}
