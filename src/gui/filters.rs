use super::*;
use chrono::NaiveDate;
#[derive(Default, Clone, PartialEq)]
pub(super) struct Criteria {
    values: [usize; 3],
    date: String,
    end: String,
}
impl Criteria {
    pub fn path(&self, official: bool, on: bool, advanced: bool) -> bool {
        let [kind, state, mode] = self.values;
        (kind == 0 || kind == if official { 1 } else { 2 })
            && (state == 0 || state == if on { 1 } else { 2 })
            && (mode == 0 || mode == if advanced { 2 } else { 1 })
    }
    fn valid(&self) -> bool {
        self.end.is_empty()
            || (self.date.parse::<NaiveDate>().is_ok()
                && self.end.parse::<NaiveDate>().is_ok()
                && self.end >= self.date)
    }
    pub fn log(&self, name: &str, records: &[Record]) -> bool {
        let [op, mode, state] = self.values;
        let id = name
            .trim_end_matches(".log")
            .split_once('_')
            .map_or("", |(_, id)| id);
        if self.end.is_empty() {
            if !records::matches_date(name, &self.date) {
                return false;
            }
        } else if !id.get(..10).is_some_and(|d| {
            d >= self.date.as_str() && d <= self.end.as_str() && d.parse::<NaiveDate>().is_ok()
        }) {
            return false;
        }
        if self.values == [0; 3] {
            return true;
        }
        let r = records.iter().find(|r| r.id == id);
        let label = r.map_or(String::new(), |r| r.mode.to_lowercase());
        let status = r.map_or(String::new(), |r| r.status.to_lowercase());
        let result = if status.contains("cancel") {
            2
        } else if status.contains("falha")
            || status.contains("interromp")
            || r.is_some_and(|v| v.errors > 0)
        {
            3
        } else if status.contains("concluída") || status.contains("nenhum arquivo") {
            1
        } else {
            4
        };
        (op == 0 || label.contains(["", "simula", "limpeza"][op]))
            && (mode == 0 || label.contains(["", "normal", "avanç"][mode]))
            && (state == 0 || state == result)
    }
}
#[derive(Default)]
pub(super) struct Panel {
    pub applied: Criteria,
    draft: Criteria,
    open: bool,
    section: usize,
    calendar: records::Calendar,
    until: bool,
}
impl Panel {
    fn begin(&mut self) {
        self.open = true;
        self.draft = self.applied.clone();
        self.section = 0;
        self.until = false;
        self.calendar.filter.clear();
    }

