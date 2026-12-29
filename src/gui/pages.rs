use super::*;
pub(super) fn metric(ui: &mut Ui, title: &str, value: String) {
    card(ui, |ui| {
        ui.label(RichText::new(title).size(13.));
        ui.label(RichText::new(value).size(22.).strong());
    })
}
pub(super) fn short(n: u64) -> String {
    size(n).split(" (").next().unwrap().into()
}
impl App {
    pub(super) fn dashboard(&mut self, ui: &mut Ui) {
        let accent = ui.visuals().selection.bg_fill;
        ui.columns(2,|c|{
card(&mut c[0],|ui|{
ui.horizontal_wrapped(|ui|{
ui.strong("Armazenamento");
for (i,(name,_,_)) in self.drives.iter().enumerate(){if ui.selectable_value(&mut self.settings.drive,i,name).changed(){if let Err(e)=write(&self.base,"settings.json",&self.settings){self.message=e.to_string()}}}
});
if let Some((_,cap,free))=self.drives.get(self.settings.drive).or(self.drives.first()){
let used=cap.saturating_sub(*free);
let fraction=used as f32/ *cap as f32;
let(rect,_)=ui.allocate_exact_size(vec2(ui.available_width(),160.),Sense::hover());
let center=rect.center();
let painter=ui.painter();
painter.circle_stroke(center,63.,Stroke::new(13_f32,ui.visuals().window_stroke.color));
let points=(0..=120).map(|i|center+Vec2::angled(std::f32::consts::TAU*(fraction*i as f32/120.-0.25))*63.).collect();
painter.add(Shape::line(points,Stroke::new(13_f32,accent)));
painter.text(center,Align2::CENTER_CENTER,format!("{:.1}%",100.*fraction),FontId::proportional(26.),ui.visuals().text_color());
ui.label(format!("{} usados de {} • {} livres",short(used),short(*cap),short(*free)));
}else{ui.label("Nenhuma unidade local disponível.");}
});
card(&mut c[1],|ui|{
ui.set_min_height(228.);ui.strong("Potencial recuperável");ui.add_space(16.);
let last=self.records.iter().find(|r|r.status.to_lowercase().starts_with("simula"));
if let Some(r)=last{
ui.label(RichText::new(short(r.bytes)).size(33.).strong().color(accent));
ui.label(format!("{} arquivos • {}",r.found,r.id));ui.label(&r.mode);
}else{logo(ui,52.);ui.heading("Pronto para analisar");}
ui.label("A simulação analisa os destinos ativos em todas as unidades e preserva seus arquivos.");
ui.add_enabled_ui(!self.blocked,|ui|{if primary(ui,"Iniciar análise"){self.start(ui.ctx(),Mode{advanced:self.settings.advanced,clean:false})}});
});
});
        ui.columns(3, |c| {
            metric(&mut c[0], "Liberado estimado", short(total(&self.records)));
            metric(
                &mut c[1],
                "Operações registradas",
                self.records.len().to_string(),
            );
            metric(
                &mut c[2],
                "Última limpeza",
                self.records
                    .iter()
                    .find(|r| r.status.starts_with("Limpeza"))
                    .map_or("—".into(), |r| r.id.chars().take(10).collect()),
            );
        });
        card(ui, |ui| {
            ui.strong("Espaço liberado estimado • últimas limpezas");
            let data: Vec<_> = self
                .records
                .iter()
                .filter(|r| r.deleted > 0 && r.status != "Incompleta")
                .take(30)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            if data.is_empty() {
                ui.weak("Sem exclusões registradas.");
            } else {
                let max = data.iter().map(|r| r.freed).max().unwrap().max(1);
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 96.), Sense::hover());
                let step = rect.width() / data.len() as f32;
                for (i, r) in data.iter().enumerate() {
                    let x = rect.left() + step * (i as f32 + 0.5);
                    let bar = Rect::from_min_max(
                        pos2(
                            x - (step * 0.36).min(22.),
                            rect.bottom() - 90. * r.freed as f32 / max as f32,
                        ),
                        pos2(x + (step * 0.36).min(22.), rect.bottom()),
                    );
                    ui.painter().rect_filled(bar, 4., accent);
                    ui.interact(bar, ui.id().with(i), Sense::hover())
                        .on_hover_text(format!("{} • {}", r.id, size(r.freed)));
                }
                ui.label(format!(
                    "{}   →   {}     •     Pico {}",
                    data[0].id,
                    data.last().unwrap().id,
                    short(max)
                ));
            }
        });
        ui.horizontal(|ui| {
            ui.strong("Operações recentes");
            ui.weak("Totais dos registros disponíveis");
        });
        if self.records.is_empty() {
            card(ui, |ui| {
                ui.label("Seu histórico aparecerá aqui após a primeira operação.");
            });
        }
        for r in self.records.iter().take(4) {
            ui.label(format!(
                "{}    {}    {}    {}",
                r.id,
                r.mode,
                r.status,
                short(r.freed)
            ));
        }
    }
}
