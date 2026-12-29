use super::*;
use chrono::{Datelike, Local, Months, NaiveDate};
use std::fs;
const MONTHS: [&str; 12] = [
    "Janeiro",
    "Fevereiro",
    "Março",
    "Abril",
    "Maio",
    "Junho",
    "Julho",
    "Agosto",
    "Setembro",
    "Outubro",
    "Novembro",
    "Dezembro",
];
pub struct Calendar {
    cursor: NaiveDate,
    months: bool,
    show: bool,
    filter: String,
    pub(super) files: Option<Vec<String>>,
    selected: String,
}
impl Default for Calendar {
    fn default() -> Self {
        Self {
            cursor: Local::now().date_naive().with_day(1).unwrap(),
            months: false,
            show: false,
            filter: String::new(),
            files: None,
            selected: String::new(),
        }
    }
}
fn files(base: &std::path::Path) -> Result<Vec<String>> {
    let dir = base.join("logs");
    if !dir.try_exists()? {
        return Ok(vec![]);
    }
    #[cfg(windows)]
    let _lock = cleanup::windows::guard(&dir)?;
    let mut list = vec![];
    for item in dir.read_dir()? {
        let file = item?;
        let name = file.file_name().to_string_lossy().into_owned();
        if file.file_type()?.is_file() && name.ends_with(".log") {
            list.push(name)
        }
    }
    list.sort_by_cached_key(|s| {
        std::cmp::Reverse(s.split_once('_').map_or(s.as_str(), |v| v.1).to_owned())
    });
    Ok(list)
}
impl Calendar {
    fn picker(&mut self, ui: &mut Ui) {
        let date = self.cursor;
        let year = date.year();
        ui.horizontal(|ui| {
            if ui.button("‹").clicked() {
                self.cursor = date
                    .checked_sub_months(Months::new(if self.months { 12 } else { 1 }))
                    .unwrap_or(date)
            }
            let title = if self.months {
                year.to_string()
            } else {
                format!("{} de {year}", MONTHS[date.month0() as usize])
            };
            if ui.button(title).clicked() {
                self.months = !self.months
            }
            if ui.button("›").clicked() {
                self.cursor = date
                    .checked_add_months(Months::new(if self.months { 12 } else { 1 }))
                    .unwrap_or(date)
            }
        });
        Grid::new("dates").spacing(vec2(4., 4.)).show(ui, |ui| {
            if self.months {
                for (i, m) in MONTHS.iter().enumerate() {
                    if ui
                        .selectable_label(date.month0() == i as u32, &m[..3])
                        .clicked()
                    {
                        self.cursor = date.with_month0(i as u32).unwrap();
                        self.months = false
                    }
                    if i % 4 == 3 {
                        ui.end_row()
                    }
                }
            } else {
                for t in ["D", "S", "T", "Q", "Q", "S", "S"] {
                    ui.strong(t);
                }
                ui.end_row();
                let mut offset = date.weekday().num_days_from_sunday();
                for _ in 0..offset {
                    ui.label("");
                }
                for day in 1..=31 {
                    let Some(d) = date.with_day(day) else { break };
                    if ui
                        .selectable_label(self.filter == d.to_string(), day.to_string())
                        .clicked()
                    {
                        self.filter = d.to_string();
                        self.show = false
                    }
                    offset += 1;
                    if offset % 7 == 0 {
                        ui.end_row()
                    }
                }
            }
        });
        ui.horizontal(|ui| {
            for (label, fmt) in [("Ano todo", "%Y"), ("Mês todo", "%Y-%m")] {
                if ui.button(label).clicked() {
                    self.filter = date.format(fmt).to_string();
                    self.show = false
                }
            }
        });
    }
}
impl App {
    pub(super) fn history_page(&mut self, ui: &mut Ui) {
        let cal = &mut self.calendar;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text("Pesquisar nome")
                    .desired_width(145.),
            );
            if ui
                .button(if cal.filter.is_empty() {
                    "Calendário"
                } else {
                    &cal.filter
                })
                .clicked()
            {
                cal.show = !cal.show
            }
            if ui.button("Limpar filtros").clicked() {
                self.search.clear();
                cal.filter.clear()
            }
            if ui.button("Abrir pasta").clicked()
                && let Err(e) = open(&self.base.join("logs"))
            {
                self.message = e.to_string()
            }
            if ui.button("Atualizar").clicked() {
                cal.files = None
            }
        });
        if cal.show {
            card(ui, |ui| cal.picker(ui))
        }
        if cal.files.is_none() {
            cal.files = Some(files(&self.base).unwrap_or_else(|e| {
                self.message = e.to_string();
                vec![]
            }))
        }
        if let Some(text) = &self.detail {
            ui.strong(&cal.selected);
            let mut close = false;
            ui.horizontal_wrapped(|ui| {
                close = ui.button("Voltar").clicked();
                if ui.button("Copiar").clicked() {
                    ui.ctx().copy_text(text.clone())
                }
                #[cfg(windows)]
                if ui.button("Exportar").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .set_file_name(&cal.selected)
                        .save_file()
                {
                    use std::io::Write;
                    if let Err(e) =
                        fs::File::create_new(path).and_then(|mut f| f.write_all(text.as_bytes()))
                    {
                        self.message = e.to_string()
                    }
                }
            });
            ScrollArea::both().max_height(305.).show(ui, |ui| {
                ui.monospace(text);
            });
            if close {
                self.detail = None
            }
        } else {
            let mut found = false;
            ScrollArea::vertical()
                .id_salt("names")
                .max_height(250.)
                .show(ui, |ui| {
                    for name in cal.files.iter().flatten().filter(|n| {
                        n.to_lowercase().contains(&self.search.to_lowercase())
                            && matches_date(n, &cal.filter)
                    }) {
                        found = true;
                        if ui.selectable_label(false, name).clicked() {
                            let p = self.base.join("logs").join(name);
                            let read = || -> Result<String> {
                                #[cfg(windows)]
                                let _guard = cleanup::windows::guard(&self.base.join("logs"))?;
                                #[cfg(windows)]
                                cleanup::windows::stamp(&p)?;
                                fs::read_to_string(&p)
                            };
                            match read() {
                                Ok(t) => {
                                    cal.selected = name.clone();
                                    self.detail = Some(t)
                                }
                                Err(e) => self.message = e.to_string(),
                            }
                        }
                    }
                });
            if !found {
                ui.weak("Nenhum registro encontrado para este filtro.");
            }
        }
        self.policy(ui);
    }
}

