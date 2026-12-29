mod alerts;
#[cfg(windows)]
mod desktop;
mod filters;
mod records;
mod settings;
mod titlebar;
mod updates;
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
mod theme;
const NAV: [&str; 6] = [
    "Visão geral",
    "Limpeza",
    "Gerenciar caminhos",
    "Histórico",
    "Configurações",
    "Sobre",
];
fn nav_icon(ui: &Ui, i: usize, c: Pos2, color: Color32) {
    let p = ui.painter();
    let stroke = Stroke::new(1.6_f32, color);
    let line = |x: f32, y: f32, u: f32, v: f32| {
        p.line_segment([c + vec2(x, y), c + vec2(u, v)], stroke);
    };
    match i {
        0 => {
            for x in [-5., 5.] {
                for y in [-5., 5.] {
                    p.rect_filled(
                        Rect::from_center_size(c + vec2(x, y), vec2(7., 7.)),
                        2.,
                        color,
                    );
                }
            }
        }
        1 => {
            for d in [-1., 1.] {
                line(0., -9., d * 3., -3.);
                line(d * 3., -3., d * 9., 0.);
                line(d * 9., 0., d * 3., 3.);
                line(d * 3., 3., 0., 9.);
            }
        }
        2 => {
            p.rect_stroke(
                Rect::from_center_size(c + vec2(0., 1.), vec2(18., 12.)),
                2.,
                stroke,
                StrokeKind::Middle,
            );
            line(-8., -5., -8., -8.);
            line(-8., -8., -2., -8.);
            line(-2., -8., 1., -5.);
        }
        3 => {
            p.circle_stroke(c, 8.5, stroke);
            line(0., -5., 0., 0.);
            line(0., 0., 4., 2.);
        }
        4 => {
            for y in [-6., 0., 6.] {
                line(-8., y, 8., y);
                p.circle_filled(c + vec2(if y == 0. { 4. } else { -4. }, y), 2.6, color);
            }
        }
        _ => {
            p.circle_stroke(c, 8.5, stroke);
            line(0., -1., 0., 5.);
            p.circle_filled(c - vec2(0., 4.), 1.2, color);
        }
    }
}
pub struct App {
    #[cfg(windows)]
    desktop: desktop::Desktop,
    base: PathBuf,
    settings: Settings,
    disabled: Selection,
    targets: Vec<Target>,
    page: usize,
    expanded: bool,
    category: usize,
    query: String,
    reset_targets: bool,
    restore: bool,
    message: String,
    records: Vec<Record>,
    drives: Vec<(String, u64, u64)>,
    rows: Vec<Row>,
    updates: updates::Check,
    alerts: alerts::Center,
    result_since: Instant,
    leaving: bool,
    first_result: bool,
    focus_before: Option<Id>,
    outcome: Option<Result<Outcome>>,
    work: Option<cleaning::Work>,
    review: Option<cleaning::Review>,
    editor: Option<paths::Editor>,
    search: String,
    paths_panel: filters::Panel,
    log_panel: filters::Panel,
    detail: Option<String>,
    maintenance: records::Maintenance,
    calendar: records::Calendar,
    effect: Option<(usize, bool)>,
    glass_ok: bool,
    recycle: bool,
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
        settings.scale = theme::SCALES[theme::preset(settings.scale)];
        settings.glass = settings.glass.min(1);
        let records = history(&base).unwrap_or_else(|e| {
            message = e.to_string();
            vec![]
        });
        Self {
            base,
            #[cfg(windows)]
            desktop: Default::default(),
            settings,
            disabled,
            targets,
            page: 0,
            expanded: false,
            category: 1,
            query: String::new(),
            reset_targets: false,
            restore: false,
            message,
            records,
            drives: drives(),
            rows: vec![],
            updates: Default::default(),
            alerts: Default::default(),
            result_since: Instant::now(),
            leaving: false,
            first_result: false,
            focus_before: None,
            outcome: None,
            work: None,
            review: None,
            editor: None,
            search: String::new(),
            paths_panel: Default::default(),
            log_panel: Default::default(),
            detail: None,
            maintenance: Default::default(),
            calendar: Default::default(),
            effect: None,
            glass_ok: false,
            recycle: false,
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
                self.glass_ok = theme::backdrop(_frame, s.glass == 1, dark);
            }
            self.effect = Some((s.glass, dark))
        }
        let alpha = if self.glass_ok { 183 } else { 255 };
        let bg = theme::palette(ctx, dark, alpha, s.accent);
        ctx.style_mut(|style| {
            style
                .text_styles
                .insert(TextStyle::Body, FontId::proportional(15.));
            style
                .text_styles
                .insert(TextStyle::Button, FontId::proportional(14.));
            style.animation_time = if s.animate && theme::motion_allowed() {
                0.18
            } else {
                0.
            };
            style.spacing.item_spacing = vec2(9., 10.);
            style.spacing.button_padding = vec2(13., 9.);
        });
        if (ctx.zoom_factor() - s.scale).abs() > 0.01 {
            ctx.set_zoom_factor(s.scale)
        }
        bg
    }
}
impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        #[cfg(windows)]
        self.desktop_tick(ctx, frame);
        let bg = self.theme(ctx, frame);
        self.poll(ctx);
        self.updates.tick(ctx, &self.settings);
        self.maintenance(ctx);
        titlebar::show(ctx);
        let compact = self.settings.compact
            || (!self.expanded && (self.page == 4 || ctx.screen_rect().width() < 970.));
        let width = ctx.animate_bool(Id::new("wide"), !compact);
        let compact = width < 0.85;
        SidePanel::left("nav")
            .exact_width(68. + 150. * width)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.);
                if ui
                    .button(
                        RichText::new(if compact { "☰" } else { "☰    Navegação" })
                            .size(15.)
                            .strong(),
                    )
                    .on_hover_text("Recolher ou expandir")
                    .clicked()
                {
                    self.expanded = compact;
                    self.settings.compact = !compact;
                    self.persist()
                }
                self.alerts.bell(ui, compact);
                for (i, title) in NAV.iter().enumerate() {
                    if matches!(i, 2 | 3 | 5) {
                        continue;
                    }
                    if i == 4 {
                        ui.add_space((ui.available_height() - 111.).max(6.));
                        ui.separator();
                    }
                    let response = ui
                        .add_enabled(
                            self.outcome.is_none()
                                && self.work.is_none()
                                && self.editor.is_none()
                                && !self.maintaining(),
                            Button::new("")
                                .frame(false)
                                .corner_radius(theme::CONTROL)
                                .min_size(vec2(ui.available_width(), 38.)),
                        )
                        .on_hover_text(*title);
                    let c = response.rect.left_center()
                        + vec2(
                            if compact {
                                response.rect.width() / 2.
                            } else {
                                22.
                            },
                            0.,
                        );
                    let blue = ui.visuals().selection.bg_fill;
                    let selected = self.page == i;
                    let glow = ctx.animate_bool(response.id.with("selected"), selected);
                    if glow > 0. || response.hovered() || response.has_focus() {
                        let fill = if selected {
                            blue.gamma_multiply(0.23 * glow)
                        } else {
                            ui.visuals().widgets.hovered.bg_fill
                        };
                        ui.painter().rect_filled(response.rect, theme::PANEL, fill);
                        ui.painter().rect_stroke(
                            response.rect,
                            theme::PANEL,
                            Stroke::new(
                                1_f32,
                                if response.has_focus() {
                                    blue
                                } else {
                                    blue.gamma_multiply(0.4)
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        if selected {
                            ui.painter().rect_filled(
                                Rect::from_center_size(
                                    response.rect.left_center() + vec2(2., 0.),
                                    vec2(3., 19.),
                                ),
                                2.,
                                blue,
                            );
                        }
                    }
                    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, *title));
                    let ink = ui.visuals().text_color();
                    nav_icon(ui, i, c, if selected { blue } else { ink });
                    if !compact {
                        ui.painter().text(
                            c + vec2(21., 0.),
                            Align2::LEFT_CENTER,
                            *title,
                            FontId::proportional(15.),
                            ink,
                        );
                    }
                    if response.clicked() {
                        self.expanded = false;
                        self.page = i;
                        self.search.clear();
                        self.detail = None;
                    }
                }
                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    ui.add_space(15.);
                    ui.weak(if compact {
                        "3.3"
                    } else {
                        "3.3.1  •  EM VALIDAÇÃO"
                    });
                });
            });
        self.content(ctx, bg);
        if !self.message.is_empty() {
            self.alerts.add(std::mem::take(&mut self.message), true);
        }
        if self.outcome.is_none() && self.review.is_none() {
            self.alerts.show(ctx);
        }
    }
}
impl App {
    fn content(&mut self, ctx: &Context, bg: Color32) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(bg).inner_margin(24))
            .show(ctx, |ui| {
                let page_key = Id::new("page-change");
                let previous = ui.data_mut(|d| {
                    let old = d.get_temp::<usize>(page_key);
                    d.insert_temp(page_key, self.page);
                    old
                });
                if previous != Some(self.page) {
                    ctx.animate_bool_with_time(page_key, false, 0.);
                }
                ui.set_opacity(ctx.animate_bool(page_key, true));
                ui.heading(RichText::new(NAV[self.page]).size(23.).strong());
                ui.separator();
                ScrollArea::vertical()
                    .id_salt(self.page)
                    .show(ui, |ui| match self.page {
                        0 => self.dashboard(ui),
                        1 => self.cleaning(ui),
                        2 => self.preferences(ui),
                        3 => self.preferences(ui),
                        4 => self.preferences(ui),
                        _ => self.about(ui),
                    });
            });
    }
    fn about(&mut self, ui: &mut Ui) {
        logo(ui, 96.);
        ui.heading("CleanUp 3.3.1");
        ui.label("Utilitário portátil para Windows x64 • Rust • Licença MIT");
        ui.label("Desenvolvido por Max. Interface com egui e eframe. Em validação nativa.");
        ui.label("Execução manual e local. A consulta opcional de versões acessa o GitHub.");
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
        .fill(ui.visuals().faint_bg_color)
        .stroke(ui.visuals().window_stroke)
        .corner_radius(theme::PANEL)
        .inner_margin(18)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            body(ui);
        });
}
fn primary(ui: &mut Ui, label: &str) -> bool {
    ui.add(
        Button::new(
            RichText::new(label)
                .color(theme::ink(ui.visuals().selection.bg_fill))
                .strong(),
        )
        .fill(ui.visuals().selection.bg_fill)
        .corner_radius(theme::CONTROL),
    )
    .clicked()
}

#[test]
fn pages_render_without_starting_jobs() {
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

fn logo(ui: &mut Ui, side: f32) {
    let key = Id::new("cleanup-logo");
    let texture = ui
        .ctx()
        .data_mut(|d| d.get_temp::<TextureHandle>(key))
        .unwrap_or_else(|| {
            let icon =
                eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png")).unwrap();
            let tex = ui.ctx().load_texture(
                "logo",
                ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                ),
                TextureOptions::LINEAR,
            );
            ui.ctx().data_mut(|d| d.insert_temp(key, tex.clone()));
            tex
        });
    ui.image((texture.id(), vec2(side, side)));
}