    pub fn button(&mut self, ui: &mut Ui, history: bool) {
        let count = self.applied.values.iter().filter(|v| **v != 0).count()
            + usize::from(!self.applied.date.is_empty());
        if ui.button(format!("Filtros  ·  {count}")).clicked() {
            self.begin()
        }
        let id = Id::new(("filters", history));
        let t = ui.ctx().animate_bool(id, self.open);
        if t <= 0. {
            return;
        }
        let groups: &[(&str, &[&str])] = if history {
            &[
                ("Operação", &["Todas", "Simulação", "Limpeza"]),
                ("Categoria", &["Todas", "Normal", "Avançada"]),
                (
                    "Resultado",
                    &[
                        "Todos",
                        "Concluída",
                        "Cancelada",
                        "Com falhas",
                        "Desconhecido",
                    ],
                ),
                ("Período", &[]),
            ]
        } else {
            &[
                ("Tipo", &["Todos", "Oficiais", "Personalizados"]),
                ("Estado", &["Qualquer estado", "Ativos", "Inativos"]),
                ("Categoria", &["Todas", "Normal", "Avançada"]),
            ]
        };
        let mut jump = None;
        let panel = Modal::new(id.with("window")).show(ui.ctx(), |ui| {
            ui.set_opacity(t);
            ui.set_width((ui.ctx().screen_rect().width() - 70.).min(630.));
            ui.horizontal(|ui| {
                ui.heading("Filtros");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("×").clicked() {
                        self.open = false
                    }
                });
            });
            ui.separator();
            let h = (ui.ctx().screen_rect().height() - 185.).clamp(160., 380.);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(vec2(128., h), Layout::top_down(Align::Min), |ui| {
                    for (i, (title, _)) in groups.iter().enumerate() {
                        if ui.selectable_label(self.section == i, *title).clicked() {
                            jump = Some(i)
                        }
                    }
                });
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), h),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ScrollArea::vertical()
                            .id_salt(id)
                            .auto_shrink([false, false])
                            .max_height(h)
                            .show_viewport(ui, |ui, view| {
                                let y = ui.cursor().top();
                                for (i, (title, items)) in groups.iter().enumerate() {
                                    let top = ui.cursor().top();
                                    if top - y <= view.top() + 22. {
                                        self.section = i
                                    }
                                    if jump == Some(i) {
                                        ui.scroll_to_rect(
                                            Rect::from_min_size(
                                                pos2(ui.cursor().left(), top),
                                                Vec2::ZERO,
                                            ),
                                            Some(Align::Min),
                                        );
                                    }
                                    ui.strong(*title);
                                    if i < 3 {
                                        ui.horizontal_wrapped(|ui| {
                                            for (k, item) in items.iter().enumerate() {
                                                ui.selectable_value(
                                                    &mut self.draft.values[i],
                                                    k,
                                                    *item,
                                                );
                                            }
                                        });
                                        ui.add_space(55.);
                                    } else {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.selectable_value(
                                                &mut self.until,
                                                false,
                                                "Data inicial ou período",
                                            );
                                            ui.selectable_value(
                                                &mut self.until,
                                                true,
                                                "Data final",
                                            );
                                        });
                                        if self.draft.date.is_empty() && self.draft.end.is_empty() {
                                            ui.weak("Todos os períodos");
                                        } else if self.draft.end.is_empty() {
                                            ui.label(&self.draft.date);
                                        } else {
                                            ui.label(format!(
                                                "{} até {}",
                                                self.draft.date, self.draft.end
                                            ));
                                        }
                                        if ui.small_button("Remover período").clicked() {
                                            self.draft.date.clear();
                                            self.draft.end.clear();
                                            self.until = false
                                        }
                                        self.calendar.picker(ui);
                                        let selected = std::mem::take(&mut self.calendar.filter);
                                        if !selected.is_empty() {
                                            if self.until {
                                                self.draft.end = selected
                                            } else {
                                                self.draft.date = selected;
                                                self.draft.end.clear()
                                            }
                                        }
                                        if !self.draft.valid() {
                                            ui.label("Escolha dois dias em ordem cronológica.");
                                        }
                                    }
                                    ui.separator();
                                }
                                if !history {
                                    ui.add_space((h - 115.).max(0.));
                                }
                            });
                    },
                );
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Limpar filtros").clicked() {
                    self.draft = Criteria::default();
                    self.until = false
                }
                ui.add_enabled_ui(self.draft.valid(), |ui| {
                    if primary(ui, "Ver resultados") {
                        self.applied = self.draft.clone();
                        self.open = false
                    }
                });
            });
        });
        if panel.should_close() {
            self.open = false
        }
    }
}
#[test]
fn combinations() {
    let mut c = Criteria {
        values: [1, 2, 2],
        ..Default::default()
    };
    assert!(c.path(true, false, true));
    assert!(!c.path(false, false, true));
    let r = Record {
        id: "2024-02-29_22-00-00-000".into(),
        mode: "Simulação avançada".into(),
        status: "Cancelada".into(),
        ..Default::default()
    };
    c.date = "2024-02-28".into();
    c.end = "2024-03-01".into();
    let name = "cleanup_2024-02-29_22-00-00-000.log";
    assert!(c.log(name, &[r]));
    assert!(!c.log(name, &[]));
    c.end = "2024-01-01".into();
    assert!(!c.valid());
}
#[test]
fn discarded_draft_is_not_applied() {
    let mut panel = Panel::default();
    panel.begin();
    panel.draft.values = [1, 1, 1];
    panel.open = false;
    panel.begin();
    assert_eq!(panel.draft.values, [0; 3]);
    assert!(panel.applied.path(false, false, true));
}
