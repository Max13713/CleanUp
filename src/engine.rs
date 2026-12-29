use crate::{Result, config::*, invalid, inventory::*, logger::*};
use std::{
    collections::BTreeSet,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
#[derive(Clone, Copy, Default)]
pub struct Mode {
    pub advanced: bool,
    pub clean: bool,
}
impl Mode {
    pub fn label(self) -> &'static str {
        match (self.clean, self.advanced) {
            (false, false) => "Simulação normal",
            (false, true) => "Simulação avançada",
            (true, false) => "Limpeza normal",
            (true, true) => "Limpeza avançada",
        }
    }
}
#[derive(Clone, Default)]
pub struct Row {
    pub name: String,
    pub path: String,
    pub category: String,
    pub files: usize,
    pub bytes: u64,
    pub errors: usize,
    pub status: String,
}
pub enum Event {
    Progress(String, usize, usize, usize, usize),
    Row(Row),
    Review(String, Vec<String>, std::sync::mpsc::Sender<Vec<String>>),
    Counters(usize, u64),
    Done(Result<Outcome>),
}
#[derive(Default)]
pub struct Stats {
    pub bin: String,
    pub found: usize,
    pub bytes: u64,
    pub deleted: usize,
    pub freed: u64,
    pub ignored: usize,
    pub missing: usize,
    pub links: usize,
    pub errors: usize,
}
pub struct Outcome {
    pub status: String,
    pub stats: Stats,
    pub id: String,
    pub mode: Mode,
}
impl Stats {
    fn summary(&self) -> String {
        format!(
            "============= RESUMO =============
Arquivos encontrados: {}
Espaço analisado: {}
Arquivos excluídos: {}
Espaço liberado estimado: {}
Pastas ignoradas: {} | Ausentes: {}
Links ignorados: {} | Falhas: {}",
            self.found,
            size(self.bytes),
            self.deleted,
            size(self.freed),
            self.ignored,
            self.missing,
            self.links,
            self.errors
        )
    }
}
pub fn read_targets(base: &Path) -> Result<Vec<Target>> {
    #[cfg(windows)]
    let _lock = crate::windows::guard(&base.join("config"))?;
    let all = load(base)?;
    #[cfg(windows)]
    {
        let mut resolved = all;
        crate::windows::resolve(&mut resolved, base)?;
        Ok(resolved)
    }
    #[cfg(not(windows))]
    Ok(all)
}
pub fn busy(names: &[String]) -> Result<bool> {
    #[cfg(windows)]
    {
        crate::windows::running(names)
    }
    #[cfg(not(windows))]
    {
        let _ = names;
        Err(invalid("Requer Windows x64"))
    }
}
pub struct Job {
    pub mode: Mode,
    pub disabled: BTreeSet<String>,
    pub recycle: bool,
    pub hidden: bool,
    pub stop: AtomicBool,
}
use crate::bin_scope::Snapshot;
struct Checks {
    running: fn(&[String]) -> Result<bool>,
    query: fn() -> Result<Snapshot>,
    apply: fn(Snapshot, &Job) -> Result<()>,
}
#[cfg(test)]
fn isolated(query: fn() -> Result<Snapshot>) -> Checks {
    Checks {
        running: |_| Ok(false),
        query,
        apply: |_, _| panic!("Shell destrutivo proibido nos testes"),
    }
}
impl Job {
    fn validate_inputs(
        &self,
        base: &Path,
        expected: &[Target],
        stage: &str,
    ) -> Result<Vec<Target>> {
        let config = base.join("config");
        let all = read_targets(base).map_err(|e| diagnostic(stage, "Configuração", &config, e))?;
        if all != expected {
            return Err(diagnostic(
                stage,
                "Configuração",
                &config,
                invalid("Destinos alterados. Valide os caminhos novamente."),
            ));
        }
        let context = |e| {
            diagnostic(
                stage,
                "Seleção de destinos",
                &config.join("selection.json"),
                e,
            )
        };
        if !self.selection_unchanged(base).map_err(context)? {
            return Err(context(invalid("Seleção alterada. Valide novamente.")));
        }
        Ok(all)
    }

