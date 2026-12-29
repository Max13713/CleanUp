use crate::Result;
use chrono::Local;
use std::{
    fs::{self, File},
    io::{ErrorKind, Write},
    path::Path,
    time::Instant,
};
pub struct Logs {
    detail: File,
    history: File,
    start: Instant,
    pub id: String,
}
impl Logs {
    pub fn new(dir: &Path, mode: &str) -> Result<Self> {
        fs::create_dir_all(dir)?;
        #[cfg(windows)]
        let _guard = crate::windows::guard(dir)?;
        Self::at(
            dir,
            mode,
            &Local::now().format("%Y-%m-%d_%H-%M-%S-%3f").to_string(),
        )
    }
    fn at(dir: &Path, mode: &str, stamp: &str) -> Result<Self> {
        for n in 0u64.. {
            let id = if n == 0 {
                stamp.to_string()
            } else {
                format!("{stamp}_{n:03}")
            };
            if dir.join(format!("history_{id}.log")).try_exists()? {
                continue;
            }
            let create = |kind: &str| File::create_new(dir.join(format!("{kind}_{id}.log")));
            let detail = match create("cleanup") {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                v => v?,
            };
            let history = match create("history") {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                v => v?,
            };
            let mut logs = Self {
                detail,
                history,
                start: Instant::now(),
                id,
            };
            logs.both(&format!(
                "CleanUp 3.3.1 | {mode} | Início {} | Execução {} | Aguardando resumo",
                Local::now(),
                logs.id
            ))?;
            return Ok(logs);
        }
        unreachable!()
    }
    pub fn event(&mut self, text: &str) -> Result<()> {
        writeln!(self.detail, "{} {text}", Local::now().format("%F %T"))
    }
    fn both(&mut self, text: &str) -> Result<()> {
        writeln!(self.history, "{text}")?;
        self.event(text)
    }
    pub fn finish(&mut self, status: &str) -> Result<()> {
        self.both(&format!(
            "Fim {} | Duração {:.3?}\n{status}",
            Local::now(),
            self.start.elapsed()
        ))
    }
}
pub fn size(n: u64) -> String {
    for (scale, unit) in [(1 << 30, "GiB"), (1 << 20, "MiB"), (1024, "KiB")] {
        if n >= scale {
            return format!("{:.2} {unit} ({n} bytes)", n as f64 / scale as f64);
        }
    }
    format!("{n} B")
}
#[test]
fn collision() -> Result<()> {
    let dir = tempfile::tempdir()?;
    for _ in 0..2 {
        Logs::at(dir.path(), "TEST", "same")?.finish("fim")?
    }
    assert_eq!(dir.path().read_dir()?.count(), 4);
    Ok(())
}

pub(crate) fn diagnostic(
    stage: &str,
    destination: &str,
    path: &Path,
    error: std::io::Error,
) -> std::io::Error {
    let code = error
        .raw_os_error()
        .map_or_else(|| "indisponível".into(), |c| c.to_string());
    let details = if error.to_string().contains("Retornado pelo Windows:") {
        String::new()
    } else {
        format!(
            " | Esperado: {} | Retornado pelo Windows: indisponível | Código: {code}",
            path.display()
        )
    };
    crate::invalid(&format!(
        "Etapa: {stage} | Destino: {destination} | Caminho: {}{details} | Motivo: {error}",
        path.display()
    ))
}
