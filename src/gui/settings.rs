use super::*;
use eframe::egui::containers::Modal;
const CATEGORIES: [(&str, &str); 9] = [
    (
        "Geral",
        "iniciar windows bandeja janela instância minimizado",
    ),
    (
        "Aparência",
        "tema fundo vidro desfoque animações escala cor",
    ),
    ("Limpeza", "simulação análise arquivos ocultos tamanho"),
    ("Notificações", "avisos conclusão falhas"),
    ("Histórico", "logs calendário retenção exportar"),
    ("Segurança", "proteção destinos processos validar"),
    ("Gerenciar caminhos", "destinos pastas lixeira processos"),
    ("Sobre", "licença versão"),
    ("Atualizações", "github versões canal beta"),
];
pub(super) fn switch(ui: &mut Ui, b: &mut bool, label: &str) {
    let r = ui.add(Button::new("").frame(false).min_size(vec2(44., 24.)));
    if r.clicked() {
        *b = !*b
    }
    r.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *b, label));
    let t = ui.ctx().animate_bool(r.id, *b);
    let rect = r.rect;
    let fill = Color32::from(lerp(
        Rgba::from(Color32::from_gray(115))..=Rgba::from(ui.visuals().selection.bg_fill),
        t,
    ));
    ui.painter().rect_filled(rect, theme::pill(rect), fill);
    ui.painter().circle_filled(
        pos2(
            rect.left() + 12. + (rect.width() - 24.) * t,
            rect.center().y,
        ),
        9.,
        Color32::WHITE,
    );
    if r.has_focus() || r.hovered() {
        ui.painter().rect_stroke(
            rect.expand(2.),
            theme::pill(rect.expand(2.)),
            Stroke::new(1_f32, ui.visuals().text_color()),
            StrokeKind::Outside,
        );
    }
}
pub(super) fn row(ui: &mut Ui, title: &str, desc: &str, control: impl FnOnce(&mut Ui)) -> Response {
    let response = Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .inner_margin(14)
        .corner_radius(theme::PANEL)
        .stroke(ui.visuals().window_stroke)
        .show(ui, |ui| {
            let width = ui.available_width();
            ui.set_min_width(width);
            let text = |ui: &mut Ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                ui.strong(title);
                if !desc.is_empty() {
                    ui.label(RichText::new(desc).size(13.).color(Color32::from_gray(
                        if ui.visuals().dark_mode { 180 } else { 103 },
                    )));
                }
            };
            if width < 440. {
                ui.vertical(text);
                control(ui)
            } else {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(width - 195., 34.),
                        Layout::top_down(Align::Min),
                        text,
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), control);
                });
            }
        })
        .response;
    if response.contains_pointer() && ui.is_enabled() {
        ui.painter().rect_stroke(
            response.rect,
            theme::PANEL,
            Stroke::new(1_f32, ui.visuals().selection.bg_fill),
            StrokeKind::Inside,
        );
    }
    response
}
pub(super) fn choice(ui: &mut Ui, title: &str, desc: &str, val: &mut usize, labels: &[&str]) {
    *val = (*val).min(labels.len() - 1);
    row(ui, title, desc, |ui| {
        if title == "Escala" {
            scale_list(ui, val, labels);
            return;
        }
        ComboBox::from_id_salt(title)
            .selected_text(labels[*val])
            .width(165.)
            .show_ui(ui, |ui| {
                for (i, label) in labels.iter().enumerate() {
                    ui.selectable_value(val, i, *label);
                }
            });
    });
}
pub(super) fn toggle(ui: &mut Ui, title: &str, desc: &str, b: &mut bool) {
    let was = *b;
    let response = row(ui, title, desc, |ui| {
        switch(ui, b, title);
        ui.small(if *b { "Ativado" } else { "Desativado" });
    });
    if *b == was
        && response.contains_pointer()
        && ui.is_enabled()
        && ui.input(|i| i.pointer.primary_clicked())
    {
        *b = !*b;
    }
}
impl App {
    pub(super) fn preferences(&mut self, ui: &mut Ui) {
        let old = serde_json::to_vec(&self.settings).ok();
        let query = self.query.to_lowercase();
        let menu = |ui: &mut Ui, this: &mut Self| {
            ui.add(
                TextEdit::singleline(&mut this.query)
                    .hint_text("Pesquisar configurações")
                    .desired_width(185.),
            );
            for (i, (label, words)) in CATEGORIES.iter().enumerate() {
                if !format!("{label} {words}").to_lowercase().contains(&query) {
                    continue;
                }
                if ui
                    .add_sized(
                        [194., 38.],
                        Button::new(if this.category == i {
                            RichText::new(*label).color(theme::ink(ui.visuals().selection.bg_fill))
                        } else {
                            RichText::new(*label)
                        })
                        .selected(this.category == i)
                        .frame(this.category == i)
                        .corner_radius(theme::PANEL),
                    )
                    .clicked()
                {
                    if this.editor.is_some() {
                        return;
                    }
                    this.search.clear();
                    this.category = i;
                    this.detail = None;
                }
            }
        };
        if ui.available_width() < 700. {
            ui.horizontal_wrapped(|ui| menu(ui, self));
            self.category_body(ui)
        } else {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(vec2(200., 320.), Layout::top_down(Align::Min), |ui| {
                    menu(ui, self)
                });
                ui.add_space(14.);
                ui.vertical(|ui| self.category_body(ui));
            });
        }
        if self.restore {
            Modal::new(Id::new("restore")).show(ui.ctx(), |ui| {
                ui.heading("Restaurar aparência padrão?");
                ui.label("As escolhas de cores, fundo, escala e animações serão substituídas.");
                if ui.button("Cancelar").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    self.restore = false
                }
                if ui.button("Restaurar").clicked() {
                    let d = Settings::default();
                    let s = &mut self.settings;
                    s.theme = d.theme;
                    s.accent = d.accent;
                    s.animate = d.animate;
                    s.scale = d.scale;
                    s.opacity = d.opacity;
                    s.glass = d.glass;
                    self.restore = false
                }
            });
        }
        if old != serde_json::to_vec(&self.settings).ok() {
            self.persist()
        }
    }
    fn category_body(&mut self, ui: &mut Ui) {
        ui.set_min_width(ui.available_width());
        let current = ui.id().with("settings-tab");
        let changed = ui.data_mut(|d| {
            let before = d.get_temp::<usize>(current);
            d.insert_temp(current, self.category);
            before != Some(self.category)
        });
        if changed {
            ui.ctx().animate_bool_with_time(current, false, 0.);
        }
        let t = ui.ctx().animate_bool(current, true);
        ui.set_opacity(t);
        ui.heading(CATEGORIES[self.category].0);
        ui.add_space(5.);
        let s = &mut self.settings;
        match self.category {
            0 => {
                #[cfg(windows)]
                {
                    let mut enabled = self.desktop.startup;
                    toggle(
                        ui,
                        "Iniciar com o Windows",
                        "Abre apenas o aplicativo na sua sessão.",
                        &mut enabled,
                    );
                    if enabled != self.desktop.startup {
                        match desktop::set_start(enabled) {
                            Ok(()) => self.desktop.startup = enabled,
                            Err(e) => self.message = e.to_string(),
                        }
                    }
                    toggle(
                        ui,
                        "Iniciar minimizado",
                        "Mantém o aplicativo acessível pela barra de tarefas.",
                        &mut s.minimized,
                    );
                    toggle(
                        ui,
                        "Ao fechar, enviar à bandeja",
                        "Use o menu da bandeja para encerrar por completo.",
                        &mut s.tray,
                    );
                    toggle(
                        ui,
                        "Lembrar janela",
                        "Restaura tamanho e posição ao iniciar.",
                        &mut s.remember,
                    );
                    toggle(
                        ui,
                        "Apenas uma instância",
                        "Aplica-se na próxima inicialização.",
                        &mut s.single,
                    );
                }
                ui.label("A limpeza é sempre manual. Os controles de sessão exigem Windows.");
            }
            1 => {
                choice(
                    ui,
                    "Tema",
                    "Use as cores do Windows ou escolha um tema.",
                    &mut s.theme,
                    &["Automático", "Escuro", "Claro"],
                );
                row(
                    ui,
                    "Cor de destaque",
                    "Seleção, progresso e ações principais.",
                    |ui| {
                        ui.color_edit_button_srgb(&mut s.accent);
                    },
                );
                choice(
                    ui,
                    "Material do fundo",
                    "Vidro usa a composição do Windows 11. O sistema define o desfoque.",
                    &mut s.glass,
                    &["Sólido", "Vidro"],
                );
                if s.glass != 0 && !self.glass_ok {
                    ui.label("Vidro indisponível. Fundo sólido ativo.");
                }
                toggle(
                    ui,
                    "Animações",
                    "Transições suaves nos controles.",
                    &mut s.animate,
                );
                let mut index = theme::preset(s.scale);
                choice(
                    ui,
                    "Escala",
                    "Tamanho de textos e controles.",
                    &mut index,
                    &["Pequeno (85%)", "Médio (100%)", "Grande (125%)"],
                );
                s.scale = theme::SCALES[index];
                if ui.button("Restaurar aparência").clicked() {
                    self.restore = true
                }
            }
            2 => {
                toggle(
                    ui,
                    "Listar arquivos ocultos",
                    "Inclui os nomes no log detalhado sem mudar os destinos.",
                    &mut s.hidden,
                );
                toggle(
                    ui,
                    "Análise avançada por padrão",
                    "Inclui CrashDumps na simulação iniciada pela Visão geral.",
                    &mut s.advanced,
                );
                choice(
                    ui,
                    "Unidade de tamanho",
                    "Tamanhos exibidos na tabela de limpeza.",
                    &mut s.unit,
                    &["Automática", "B", "KiB", "MiB", "GiB"],
                );
            }
            3 => {
                for (flag, label) in s.notifications.iter_mut().zip([
                    "Simulação concluída",
                    "Limpeza concluída",
                    "Falhas comuns",
                ]) {
                    toggle(
                        ui,
                        label,
                        "Marcar como nova na central de notificações.",
                        flag,
                    );
                }
                ui.label("Erros críticos continuam visíveis nos resultados.");
            }
            4 => self.history_page(ui),
            5 => {
                card(ui, |ui| {
                    ui.label("Proteções permanentes • raízes de disco, pastas do sistema, documentos, downloads e perfis. Links físicos, junctions e redirecionamentos são bloqueados.");
                    ui.label("Antes de excluir, o motor confere a identidade do arquivo e verifica os programas associados.");
                });
                if ui.button("Validar configuração").clicked() {
                    self.message = match read_targets(&self.base) {
                        Ok(_) => "Configuração válida".into(),
                        Err(e) => e.to_string(),
                    }
                }
                for t in &self.targets {
                    ui.label(format!(
                        "{}   •   {}",
                        t.name,
                        if t.processes.is_empty() {
                            "Sem processo associado".into()
                        } else {
                            t.processes.join(", ")
                        }
                    ));
                }
            }
            6 => self.paths(ui),
            7 => self.about(ui),
            _ => {
                self.updates.page(ui, s);
            }
        }
    }
}