    fn selection_unchanged(&self, base: &Path) -> Result<bool> {
        let file = base.join("config").join("selection.json");
        let stored: BTreeSet<String> = if file.try_exists()? {
            #[cfg(windows)]
            let _guard = crate::windows::guard(&base.join("config"))?;
            #[cfg(windows)]
            crate::windows::stamp(&file)?;
            serde_json::from_slice(&std::fs::read(file)?)?
        } else {
            BTreeSet::new()
        };
        Ok(stored == self.disabled)
    }

    fn cancelled(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    pub fn run(&self, base: &Path, expected: &[Target], send: impl Fn(Event)) -> Result<Outcome> {
        self.run_checked(
            base,
            expected,
            send,
            Checks {
                running: busy,
                query: crate::bin_scope::query,
                apply: |snapshot, job| crate::bin_scope::apply(snapshot, || job.cancelled()),
            },
        )
    }
    fn run_checked(
        &self,
        base: &Path,
        expected: &[Target],
        send: impl Fn(Event),
        checks: Checks,
    ) -> Result<Outcome> {
        let mut logs = Logs::new(&base.join("logs"), self.mode.label())?;
        let mut stats = Stats::default();
        let result = self
            .validate_inputs(base, expected, "Validação inicial")
            .and_then(|all| {
                self.execute(&all, &mut logs, &mut stats, send, checks, || {
                    self.validate_inputs(base, &all, "Revalidação após confirmação")
                        .map(|_| ())
                })
            });
        let status = match result {
            Ok(s) => s.to_owned(),
            Err(e) => {
                stats.errors += 1;
                logs.event(&format!("[ERROR] {e}"))?;
                format!("Interrompida: {e}")
            }
        };
        let status = if stats.errors > 0 && status == "Nenhum arquivo disponível" {
            "Análise com falhas • nenhum arquivo disponível".into()
        } else if stats.errors > 0 && status.ends_with("concluída") {
            format!("{status} com falhas")
        } else {
            status
        };
        let summary = format!("{status}\n{}\n{}", stats.summary(), stats.bin);
        logs.finish(&summary)?;
        Ok(Outcome {
            status,
            stats,
            id: logs.id,
            mode: self.mode,
        })
    }
    fn execute(
        &self,
        all: &[Target],
        logs: &mut Logs,
        s: &mut Stats,
        send: impl Fn(Event),
        checks: Checks,
        validate: impl FnOnce() -> Result<()>,
    ) -> Result<&'static str> {
        let selected: Vec<_> = all
            .iter()
            .enumerate()
            .filter(|(_, t)| !self.disabled.contains(&t.raw) && (!t.advanced || self.mode.advanced))
            .collect();
        let recycle = self.recycle && self.mode.advanced;
        if selected.is_empty() && !recycle {
            return Err(invalid("Nenhum destino ativo neste modo"));
        }
        let mut plans = vec![];
        let mut custom = vec![];
        for (i, &(index, t)) in selected.iter().enumerate() {
            if self.cancelled() {
                return Ok("Cancelada");
            }
            let mut row = Row {
                name: t.name.clone(),
                path: t.path.display().to_string(),
                category: if t.advanced { "Avançado" } else { "Normal" }.into(),
                ..Default::default()
            };
            let progress = |n| send(Event::Progress(row.path.clone(), i, selected.len(), n, 0));
            progress(0);
            if (checks.running)(&t.processes)
                .map_err(|e| diagnostic("Verificação de processos", &t.name, &t.path, e))?
            {
                s.ignored += 1;
                row.status = "Programa aberto".into();
            } else {
                match scan_until(
                    &t.path,
                    |n| {
                        if n == 1 || n % 100 == 0 {
                            progress(n)
                        }
                    },
                    || self.cancelled(),
                ) {
                    Err(e) => {
                        if e.kind() == std::io::ErrorKind::NotFound {
                            s.missing += 1;
                            row.status = "Ausente".into()
                        } else {
                            s.ignored += 1;
                            s.errors += 1;
                            row.errors = 1;
                            row.status = format!(
                                "Ignorado: {}",
                                diagnostic("Inventário", &t.name, &t.path, e)
                            )
                        }
                    }
                    Ok(inv) => {
                        if self.hidden {
                            for (p, _) in &inv.files {
                                if self.cancelled() {
                                    break;
                                }
                                #[cfg(windows)]
                                let hidden = {
                                    use std::os::windows::fs::MetadataExt;
                                    std::fs::symlink_metadata(p)
                                        .is_ok_and(|m| m.file_attributes() & 2 != 0)
                                };
                                #[cfg(not(windows))]
                                let hidden = p
                                    .file_name()
                                    .is_some_and(|n| n.to_string_lossy().starts_with('.'));
                                if hidden {
                                    logs.event(&format!("[INFO] Oculto | {}", p.display()))?
                                }
                            }
                        }
                        row.files = inv.files.len();
                        row.bytes = inv.bytes;
                        row.errors = inv.errors.len();
                        s.found += row.files;
                        s.bytes += row.bytes;
                        s.links += inv.links;
                        s.errors += row.errors;
                        for err in &inv.errors {
                            logs.event(&format!(
                                "[ERROR] Etapa: Inventário | Destino: {} | {err}",
                                t.name
                            ))?
                        }
                        row.status = if self.cancelled() {
                            "Parcial"
                        } else if row.errors > 0 {
                            "Inventário com falhas"
                        } else if row.files == 0 && inv.links == 0 {
                            "Pasta sem arquivos analisáveis"
                        } else if self.mode.clean {
                            "Revisar"
                        } else {
                            "Analisado"
                        }
                        .into();
                        if self.mode.clean && !inv.files.is_empty() {
                            if index >= 16 {
                                custom.push(row.path.clone())
                            }
                            plans.push((t, inv, row.clone()));
                        }
                    }
                }
            }
            logs.event(&format!(
                "{} | {} | {} | {} arquivos | {} | {} falhas",
                row.name,
                row.path,
                row.status,
                row.files,
                size(row.bytes),
                row.errors
            ))?;
            send(Event::Row(row));
        }
        if self.cancelled() {
            return Ok("Cancelada");
        }
        use crate::bin_scope;
        let mut bin = None;
        if recycle {
            match (checks.query)() {
                Ok(snapshot) => {
                    s.bin = format!(
                        "{} • {} itens • {}",
                        bin_scope::LABEL,
                        snapshot.items,
                        size(snapshot.bytes)
                    );
                    if snapshot.items > 0 && self.mode.clean {
                        bin = Some(snapshot);
                        custom.push(bin_scope::LABEL.into());
                    }
                }
                Err(e) => {
                    s.errors += 1;
                    s.bin = format!(
                        "Lixeira indisponível • {}",
                        diagnostic("Consulta ao Shell", "Lixeira", Path::new(r"C:\"), e)
                    );
                }
            }
            logs.event(&s.bin)?;
        }
        if self.cancelled() {
            return Ok("Cancelada");
        }
        if !self.mode.clean {
            return Ok("Simulação concluída");
        }
        if plans.is_empty() && bin.is_none() {
            return Ok("Nenhum arquivo disponível");
        }
        let (tx, rx) = std::sync::mpsc::channel();
        send(Event::Review(s.bin.clone(), custom.clone(), tx));
        loop {
            if self.cancelled() {
                return Ok("Cancelada");
            }
            match rx.recv_timeout(std::time::Duration::from_millis(100)) {
                Ok(paths) if paths == custom => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                _ => return Ok("Cancelada"),
            }
        }
        validate()?;
        let total = plans.len();
        for (i, (t, inv, mut row)) in plans.into_iter().enumerate() {
            let before = s.deleted;
            for (j, (p, id)) in inv.files.into_iter().enumerate() {
                if self.cancelled() {
                    return Ok("Cancelada");
                }
                if (checks.running)(&t.processes)
                    .map_err(|e| diagnostic("Verificação de processos", &t.name, &t.path, e))?
                {
                    s.ignored += 1;
                    row.status = "Programa aberto".into();
                    break;
                }
                if row.files <= 100 || j % 25 == 0 || j + 1 == row.files {
                    send(Event::Counters(s.deleted, s.freed));
                    send(Event::Progress(
                        row.path.clone(),
                        i,
                        total,
                        j + 1,
                        row.files,
                    ))
                }
                if self.cancelled() {
                    return Ok("Cancelada");
                }
                match delete(&t.path, &p, id) {
                    Ok(()) => {
                        s.deleted += 1;
                        s.freed += id[0];
                        logs.event(&format!(
                            "[INFO] Excluído {} | {}",
                            p.display(),
                            size(id[0])
                        ))?
                    }
                    Err(e) => {
                        row.errors += 1;
                        s.errors += 1;
                        logs.event(&format!(
                            "[ERROR] {}",
                            diagnostic("Exclusão", &t.name, &p, e)
                        ))?
                    }
                }
            }
            if row.status == "Revisar" {
                row.status = format!("{} excluídos", s.deleted - before)
            }
            logs.event(&format!(
                "{} | {} | {} falhas",
                row.name, row.status, row.errors
            ))?;
            send(Event::Row(row))
        }
        if let Some(snapshot) = bin {
            if self.cancelled() {
                return Ok("Cancelada");
            }
            match (checks.apply)(snapshot, self) {
                Ok(()) => s.bin.push_str(" • esvaziada, espaço liberado não medido"),
                Err(e) => {
                    s.errors += 1;
                    s.bin.push_str(&format!(
                        " • {}",
                        diagnostic("Esvaziamento pelo Shell", "Lixeira", Path::new(r"C:\"), e)
                    ))
                }
            }
            logs.event(&s.bin)?;
        }
        Ok("Limpeza concluída")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn modes_selection_and_cancellation() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut all = official(ORIGINAL)?;
        for (i, t) in all.iter_mut().enumerate() {
            t.path = dir.path().join(i.to_string());
            fs::create_dir(&t.path)?;
            fs::write(t.path.join("sample"), "abc")?;
        }
        let mut logs = Logs::new(&dir.path().join("logs"), "test")?;
        let mut job = Job {
            mode: Mode::default(),
            disabled: BTreeSet::new(),
            recycle: false,
            hidden: false,
            stop: false.into(),
        };
        for (advanced, expected) in [(false, 12), (true, 13)] {
            job.mode.advanced = advanced;
            let mut s = Stats::default();
            job.execute(
                &all,
                &mut logs,
                &mut s,
                |ev| assert!(!matches!(ev, Event::Review(..))),
                Checks {
                    running: |p| Ok(p.iter().any(|x| x == "Discord")),
                    ..isolated(|| panic!())
                },
                || Ok(()),
            )?;
            assert_eq!((s.found, s.ignored, s.deleted), (expected, 3, 0));
        }
        job.disabled.insert(all[0].raw.clone());
        job.mode.clean = true;
        let mut stats = Stats::default();
        job.execute(
            &all,
            &mut logs,
            &mut stats,
            |ev| match ev {
                Event::Review(_, _, tx) => tx.send(vec![]).unwrap(),
                Event::Progress(_, _, _, _, 1) => job.stop.store(true, Ordering::Release),
                _ => (),
            },
            isolated(|| panic!()),
            || Ok(()),
        )?;
        assert_eq!((stats.found, stats.deleted), (15, 0));
        assert!(all.iter().all(|t| t.path.join("sample").exists()));
        Ok(())
    }

    #[test]
    fn custom_confirmation_and_partial_stop() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let mut all = official(ORIGINAL)?;
        let mut t = parse("Fictício|sample||true")?;
        t.path = temp.path().join("sample");
        std::fs::create_dir(&t.path)?;
        for name in ["a", "b", "c"] {
            std::fs::write(t.path.join(name), "abc")?
        }
        let job = Job {
            mode: Mode {
                advanced: true,
                clean: true,
            },
            disabled: all.iter().map(|t| t.raw.clone()).collect(),
            recycle: false,
            hidden: false,
            stop: false.into(),
        };
        all.push(t);
        let mut logs = Logs::new(&temp.path().join("logs"), "test")?;
        for (valid, expected) in [(false, 0), (true, 1)] {
            let mut s = Stats::default();
            let status = job.execute(
                &all,
                &mut logs,
                &mut s,
                |ev| match ev {
                    Event::Review(_, paths, tx) => {
                        tx.send(if valid { paths } else { vec![] }).unwrap()
                    }
                    Event::Progress(_, _, _, 2, 3) => job.stop.store(true, Ordering::Release),
                    _ => (),
                },
                isolated(|| panic!()),
                || Ok(()),
            )?;
            assert_eq!(status, "Cancelada");
            assert_eq!(s.deleted, expected);
            assert_eq!(all[16].path.read_dir()?.count(), 3 - expected);
        }
        Ok(())
    }
}
#[test]
fn changed_selection_denies_old_plan() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let job = Job {
        mode: Mode::default(),
        disabled: BTreeSet::new(),
        recycle: false,
        hidden: false,
        stop: false.into(),
    };
    assert!(job.selection_unchanged(temp.path())?);
    std::fs::create_dir(temp.path().join("config"))?;
    std::fs::write(
        temp.path().join("config").join("selection.json"),
        r#"["destino"]"#,
    )?;
    assert!(!job.selection_unchanged(temp.path())?);
    Ok(())
}

#[test]
fn persisted_selection_with_all_folders_off() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("config");
    std::fs::create_dir(&dir)?;
    let disabled: BTreeSet<_> = official(ORIGINAL)?.into_iter().map(|t| t.raw).collect();
    let file = dir.join("selection.json");
    std::fs::write(&file, serde_json::to_vec(&disabled)?)?;
    let job = Job {
        mode: Mode {
            advanced: true,
            clean: false,
        },
        disabled,
        recycle: true,
        hidden: false,
        stop: false.into(),
    };
    assert!(job.selection_unchanged(tmp.path())?);
    #[cfg(windows)]
    {
        // Reproduce 3.3.0's mixed separator spelling against the same file handle.
        assert!(crate::windows::stamp(&tmp.path().join("config/selection.json")).is_err());
        assert!(crate::windows::stamp(&file).is_ok());
    }
    Ok(())
}

#[test]
fn malformed_selection_fails_before_inventory_and_logs_context() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let base = temp.path();
    let dir = base.join("config");
    std::fs::create_dir(&dir)?;
    std::fs::write(dir.join("folders.txt"), ORIGINAL)?;
    std::fs::write(dir.join("selection.json"), "invalid")?;
    let job = Job {
        mode: Mode {
            advanced: true,
            clean: false,
        },
        disabled: BTreeSet::new(),
        recycle: true,
        hidden: false,
        stop: false.into(),
    };
    let outcome = job.run(base, &read_targets(base)?, |_| {
        panic!("Inventário indevido")
    })?;
    assert!(outcome.status.starts_with("Interrompida"));
    assert_eq!(
        (
            outcome.stats.found,
            outcome.stats.deleted,
            outcome.stats.errors
        ),
        (0, 0, 1)
    );
    for kind in ["cleanup", "history"] {
        let log =
            std::fs::read_to_string(base.join("logs").join(format!("{kind}_{}.log", outcome.id)))?;
        for field in [
            "Validação inicial",
            "Destino: Seleção",
            "selection.json",
            "Esperado:",
            "Retornado pelo Windows:",
            "Código:",
            "Motivo:",
            "Interrompida",
            "Fim ",
        ] {
            assert!(log.contains(field), "{field}")
        }
    }
    Ok(())
}

