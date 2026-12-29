use super::*;
use cleanup::engine::Event;
pub(super) struct Work {
    job: Arc<Job>,
    rx: mpsc::Receiver<Event>,
    counters: (usize, u64),
    closing: bool,
    start: Instant,
    progress: (String, usize, usize, usize, usize),
}
pub(super) struct Review {
    bin: String,
    paths: Vec<String>,
    answers: Vec<bool>,
    first: bool,
    tx: mpsc::Sender<Vec<String>>,
}
impl App {
    pub(super) fn start(&mut self, ctx: &Context, mode: Mode) {
        if self.blocked || self.work.is_some() || self.maintaining() {
            return;
        }
        let job = Arc::new(Job {
            mode,
            disabled: self.disabled.clone(),
            recycle: self.recycle,
            hidden: self.settings.hidden,
            stop: false.into(),
        });
        let (tx, rx) = mpsc::channel();
        let base = self.base.clone();
        let expected = self.targets.clone();
        let task = job.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = task.run(&base, &expected, |ev| {
                let _ = tx.send(ev);
                ctx.request_repaint()
            });
            let _ = tx.send(Event::Done(result));
            ctx.request_repaint();
        });
        self.page = 1;
        self.message.clear();
        self.rows.clear();
        self.toast = None;
        self.outcome = None;
        self.work = Some(Work {
            job,
            rx,
            counters: (0, 0),
            closing: false,
            start: Instant::now(),
            progress: Default::default(),
        })
    }
    pub(super) fn poll(&mut self, ctx: &Context) {
        let Some(w) = self.work.as_mut() else { return };
        ctx.request_repaint_after(Duration::from_millis(150));
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if self.review.is_some() {
                self.review = None;
            } else {
                w.closing = true;
            }
        }
        loop {
            let ev = match w.rx.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Empty) => break,
                _ => Event::Done(Err(cleanup::invalid("Tarefa interrompida"))),
            };
            match ev {
                Event::Row(r) => {
                    if let Some(old) = self.rows.iter_mut().find(|o| o.path == r.path) {
                        *old = r
                    } else {
                        self.rows.push(r)
                    }
                }
                Event::Progress(path, i, n, j, m) => w.progress = (path, i, n, j, m),
                Event::Review(bin, paths, tx) => {
                    self.review = Some(Review {
                        bin,
                        answers: vec![false; paths.len()],
                        paths,
                        first: true,
                        tx,
                    })
                }
                Event::Counters(n, b) => w.counters = (n, b),
                Event::Done(text) => {
                    self.calendar.files = None;
                    match text {
                        Ok(o) => {
                            let category = if o.stats.errors > 0 {
                                2
                            } else {
                                usize::from(o.mode.clean)
                            };
                            if self.settings.notifications[category] && o.status != "Cancelada" {
                                self.toast = Some((
                                    Instant::now() + Duration::from_secs(4),
                                    o.status.clone(),
                                ));
                            }
                            self.outcome = Some(o)
                        }
                        Err(e) => self.message = format!("Interrompida • {e}"),
                    };
                    self.review = None;
                    self.work = None;
                    self.drives = drives();
                    if let Ok(h) = history(&self.base) {
                        self.records = h
                    }
                    break;
                }
            }
        }
    }
    pub(super) fn cleaning(&mut self, ui: &mut Ui) {
        use pages::{metric, short};
        if let Some(w) = &mut self.work {
            let (path, i, n, j, m) = w.progress.clone();
            card(ui, |ui| {
                ui.heading(format!(
                    "{}   •   {} s",
                    w.job.mode.label(),
                    w.start.elapsed().as_secs()
                ));
                ui.label(path);
                if n > 0 {
                    ui.add(
                        ProgressBar::new(i as f32 / n as f32)
                            .text(format!("Destino {} de {n}", i + 1)),
                    );
                }
                if m == 0 {
                    ui.horizontal(|ui| {
                        if self.review.is_none() {
                            ui.spinner();
                        }
                        ui.label(format!("Inventário   •   {j} arquivos nesta pasta"));
                    });
                } else {
                    ui.add(
                        ProgressBar::new(j.saturating_sub(1) as f32 / m as f32)
                            .text(format!("Processando {j} de {m}")),
                    );
                }
                ui.label(format!(
                    "Analisados   {}   •   {}",
                    self.rows.iter().map(|r| r.files).sum::<usize>(),
                    short(self.rows.iter().map(|r| r.bytes).sum())
                ));
                if w.job.mode.clean {
                    ui.label(format!(
                        "Excluídos   {}   •   {} liberados (estimativa)",
                        w.counters.0,
                        short(w.counters.1)
                    ));
                    ui.weak("Cancelar não recupera os arquivos já removidos.");
                }
                if ui.button("Cancelar operação").clicked() {
                    w.job.stop.store(true, Ordering::Release)
                }
            });
            if w.closing && self.review.is_none() {
                Modal::new(Id::new("wait")).show(ui.ctx(),|ui|{
ui.heading("Operação em andamento");
ui.label("O cancelamento preserva os itens restantes. Arquivos excluídos não serão recuperados.");
if ui.button("Aguardar").clicked(){w.closing=false}
if ui.button("Cancelar operação").clicked(){w.job.stop.store(true,Ordering::Release);w.closing=false}
});
            }
        } else if let Some(o) = &self.outcome {
            ui.heading(&o.status);
            ui.label(o.mode.label());
            if !o.stats.bin.is_empty() {
                ui.label(&o.stats.bin);
            }
            let s = &o.stats;
            ui.columns(3, |c| {
                metric(
                    &mut c[0],
                    "Analisados",
                    format!("{}  ·  {}", s.found, short(s.bytes)),
                );
                metric(
                    &mut c[1],
                    "Excluídos • espaço estimado",
                    format!("{}  ·  {}", s.deleted, short(s.freed)),
                );
                metric(&mut c[2], "Falhas", s.errors.to_string());
            });
            ui.label(format!(
                "{} links ignorados   •   {} ausentes   •   {} ignorados",
                s.links, s.missing, s.ignored
            ));
            let back = ui
                .horizontal(|ui| {
                    let back = primary(ui, "Voltar");
                    if ui.button("Abrir log").clicked()
                        && let Err(e) = open(&self.base.join(format!("logs/cleanup_{}.log", o.id)))
                    {
                        self.message = e.to_string()
                    }
                    back
                })
                .inner;
            if back {
                self.toast = None;
                self.outcome = None;
                self.rows.clear();
                return;
            }
        } else {
            ui.add_enabled_ui(!self.blocked && !self.maintaining(), |ui| {
                ui.columns(2, |cols| {
                    for (idx, col) in cols.iter_mut().enumerate() {
                        let clean = idx == 1;
                        card(col, |ui| {
                            ui.heading(if clean { "Preparar limpeza" } else { "Simular" });
                            ui.label(if clean {
                                "Revise o inventário antes da exclusão permanente."
                            } else {
                                "Confira o espaço ocupado sem excluir arquivos."
                            });
                            ui.add_space(12.);
                            for advanced in [false, true] {
                                let mode = Mode { clean, advanced };
                                if if !clean && advanced == self.settings.advanced {
                                    primary(ui, mode.label())
                                } else {
                                    ui.button(mode.label()).clicked()
                                } {
                                    self.start(ui.ctx(), mode);
                                }
                            }
                        });
                    }
                });
            });
            ui.weak("CrashDumps participa apenas do modo avançado. Aplicativos abertos são preservados.");
            return;
        }
        if self.rows.is_empty() && self.review.is_none() {
            return;
        }
        ScrollArea::both().max_height(320.).show(ui, |ui| {
            Grid::new("results").striped(true).show(ui, |ui| {
                for h in [
                    "Destino",
                    "Categoria",
                    "Arquivos",
                    "Tamanho",
                    "Status",
                    "Falhas",
                    "Caminho",
                ] {
                    ui.strong(h);
                }
                ui.end_row();
                for r in &self.rows {
                    for v in [
                        r.name.clone(),
                        r.category.clone(),
                        r.files.to_string(),
                        match self.settings.unit {
                            1 => format!("{} B", r.bytes),
                            u @ 2..=4 => format!(
                                "{:.2} {}",
                                r.bytes as f64 / 1024f64.powi(u as i32 - 1),
                                ["KiB", "MiB", "GiB"][u - 2]
                            ),
                            _ => size(r.bytes),
                        },
                        r.status.clone(),
                        r.errors.to_string(),
                        r.path.clone(),
                    ] {
                        ui.label(v);
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(review) = &mut self.review {
            let mut accept = false;
            let mut cancel = false;
            let mode = self.work.as_ref().unwrap().job.mode.label();
            let files: usize = self.rows.iter().map(|r| r.files).sum();
            let bytes: u64 = self.rows.iter().map(|r| r.bytes).sum();
            let dialog=Modal::new(Id::new("review")).show(ui.ctx(),|ui|{
ui.set_width(490.0_f32.min(ui.ctx().screen_rect().width()-60.));
ui.heading(format!("Revisar • {mode}"));
ui.strong(format!("{files} arquivos   •   {} estimados",size(bytes)));
ui.label("A exclusão é permanente e inclui subpastas. Cancelar depois não recupera arquivos removidos.");
ScrollArea::vertical().max_height(ui.ctx().screen_rect().height()*0.48).show(ui,|ui|{
if !review.bin.is_empty(){ui.strong(&review.bin);if let Some(i)=review.paths.iter().position(|v|v==cleanup::bin_scope::LABEL){ui.label("O Shell esvazia toda a Lixeira deste volume. Não será possível restaurar os itens. A contagem e o tamanho serão conferidos novamente.");ui.checkbox(&mut review.answers[i],"Autorizo esvaziar a Lixeira de C:");}}
for row in self.rows.iter().filter(|r|r.files>0){
ui.separator();
ui.strong(format!("{} • {} arquivos • {}",row.name,row.files,size(row.bytes)));
ui.label(&row.path);
if let Some(i)=review.paths.iter().position(|p|p==&row.path){ui.checkbox(&mut review.answers[i],"Autorizo este destino personalizado");}
}
});
ui.horizontal(|ui|{
let no=ui.button("Cancelar");
if review.first{no.request_focus();review.first=false}
cancel=no.clicked();
accept=ui.add_enabled(review.answers.iter().all(|b|*b),Button::new(RichText::new("Excluir permanentemente").color(Color32::WHITE)).fill(Color32::from_rgb(183,32,42))).clicked()
});
});
            if cancel || dialog.should_close() {
                self.review = None;
            } else if accept {
                let _ = review.tx.send(review.paths.clone());
                self.review = None;
            }
        }
    }
}