fn scale_list(ui: &mut Ui, index: &mut usize, labels: &[&str]) {
    let id = ui.make_persistent_id("scale-menu");
    let mut open = ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false));
    let button = ui.add_sized([169., 34.], Button::new(labels[*index]));
    if button.clicked() {
        open = !open
    }
    let t = ui.ctx().animate_bool(id, open);
    let center = button.rect.right_center() - vec2(15., 0.);
    let rotation = emath::Rot2::from_angle(t * std::f32::consts::PI);
    ui.painter().add(Shape::line(
        [vec2(-5., -2.), vec2(0., 3.), vec2(5., -2.)]
            .map(|p| center + rotation * p)
            .to_vec(),
        Stroke::new(1.5_f32, ui.visuals().text_color()),
    ));
    if t > 0. {
        let above = button.rect.bottom() + 142. > ui.ctx().screen_rect().bottom();
        let pos = if above {
            button.rect.left_top() - vec2(0., 138.)
        } else {
            button.rect.left_bottom() + vec2(0., 5.)
        };
        let menu = Area::new(id.with("list"))
            .order(Order::Foreground)
            .fixed_pos(pos - vec2(0., 7. * (1. - t)))
            .fade_in(false)
            .show(ui.ctx(), |ui| {
                ui.set_opacity(t);
                Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(158.);
                    for (i, label) in labels.iter().enumerate() {
                        let option =
                            ui.add_sized([158., 31.], Button::new(*label).selected(*index == i));
                        if option.clicked() {
                            *index = i;
                            open = false;
                            button.request_focus()
                        }
                    }
                });
            });
        if !button.clicked()
            && (menu.response.clicked_elsewhere() || ui.input(|i| i.key_pressed(Key::Escape)))
        {
            open = false
        }
    }
    ui.data_mut(|d| d.insert_temp(id, open));
}
