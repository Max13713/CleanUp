use super::*;
use semver::Version;
#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
}
fn latest(json: &str, beta: bool) -> serde_json::Result<String> {
    let all: Vec<Release> = serde_json::from_str(json)?;
    let newest = all
        .into_iter()
        .filter_map(|r| {
            let v = Version::parse(r.tag_name.trim_start_matches('v')).ok()?;
            if r.draft || (!beta && (r.prerelease || !v.pre.is_empty())) {
                return None;
            }
            Some((v, r.body.unwrap_or_default()))
        })
        .max_by(|a, b| a.0.cmp_precedence(&b.0));
    let current = Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
    Ok(match newest {
        Some((v, body)) if v.cmp_precedence(&current).is_gt() => format!(
            "Versão disponível • {v}\n\n{}",
            body.chars().take(4000).collect::<String>()
        ),
        Some((v, _)) => format!("Sem versão mais recente neste canal. Última publicação • {v}"),
        None => "Nenhuma publicação compatível encontrada.".into(),
    })
}
fn query(beta: bool) -> std::result::Result<String, Box<dyn std::error::Error>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .max_redirects(0)
        .build()
        .into();
    let json = agent
        .get("https://api.github.com/repos/Max13713/CleanUp/releases?per_page=100")
        .header("User-Agent", "CleanUp")
        .call()?
        .body_mut()
        .with_config()
        .limit(2_000_000)
        .read_to_string()?;
    Ok(latest(&json, beta)?)
}
#[derive(Default)]
pub(super) struct Check {
    started: bool,
    pending: Option<mpsc::Receiver<String>>,
    status: String,
}
impl Check {
    fn start(&mut self, ctx: &Context, beta: bool) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.status = "Consultando o GitHub…".into();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(query(beta).unwrap_or_else(|e| format!("Consulta indisponível • {e}")));
            ctx.request_repaint();
        });
    }
    pub(super) fn tick(&mut self, ctx: &Context, s: &Settings) {
        if !self.started {
            self.started = true;
            if s.automatic {
                self.start(ctx, s.beta)
            }
        }
        if let Some(rx) = &self.pending {
            self.status = match rx.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => "Consulta interrompida".into(),
            };
            self.pending = None;
        }
    }
    pub(super) fn page(&mut self, ui: &mut Ui, s: &mut Settings) {
        ui.label("CleanUp 3.3.0   •   A consulta acessa a API pública do GitHub. Nenhuma instalação automática.");
        settings::toggle(
            ui,
            "Verificar ao abrir",
            "Uma consulta por inicialização.",
            &mut s.automatic,
        );
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            let old = s.beta;
            settings::toggle(
                ui,
                "Incluir pré-lançamentos",
                "Inclui versões beta além das estáveis.",
                &mut s.beta,
            );
            if old != s.beta {
                self.status.clear()
            }
            if primary(ui, "Verificar agora") {
                self.start(ui.ctx(), s.beta)
            }
        });
        if !self.status.is_empty() {
            card(ui, |ui| {
                ui.label(&self.status);
            });
        }
    }
}
#[test]
fn release_channels() {
    let json = r#"[{"tag_name":"v3.3.1","draft":false,"prerelease":false,"body":"Notas"},{"tag_name":"3.4.0-beta.1","draft":false,"prerelease":true},{"tag_name":"9.0.0","draft":true,"prerelease":false}]"#;
    assert!(latest(json, false).unwrap().contains("Notas"));
    assert!(latest(json, true).unwrap().contains("beta"));
    assert!(latest("invalid", true).is_err());
}