#[cfg(test)]
mod simulations {
    use super::*;
    use std::fs;
    fn filled() -> Result<Snapshot> {
        Ok(Snapshot {
            items: 3,
            bytes: 4096,
            volume: 17,
        })
    }
    fn no_review(event: Event) {
        assert!(!matches!(event, Event::Review(..)))
    }
    fn job() -> Job {
        Job {
            mode: Mode {
                advanced: true,
                clean: false,
            },
            disabled: BTreeSet::new(),
            recycle: true,
            hidden: false,
            stop: false.into(),
        }
    }
    #[test]
    fn recycle_only_persisted_selection() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let base = dir.path();
        let config = base.join("config");
        fs::create_dir(&config)?;
        fs::write(config.join("folders.txt"), ORIGINAL)?;
        let all = read_targets(base)?;
        let mut task = job();
        task.disabled = all.iter().map(|t| t.raw.clone()).collect();
        fs::write(
            config.join("selection.json"),
            serde_json::to_vec(&task.disabled)?,
        )?;
        for query in [
            filled as fn() -> Result<Snapshot>,
            || {
                Ok(Snapshot {
                    items: 0,
                    bytes: 0,
                    volume: 17,
                })
            },
            || Err(std::io::Error::from_raw_os_error(5)),
        ] {
            let outcome = task.run_checked(base, &all, no_review, isolated(query))?;
            assert_eq!(
                (
                    outcome.stats.found,
                    outcome.stats.deleted,
                    outcome.stats.freed
                ),
                (0, 0, 0)
            );
            let expected = match query() {
                Ok(s) if s.items == 0 => "0 itens",
                Ok(_) => "3 itens",
                Err(_) => "Código: 5",
            };
            assert_eq!(outcome.stats.errors, usize::from(query().is_err()));
            assert_eq!(outcome.status.contains("com falhas"), query().is_err());
            for kind in ["cleanup", "history"] {
                let text = fs::read_to_string(
                    base.join("logs").join(format!("{kind}_{}.log", outcome.id)),
                )?;
                assert!(
                    text.contains(expected)
                        && text.contains("Lixeira")
                        && text.contains(&outcome.status)
                );
            }
        }
        assert_eq!(base.join("logs").read_dir()?.count(), 6);
        task.stop.store(true, Ordering::Release);
        let result = task.run_checked(base, &all, no_review, isolated(|| panic!()))?;
        assert_eq!(result.status, "Cancelada");
        Ok(())
    }
    #[test]
    fn common_alone_normal_advanced_and_mixed() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut common = official(ORIGINAL)?.remove(0);
        common.path = dir.path().join("ficticio");
        fs::create_dir(&common.path)?;
        let sample = common.path.join("sample");
        let mut task = job();
        for (advanced, recycle) in [(false, true), (false, false), (true, false), (true, true)] {
            task.mode.advanced = advanced;
            task.recycle = recycle;
            fs::write(&sample, "abc")?;
            let mut stats = Stats::default();
            let mut logs = Logs::new(&dir.path().join("logs"), task.mode.label())?;
            let checks = if advanced && recycle {
                isolated(filled)
            } else {
                isolated(|| panic!())
            };
            let status = task.execute(
                std::slice::from_ref(&common),
                &mut logs,
                &mut stats,
                no_review,
                checks,
                || panic!(),
            )?;
            assert_eq!(status, "Simulação concluída");
            assert_eq!((stats.found, stats.bytes, stats.deleted), (1, 3, 0));
            assert_eq!(stats.bin.contains("3 itens"), advanced && recycle);
            assert_eq!(fs::read_to_string(&sample)?, "abc");
        }
        Ok(())
    }
    #[test]
    fn empty_folder_is_not_an_interruption() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut common = official(ORIGINAL)?.remove(0);
        common.path = dir.path().join("empty");
        fs::create_dir(&common.path)?;
        let mut task = job();
        task.recycle = false;
        let mut stats = Stats::default();
        let mut logs = Logs::new(&dir.path().join("logs"), task.mode.label())?;
        let status = task.execute(
            &[common],
            &mut logs,
            &mut stats,
            |e| {
                if let Event::Row(row) = e {
                    assert_eq!(row.status, "Pasta sem arquivos analisáveis")
                }
            },
            isolated(|| panic!()),
            || panic!(),
        )?;
        assert_eq!(status, "Simulação concluída");
        assert_eq!(stats.errors, 0);
        Ok(())
    }
    #[test]
    fn recycle_review_requires_specific_consent() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut task = job();
        task.mode.clean = true;
        for accepted in [false, true] {
            let mut stats = Stats::default();
            let mut logs = Logs::new(&dir.path().join("logs"), task.mode.label())?;
            let mut checks = isolated(filled);
            if accepted {
                checks.apply = |s, _| {
                    assert_eq!(s, filled()?);
                    Ok(())
                };
            }
            let status = task.execute(
                &[],
                &mut logs,
                &mut stats,
                |e| {
                    if let Event::Review(_, paths, tx) = e {
                        assert_eq!(paths, [crate::bin_scope::LABEL]);
                        tx.send(if accepted { paths } else { vec![] }).unwrap()
                    }
                },
                checks,
                || Ok(()),
            )?;
            assert_eq!(
                status,
                if accepted {
                    "Limpeza concluída"
                } else {
                    "Cancelada"
                }
            );
            assert_eq!(stats.bin.contains("esvaziada"), accepted);
        }
        Ok(())
    }
}
