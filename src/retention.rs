use chrono::{Days, Local, Months, NaiveDate, NaiveDateTime};
use cleanup::{Result, invalid};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Policy {
    pub count: u32,
    pub unit: usize,
    pub enabled: bool,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            count: 30,
            unit: 0,
            enabled: false,
        }
    }
}
impl Policy {
    pub fn cutoff(self, now: NaiveDate) -> Result<NaiveDate> {
        if self.count == 0 {
            return Err(invalid("Informe uma quantidade positiva"));
        }
        let n = self.count as u64;
        match self.unit {
            0 => now.checked_sub_days(Days::new(n)),
            1 => now.checked_sub_days(Days::new(n * 7)),
            2 => now.checked_sub_months(Months::new(self.count)),
            _ => None,
        }
        .ok_or(invalid("Período inválido ou fora do calendário"))
    }
}
pub fn date(id: &str) -> Option<NaiveDate> {
    let stamp = id.get(..23)?;
    let suffix = id.get(23..)?;
    if !suffix.is_empty()
        && !(suffix.starts_with('_')
            && suffix.len() >= 4
            && suffix[1..].bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let fmt = "%Y-%m-%d_%H-%M-%S-%3f";
    let parsed = NaiveDateTime::parse_from_str(stamp, fmt).ok()?;
    (parsed.format(fmt).to_string() == stamp).then_some(parsed.date())
}
#[derive(Clone)]
pub struct Pair {
    pub id: String,
    marks: [[u64; 4]; 2],
}
impl Pair {
    fn paths(&self, dir: &Path) -> [PathBuf; 2] {
        ["cleanup", "history"].map(|kind| dir.join(format!("{kind}_{}.log", self.id)))
    }
}
fn verified(mut detail: &File, summary: &File, id: &str) -> Result<()> {
    let mut h = String::new();
    summary.take(16385).read_to_string(&mut h)?;
    let head = h.lines().next().unwrap_or_default();
    let mut prefix = vec![0; 1024];
    let n = detail.read(&mut prefix)?;
    let last = detail.metadata()?.len().min(16384);
    detail.seek(SeekFrom::End(-(last as i64)))?;
    let mut tail = vec![];
    detail.read_to_end(&mut tail)?;
    let summary = h.split_once('\n').map_or("", |(_, v)| v);
    if h.len() > 16384
        || ![
            "CleanUp 3.0.0 |",
            "CleanUp 3.1.0",
            "CleanUp 3.2.0 |",
            "CleanUp 3.3.0 |",
            "CleanUp 3.3.1 |",
        ]
        .iter()
        .any(|v| head.starts_with(v))
        || !head.ends_with(&format!("| Execução {id} | Aguardando resumo"))
        || !String::from_utf8_lossy(&prefix[..n])
            .lines()
            .next()
            .is_some_and(|l| l.ends_with(head))
        || !summary.starts_with("Fim ")
        || !summary.contains("Arquivos excluídos: ")
        || !summary.contains("Links ignorados: ")
        || !summary.contains("Falhas: ")
        || !tail.ends_with(summary.as_bytes())
    {
        return Err(invalid("Par sem assinatura de operação concluída"));
    }
    Ok(())
}
#[cfg(unix)]
fn stamp(path: &Path) -> Result<[u64; 4]> {
    use std::os::unix::fs::MetadataExt;
    let m = fs::symlink_metadata(path)?;
    if !m.is_file() || m.nlink() != 1 {
        return Err(invalid("Link"));
    }
    Ok([m.len(), m.dev(), m.ino(), m.mtime_nsec() as u64])
}
#[cfg(windows)]
use cleanup::windows::stamp;
pub fn preview(base: &Path, cut: Option<NaiveDate>) -> Result<Vec<Pair>> {
    let dir = base.join("logs");
    if !dir.try_exists()? {
        return Ok(vec![]);
    }
    #[cfg(windows)]
    let _lock = cleanup::windows::guard(&dir)?;
    if !fs::symlink_metadata(&dir)?.is_dir() {
        return Err(invalid("Diretório redirecionado"));
    }
    let mut pairs = vec![];
    for f in dir.read_dir()? {
        let entry = f?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(id) = name
            .strip_prefix("history_")
            .and_then(|s| s.strip_suffix(".log"))
        else {
            continue;
        };
        let Some(day) = date(id) else { continue };
        if cut.is_some_and(|d| day >= d) {
            continue;
        }
        let mut pair = Pair {
            id: id.into(),
            marks: Default::default(),
        };
        let [a, b] = pair.paths(&dir);
        if let (Ok(m), Ok(n)) = (stamp(&a), stamp(&b))
            && let (Ok(x), Ok(y)) = (File::open(a), File::open(b))
            && verified(&x, &y, id).is_ok()
        {
            pair.marks = [m, n];
            pairs.push(pair)
        }
    }
    Ok(pairs)
}
#[cfg(windows)]
fn remove_pair(dir: &Path, p: &Pair) -> Result<()> {
    use cleanup::windows::*;
    let _lock = guard(dir)?;
    let [a, b] = p.paths(dir);
    let one = lock_log(&a, p.marks[0])?;
    let two = lock_log(&b, p.marks[1])?;
    verified(&one, &two, &p.id)?;
    dispose(one, &a)?;
    dispose(two, &b).map_err(|e| invalid(&format!("Detalhe removido, falha no histórico: {e}")))
}
pub fn purge(base: &Path, pairs: Vec<Pair>) -> String {
    let mut errors = Vec::new();
    let mut count = 0;
    for p in pairs {
        #[cfg(windows)]
        let result = remove_pair(&base.join("logs"), &p);
        #[cfg(not(windows))]
        let result: Result<()> = {
            let _ = base;
            Err(invalid("Requer Windows"))
        };
        match result {
            Ok(()) => count += 1,
            Err(e) => errors.push(format!("{}: {e}", p.id)),
        }
    }
    format!(
        "{count} pares removidos. {} falhas. {}",
        errors.len(),
        errors.join(" • ")
    )
}
pub fn today() -> NaiveDate {
    Local::now().date_naive()
}
#[test]
fn calendar_limits() {
    let now = NaiveDate::from_ymd_opt(2024, 3, 31).unwrap();
    for (unit, days) in [(0, 1), (1, 7), (2, 31)] {
        let cut = Policy {
            count: 1,
            unit,
            enabled: true,
        }
        .cutoff(now)
        .unwrap();
        assert_eq!((now - cut).num_days(), days);
    }
    assert!(date("2023-02-29_00-00-00-000").is_none());
    assert!(
        Policy {
            count: 0,
            ..Default::default()
        }
        .cutoff(now)
        .is_err()
    );
}
#[test]
fn pairs_only() -> Result<()> {
    let t = tempfile::tempdir()?;
    let dir = t.path().join("logs");
    let mut l = cleanup::logger::Logs::new(&dir, "NORMAL")?;
    l.finish("Limpeza concluída\nArquivos excluídos: 0\nLinks ignorados: 0 | Falhas: 0")?;
    let id = l.id.clone();
    drop(l);
    assert_eq!(preview(t.path(), None)?.len(), 1);
    assert!(preview(t.path(), Some(today()))?.is_empty());
    fs::write(dir.join(format!("cleanup_{id}.log")), "estranho")?;
    assert!(preview(t.path(), None)?.is_empty());
    Ok(())
}
#[test]
fn ignores_orphans_hardlinks_and_nested_files() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("logs");
    let mut log = cleanup::logger::Logs::new(&dir, "NORMAL")?;
    log.finish("Limpeza concluída\nArquivos excluídos: 0\nLinks ignorados: 0 | Falhas: 0")?;
    let path = dir.join(format!("cleanup_{}.log", log.id));
    drop(log);
    let nested = dir.join("nested");
    fs::create_dir(&nested)?;
    fs::hard_link(&path, nested.join("link"))?;
    assert!(preview(tmp.path(), None)?.is_empty());
    fs::rename(&path, nested.join("original"))?;
    assert!(preview(tmp.path(), None)?.is_empty());
    assert!(nested.join("link").exists());
    Ok(())
}
#[cfg(windows)]
#[test]
fn locked_log_protects_both_files() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("logs");
    let mut log = cleanup::logger::Logs::new(&dir, "NORMAL")?;
    log.finish("Limpeza concluída\nArquivos excluídos: 0\nLinks ignorados: 0 | Falhas: 0")?;
    drop(log);
    let pair = preview(tmp.path(), None)?.pop().unwrap();
    let [a, b] = pair.paths(&dir);
    let lock = File::open(&b)?;
    assert!(remove_pair(&dir, &pair).is_err());
    assert!(a.exists() && b.exists());
    drop(lock);
    remove_pair(&dir, &pair)?;
    assert!(!a.exists() && !b.exists());
    Ok(())
}
