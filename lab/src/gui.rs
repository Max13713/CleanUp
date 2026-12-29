use cleanup_ai_lab::{report::Report, *};
use eframe::egui::{self, Color32, RichText};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};
enum Event {
    Status(String, usize),
    Done(Vec<Report>, String),
}
struct App {
    paths: [String; 2],
    device: &'static str,
    limit: usize,
    status: String,
    step: usize,
    cancel: Arc<AtomicBool>,
    worker: Option<mpsc::Receiver<Event>>,
    results: Vec<Report>,
}
impl Default for App {
    fn default() -> Self {
        Self {
            paths: Default::default(),
            device: "CPU",
            limit: 600,
            status: "Pronto para executar as regras Rust.".into(),
            step: 0,
            cancel: Default::default(),
            worker: None,
            results: vec![],
        }
    }
}
impl App {
    fn launch(&mut self, ai: bool) {
        let (tx, rx) = mpsc::channel();
        self.worker = Some(rx);
        self.results.clear();
        self.step = 0;
        self.status = "Medindo referência Rust…".into();
        self.cancel = Default::default();
        let cancel = self.cancel.clone();
        let paths = self.paths.clone();
        let device = self.device;
        let limit = self.limit;
        std::thread::spawn(move || {
            let mut results = vec![];
            let run = || -> Result<()> {
                results.push(report::bench(None, "CPU", None, limit, |c| {
                    Ok(Some(rules(c)))
                })?);
                if ai {
                    for (i, path) in paths.iter().enumerate() {
                        let path = path.trim().trim_matches('"');
                        if path.is_empty() {
                            continue;
                        }
                        let name = MODELS[i].0;
                        tx.send(Event::Status(format!("Verificando {name}…"), 0))?;
                        let path = std::path::Path::new(path);
                        let r = model::run(path, device, limit, Some(i), |n| {
                            let _ = tx
                                .send(Event::Status(format!("{name} · {device} · {n}/{limit}"), n));
                            !cancel.load(Ordering::Relaxed)
                        })?;
                        results.push(r);
                    }
                }
                Ok(())
            };
            let mut run = run;
            let message = match run() {
                Ok(()) => "Concluído".into(),
                Err(e) => format!("Interrompido: {e}"),
            };
            let saved = if results.is_empty() {
                String::new()
            } else {
                report::save(&results).unwrap_or_else(|e| format!("Erro ao salvar: {e}"))
            };
            let _ = tx.send(Event::Done(results, format!("{message} · {saved}")));
        });
    }
    fn poll(&mut self) {
        while let Some(rx) = &self.worker {
            match rx.try_recv() {
                Ok(Event::Status(msg, n)) => {
                    self.status = msg;
                    self.step = n
                }
                Ok(Event::Done(rows, msg)) => {
                    self.results = rows;
                    self.status = msg;
                    self.worker = None
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    self.status = "Falha no processo de medição".into();
                    self.worker = None
                }
            }
        }
    }
    fn draw(&mut self, ctx: &egui::Context) {
        self.poll();
        let busy = self.worker.is_some();
        if busy {
            ctx.request_repaint_after(Duration::from_millis(100));
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.cancel.store(true, Ordering::Relaxed)
            }
        }
        let mint = Color32::from_rgb(89, 227, 191);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(14,23,35)).inner_margin(24)).show(ctx,|ui|{
 ui.spacing_mut().item_spacing.y=9.;
 egui::ScrollArea::vertical().show(ui,|ui|{
 ui.label(RichText::new("BENCHMARK LOCAL    /    0.1.0").strong().color(mint));
 ui.heading(RichText::new("CleanUp AI Lab").size(30.));
 ui.label("Somente cenários fictícios. Cole os caminhos completos dos GGUF Q4_K_M para comparar com Rust.");
 ui.add_space(6.);
 ui.add_enabled_ui(!busy,|ui|{
 for (i,p) in self.paths.iter_mut().enumerate(){
 ui.label(MODELS[i].0);ui.add(egui::TextEdit::singleline(p).hint_text("Opcional · caminho do arquivo .gguf").desired_width(f32::INFINITY));
 }
 ui.horizontal_wrapped(|ui|{
 ui.label("Aceleração");for d in ["CPU","CUDA","Vulkan"]{ui.selectable_value(&mut self.device,d,d);}
 ui.separator();ui.label("Casos");for n in [1,30,600]{ui.selectable_value(&mut self.limit,n,n.to_string());}
 });
 ui.horizontal_wrapped(|ui|{
 if ui.button("Executar regras Rust").clicked(){self.launch(false)}
 let any=self.paths.iter().any(|s|!s.trim().is_empty());
 if ui.add_enabled(any,egui::Button::new(RichText::new("Comparar modelos").color(Color32::BLACK)).fill(mint)).clicked(){self.launch(true)}
 });
 });
 if busy{
 ui.add(egui::ProgressBar::new(self.step as f32/self.limit as f32).animate(true));
 if ui.button("Cancelar após o caso atual").clicked(){self.cancel.store(true,Ordering::Relaxed)}
 }
 ui.label(RichText::new(&self.status).color(mint));
 ui.separator();ui.heading("Resultados");
 if self.results.is_empty(){ui.label("Acurácia, precisão, duração e consumo aparecerão aqui.");}
 for r in &self.results{
 egui::Frame::group(ui.style()).show(ui,|ui|{ui.set_min_width(ui.available_width());ui.label(r.summary());ui.add(egui::ProgressBar::new(r.accuracy as f32/100.).fill(mint));});
 }
 ui.small("CPU e RAM dos processos · GPU e VRAM globais da NVIDIA 0 · N/D indica ausência de leitura. Relatórios HTML, JSON e CSV em reports/.");
 });
 });
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.draw(ctx)
    }
}
pub fn open() -> Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([850., 760.]),
        ..Default::default()
    };
    eframe::run_native(
        "CleanUp AI Lab",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::<App>::default())
        }),
    )?;
    Ok(())
}
#[test]
fn headless() {
    let mut a = App::default();
    let ctx = egui::Context::default();
    let frame = ctx.run(Default::default(), |c| a.draw(c));
    assert!(!frame.shapes.is_empty());
    a.launch(false);
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(50));
        a.poll();
        if a.worker.is_none() {
            break;
        }
    }
    assert_eq!(a.results[0].cases, 600);
    let dir = a
        .status
        .strip_prefix("Concluído · reports/")
        .expect("exportação completa");
    let read = |ext: &str| std::fs::read_to_string(format!("reports/{dir}/results.{ext}")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&read("json")).unwrap();
    let rows = json[0]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 600);
    assert_eq!(
        rows.iter()
            .filter(|r| r["raw"] == r["case"]["expected"])
            .count(),
        571
    );
    assert_eq!(json[0]["false_cache"], 0);
    assert_eq!(read("csv").lines().count(), 601);
    assert_eq!(read("html").matches("<tr><td>").count(), 600);
    let _ = ctx.run(Default::default(), |c| a.draw(c));
}
