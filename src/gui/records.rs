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
                            && n.contains(&cal.filter)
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
    }
}