use crate::retention::*;
#[derive(Default)]
pub(super) struct Maintenance {
    next: Option<Instant>,
    pending: Option<(bool, Vec<Pair>)>,
    rx: Option<mpsc::Receiver<Result<Outcome>>>,
}
enum Outcome {
    Preview(Vec<Pair>),
    Finished(String),
}
impl App {
    fn retention_job(&mut self, all: bool, execute: Option<Vec<Pair>>, auto: bool) {
        if self.maintenance.rx.is_some() || self.work.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let base = self.base.clone();
        let rule = self.settings.retention;
        self.maintenance.rx = Some(rx);
        std::thread::spawn(move || {
            let run = || -> Result<Outcome> {
                if let Some(pairs) = execute {
                    return Ok(Outcome::Finished(purge(&base, pairs)));
                }
                let selection = preview(
                    &base,
                    if all {
                        None
                    } else {
                        Some(rule.cutoff(today())?)
                    },
                )?;
                Ok(if auto {
                    Outcome::Finished(if selection.is_empty() {
                        String::new()
                    } else {
                        purge(&base, selection)
                    })
                } else {
                    Outcome::Preview(selection)
                })
            };
            let _ = tx.send(run());
        });
    }
    pub(super) fn maintenance(&mut self, ctx: &Context) {
        if let Some(rx) = &self.maintenance.rx {
            ctx.request_repaint_after(Duration::from_millis(150));
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.message = "Aguarde o término da manutenção dos registros.".into()
            }
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return,
                Ok(Ok(Outcome::Preview(list))) => self.maintenance.pending = Some((false, list)),
                Ok(Ok(Outcome::Finished(msg))) => {
                    if !msg.is_empty() {
                        self.message = msg
                    }
                    self.calendar.files = None;
                    self.detail = None;
                    match history(&self.base) {
                        Ok(r) => self.records = r,
                        Err(e) => self.message = e.to_string(),
                    }
                }
                Ok(Err(e)) => self.message = e.to_string(),
                Err(_) => self.message = "Manutenção interrompida".into(),
            }
            self.maintenance.rx = None;
        }
        if let Some((enable, items)) = &self.maintenance.pending {
            let mut confirm = false;
            let mut cancel = false;
            let rule = self.settings.retention;
            let dialog=Modal::new(Id::new("retention")).show(ctx,|ui|{
ui.set_width(420.);
if *enable{ui.heading("Ativar retenção automática?");
ui.label(format!("Excluir pares completos anteriores a {} {} ao abrir o aplicativo e a cada 6 horas enquanto ele estiver em execução.",rule.count,["dias","semanas","meses"][rule.unit]));}
else{ui.heading("Excluir registros permanentemente?");
ui.label(format!("{} pares de logs. A ação não pode ser desfeita.",items.len()));
ScrollArea::vertical().max_height(220.).show(ui,|ui|{for pair in items{ui.label(format!("cleanup + history • {}",pair.id));}});}
ui.horizontal(|ui|{
cancel=ui.button("Cancelar").clicked();
confirm=ui.add_enabled(*enable||!items.is_empty(),Button::new(if *enable{"Ativar retenção"}else{"Excluir registros"})).clicked();
});
});
            if cancel || dialog.should_close() {
                self.maintenance.pending = None
            } else if confirm {
                let (enable, pairs) = self.maintenance.pending.take().unwrap();
                if enable {
                    self.settings.retention.enabled = true;
                    if let Err(e) = write(&self.base, "settings.json", &self.settings) {
                        self.settings.retention.enabled = false;
                        self.message = e.to_string()
                    }
                    self.maintenance.next = None;
                } else {
                    self.retention_job(false, Some(pairs), false)
                }
            }
            return;
        }
        if self.settings.retention.enabled && cfg!(windows) && !self.blocked {
            ctx.request_repaint_after(Duration::from_secs(60));
            if self.work.is_none()
                && self.editor.is_none()
                && self.maintenance.next.is_none_or(|t| t <= Instant::now())
            {
                self.maintenance.next = Some(Instant::now() + Duration::from_secs(21600));
                self.retention_job(false, None, true);
            }
        }
    }
    fn policy(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.strong("Retenção de registros");
        let rule = &mut self.settings.retention;
        rule.unit = rule.unit.min(2);
        ui.horizontal_wrapped(|ui| {
            ui.label("Manter por");
            ui.add_enabled_ui(!rule.enabled, |ui| {
                ui.add(DragValue::new(&mut rule.count).range(1..=u32::MAX));
                ComboBox::from_id_salt("period")
                    .selected_text(["Dias", "Semanas", "Meses"][rule.unit])
                    .show_ui(ui, |ui| {
                        for (i, u) in ["Dias", "Semanas", "Meses"].iter().enumerate() {
                            ui.selectable_value(&mut rule.unit, i, *u);
                        }
                    });
            });
        });
        let cut = rule.cutoff(today());
        if let Ok(d) = cut {
            ui.weak(format!(
                "Antigos • anteriores a {d}. A seleção ignora os filtros da lista."
            ));
        } else {
            ui.label("Período inválido.");
        }
        if cfg!(windows) && self.maintenance.rx.is_none() {
            let mut request = None;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        cut.is_ok() || rule.enabled,
                        Button::new(if rule.enabled {
                            "Desativar retenção automática"
                        } else {
                            "Ativar retenção automática"
                        }),
                    )
                    .clicked()
                {
                    if rule.enabled {
                        rule.enabled = false
                    } else {
                        self.maintenance.pending = Some((true, vec![]))
                    }
                }
                if ui
                    .add_enabled(cut.is_ok(), Button::new("Revisar antigos"))
                    .clicked()
                {
                    request = Some(false)
                }
                if ui.button("Revisar todos").clicked() {
                    request = Some(true)
                }
            });
            if let Some(all) = request {
                self.retention_job(all, None, false)
            }
        }
    }
    pub(super) fn maintaining(&self) -> bool {
        self.maintenance.rx.is_some() || self.maintenance.pending.is_some()
    }
}

fn matches_date(name: &str, filter: &str) -> bool {
    filter.is_empty()
        || name
            .split_once('_')
            .is_some_and(|(_, stamp)| stamp.starts_with(filter))
}
#[test]
fn filters_by_operation_date() {
    for key in ["", "2024", "2024-02", "2024-02-29"] {
        assert!(matches_date("history_2024-02-29_14-00-00-123.log", key));
    }
    assert!(!matches_date("cleanup_2023-02-28_20-24-00-000.log", "2024"));
}
