use super::*;
use cleanup::engine::Event;
pub(super) struct Work {
    job: Arc<Job>,
    rx: mpsc::Receiver<Event>,
    start: Instant,
    progress: (String, usize, usize, usize, usize),
}
pub(super) struct Review {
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
            let _ = tx.send(Event::Done(
                result.unwrap_or_else(|e| format!("Operação interrompida: {e}")),
            ));
            ctx.request_repaint();
        });
        self.page = 1;
        self.message.clear();
        self.rows.clear();
        self.work = Some(Work {
            job,
            rx,
            start: Instant::now(),
            progress: Default::default(),
        })
    }
    pub(super) fn poll(&mut self, ctx: &Context) {
        let Some(w) = self.work.as_mut() else { return };
        ctx.request_repaint_after(Duration::from_millis(150));
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            w.job.stop.store(true, Ordering::Release);
            self.message = "Cancelando. Aguarde o resumo e feche novamente.".into();
        }
        loop {
            let ev = match w.rx.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Empty) => break,
                _ => Event::Done("Tarefa interrompida".into()),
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
                Event::Review(paths, tx) => {
                    self.review = Some(Review {
                        answers: vec![false; paths.len()],
                        paths,
                        first: true,
                        tx,
                    })
                }
                Event::Done(text) => {
                    self.calendar.files = None;
                    self.message = text;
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
        if let Some(w) = &self.work {
            let (path, i, n, j, m) = &w.progress;
            ui.label(format!(
                "{}   •   {} s   •   {} arquivos",
                w.job.mode.label(),
                w.start.elapsed().as_secs(),
                j
            ));
            ui.label(path);
            let f = *j as f32 / (*m).max(1) as f32;
            ui.add(
                ProgressBar::new((*i as f32 + if *m == 0 { 0. } else { f }) / (*n).max(1) as f32)
                    .text(format!("Destino {} de {n}", i + 1)),
            );
            if *m == 0 {
                ui.horizontal(|ui| {
                    if self.review.is_none() {
                        ui.spinner();
                    }
                    ui.label("Inventário • total conhecido ao fim da análise");
                });
            } else {
                ui.add(ProgressBar::new(f).text(format!("{j} de {m}")));
            }
            if ui.button("Cancelar operação").clicked() {
                w.job.stop.store(true, Ordering::Release)
            }
        } else {
            ui.add_enabled_ui(!self.blocked, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for clean in [false, true] {
                        for advanced in [false, true] {
                            let mode = Mode { clean, advanced };
                            if ui.button(mode.label()).clicked() {
                                self.start(ui.ctx(), mode);
                            }
                        }
                    }
                });
            });
            ui.weak("O modo avançado inclui CrashDumps. A simulação preserva todos os arquivos.");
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
