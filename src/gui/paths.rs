use super::*;
#[cfg(windows)]
use cleanup::invalid;
type Preview = mpsc::Receiver<Result<(usize, u64)>>;
#[derive(Default)]
pub(super) struct Editor {
    index: usize,
    remove: bool,
    name: String,
    path: String,
    apps: String,
    advanced: bool,
    reviewing: bool,
    rx: Option<Preview>,
    summary: Option<(usize, u64)>,
}
impl Editor {
    #[cfg(windows)]
    fn candidate(&self, app: &App) -> Result<Vec<Target>> {
        let mut all = app.targets.clone();
        if self.index < 16 {
            return Err(invalid("Destino oficial protegido"));
        }
        if self.remove {
            all.remove(self.index);
        } else {
            let t = parse(&format!(
                "{}|{}|{}|{}",
                self.name, self.path, self.apps, self.advanced
            ))?;
            if self.index == all.len() {
                all.push(t)
            } else {
                all[self.index] = t
            }
        }
        cleanup::windows::resolve(&mut all, &app.base)?;
        Ok(all)
    }
    #[cfg(windows)]
    fn preview(&mut self, app: &App, ctx: Context) -> Result<()> {
        let all = self.candidate(app)?;
        let t = all[self.index].clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let res = busy(&t.processes).and_then(|opened| {
                if opened {
                    return Err(invalid("Programa associado aberto"));
                }
                let inv = cleanup::inventory::scan(&t.path, |_| {})?;
                if !inv.errors.is_empty() {
                    return Err(invalid("Análise incompleta. Cadastro bloqueado."));
                }
                Ok((inv.files.len(), inv.bytes))
            });
            let _ = tx.send(res);
            ctx.request_repaint();
        });
        Ok(())
    }
    #[cfg(windows)]
    fn commit(&self, app: &mut App) -> Result<()> {
        let _lock = cleanup::windows::guard(&app.base.join("config"))?;
        if app.targets != read_targets(&app.base)? {
            return Err(invalid("Configuração alterada. Valide novamente."));
        }
        let all = self.candidate(app)?;
        if !self.remove {
            cleanup::windows::guard(&all[self.index].path)?;
        }
        save(&app.base, &all[16..])?;
        app.targets = all;
        app.rows.clear();
        Ok(())
    }
    fn draw(&mut self, ui: &mut Ui, _app: &mut App) -> bool {
        if self.remove {
            self.reviewing = true;
        }
        ui.heading(if self.remove {
            "Remover somente o cadastro"
        } else {
            "Caminho personalizado"
        });
        ui.label(format!("Destino nº {}", self.index + 1));
        if self.remove {
            ui.label(&self.path);
        } else {
            let mut changed = false;
            ui.add_enabled_ui(self.rx.is_none(), |ui| {
                for (label, value) in [
                    ("Nome", &mut self.name),
                    ("Caminho absoluto", &mut self.path),
                    ("Processos associados (opcional)", &mut self.apps),
                ] {
                    ui.label(label);if label.starts_with("Processos"){ui.weak("Se algum destes programas estiver aberto, a pasta será ignorada. Separe nomes sem .exe por ponto e vírgula.");}
                    changed |= ui.text_edit_singleline(value).changed();
                }
                #[cfg(windows)]
                if ui.button("Selecionar pasta").clicked()
                    && let Some(p) = rfd::FileDialog::new()
                        .set_title("Selecionar pasta")
                        .pick_folder()
                {
                    self.path = p.display().to_string();
                    changed = true;
                }
                let prior=self.advanced;settings::toggle(ui,"Somente avançado","",&mut self.advanced);changed|=prior!=self.advanced;
            });
            if changed {
                self.summary = None;
                self.reviewing = false;
            }
            #[cfg(windows)]
            if _app
                .targets
                .get(self.index)
                .is_none_or(|t| t.raw != self.path)
                && self.rx.is_none()
                && ui.button("Analisar pasta").clicked()
            {
                self.summary = None;
                if let Err(e) = self.preview(_app, ui.ctx().clone()) {
                    _app.message = e.to_string()
                }
            }
            if let Some(rx) = &self.rx {
                ui.spinner();
                if let Ok(result) = rx.try_recv() {
                    self.rx = None;
                    match result {
                        Ok(data) => {
                            self.summary = Some(data);
                            self.reviewing = true;
                        }
                        Err(e) => _app.message = e.to_string(),
                    }
                }
            }
            if let Some((n, b)) = self.summary {
                ui.label(format!("{n} arquivos • {} • inclui subpastas", size(b)));
            }
        }
        let mut cancelled = ui.button("Cancelar").clicked();
        let mut save_now = !self.remove
            && _app
                .targets
                .get(self.index)
                .is_some_and(|t| t.raw == self.path)
            && ui.button("Salvar alterações").clicked();
        if self.reviewing {
            let response = Modal::new(Id::new("registration")).show(ui.ctx(), |ui| {
                ui.set_width(420.);
                ui.heading(if self.remove {
                    "Remover cadastro?"
                } else {
                    "Revisar destino"
                });
                ui.strong(&self.name);
                #[cfg(windows)]
                let expanded = self
                    .candidate(_app)
                    .ok()
                    .and_then(|a| a.get(self.index).map(|t| t.path.display().to_string()))
                    .filter(|_| !self.remove);
                #[cfg(not(windows))]
                let expanded: Option<String> = None;
                ui.label(expanded.as_ref().unwrap_or(&self.path));
                if self.remove {
                    ui.label("A pasta e seus arquivos serão preservados.");
                }
                if let Some((n, b)) = self.summary {
                    ui.label(format!("{n} arquivos • {} • inclui subpastas", size(b)));
                }
                ui.horizontal(|ui| {
                    if ui.button("Cancelar").clicked() {
                        self.reviewing = false;
                        cancelled = self.remove
                    }
                    if ui
                        .button(if self.remove {
                            "Remover cadastro"
                        } else {
                            "Salvar destino"
                        })
                        .clicked()
                    {
                        save_now = true
                    }
                });
            });
            if response.should_close() {
                self.reviewing = false;
                cancelled = self.remove;
                save_now = false
            }
        }
        #[cfg(windows)]
        if save_now {
            match self.commit(_app) {
                Ok(()) => {
                    _app.message = "Cadastro atualizado".into();
                    return true;
                }
                Err(e) => {
                    self.reviewing = false;
                    _app.message = e.to_string()
                }
            }
        }
        #[cfg(not(windows))]
        let _ = save_now;
        cancelled
    }
}
impl App {
    pub(super) fn paths(&mut self, ui: &mut Ui) {
        if let Some(mut editor) = self.editor.take() {
            if !editor.draw(ui, self) {
                self.editor = Some(editor)
            }
            return;
        }
        let old = self.disabled.clone();
        if self.paths_panel.applied.path(true, self.recycle, true)
            && "lixeira c:".contains(&self.search.to_lowercase())
        {
            settings::toggle(
                ui,
                "Lixeira • C: • usuário atual",
                "Somente avançado nesta sessão. Fora de Ativar todos.",
                &mut self.recycle,
            );
        }
        ui.weak("Ações em massa afetam todas as pastas, inclusive as ocultas por filtros. Ativar todos não inclui a Lixeira.");
        ui.horizontal_wrapped(|ui|{
if ui.button("Validar configuração").clicked(){
let result=read_targets(&self.base).and_then(|all|{self.disabled=read(&self.base,"selection.json")?;self.targets=all;Ok(())});
self.blocked=result.is_err();self.message=match result{Ok(())=>"Definições válidas. A segurança de cada pasta será conferida durante a análise.".into(),Err(e)=>e.to_string()};
}
if self.blocked{return}
if ui.button("Ativar todos").clicked(){self.disabled.clear()}
if ui.button("Desativar todos").clicked(){self.recycle=false;self.disabled=self.targets.iter().map(|t|t.raw.clone()).collect()}
if ui.button("Restaurar padrão").clicked(){self.reset_targets=true}
if cfg!(windows)&&primary(ui,"+ Adicionar"){self.editor=Some(Editor{index:self.targets.len(),advanced:true,..Default::default()})}
});
        if self.blocked {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text("Pesquisar caminhos")
                    .desired_width(155.),
            );
            self.paths_panel.button(ui, false);
        });
        if self.reset_targets {
            let dialog=Modal::new(Id::new("reset_selection")).show(ui.ctx(),|ui|{
 ui.heading("Restaurar seleção?");
 ui.label("Os 16 destinos oficiais serão ativados e os personalizados serão desativados. Os cadastros serão preservados.");
 if ui.button("Cancelar").clicked(){self.reset_targets=false;}
 if ui.button("Restaurar seleção").clicked(){self.recycle=false;self.disabled=self.targets.iter().skip(16).map(|t|t.raw.clone()).collect();self.reset_targets=false;}
 });
            if dialog.should_close() {
                self.reset_targets = false;
            }
        }
        let mut visible = false;
        ScrollArea::horizontal().show(ui, |ui| {
            Grid::new("paths")
                .min_row_height(30.)
                .spacing(vec2(15., 5.))
                .striped(true)
                .show(ui, |ui| {
                    for title in [
                        "Ativo",
                        "Nome",
                        "Tipo",
                        "Modo",
                        "Status",
                        "Ações",
                        "Processos",
                        "Caminho",
                    ] {
                        ui.strong(title);
                    }
                    ui.end_row();
                    for (i, t) in self.targets.iter().enumerate() {
                        let mut on = !self.disabled.contains(&t.raw);
                        if !self.paths_panel.applied.path(i < 16, on, t.advanced)
                            || !t
                                .line()
                                .to_lowercase()
                                .contains(&self.search.to_lowercase())
                        {
                            continue;
                        }
                        visible = true;
                        settings::switch(ui, &mut on, &t.name);
                        if on == self.disabled.contains(&t.raw) {
                            if on {
                                self.disabled.remove(&t.raw);
                            } else {
                                self.disabled.insert(t.raw.clone());
                            }
                        }
                        ui.label(&t.name);
                        ui.label(if i < 16 { "Oficial" } else { "Personalizado" });
                        ui.label(if t.advanced { "Avançado" } else { "Normal" });
                        ui.label(if on { "Ativo" } else { "Inativo" });
                        ui.horizontal(|ui| {
                            if i < 16 {
                                ui.weak("Protegido");
                            } else if cfg!(windows) {
                                for (label, remove) in [("Editar", false), ("Remover", true)] {
                                    if ui.small_button(label).clicked() {
                                        self.editor = Some(Editor {
                                            index: i,
                                            name: t.name.clone(),
                                            path: t.raw.clone(),
                                            apps: t.processes.join(";"),
                                            advanced: t.advanced,
                                            remove,
                                            ..Default::default()
                                        })
                                    }
                                }
                            }
                        });
                        ui.label(t.processes.join(";"));
                        ui.label(&t.raw);
                        ui.end_row();
                    }
                });
        });
        if !visible {
            ui.weak("Nenhuma pasta corresponde à pesquisa e aos filtros.");
        }
        if self.disabled != old {
            self.rows.clear();
            if let Err(e) = write(&self.base, "selection.json", &self.disabled) {
                self.disabled = old;
                self.message = e.to_string()
            }
        }
    }
}
