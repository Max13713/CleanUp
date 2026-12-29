use cleanup::{Result, config::ORIGINAL, invalid};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, io::Write, path::Path};
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub retention: crate::retention::Policy,
    pub theme: usize,
    pub accent: [u8; 3],
    pub scale: f32,
    pub animate: bool,
    pub glass: usize,
    pub opacity: u8,
    pub compact: bool,
    pub drive: usize,
    pub advanced: bool,
    pub unit: usize,
    pub hidden: bool,
    pub notifications: [bool; 3],
    pub remember: bool,
    pub window: Option<[f32; 4]>,
    pub single: bool,
    pub minimized: bool,
    pub tray: bool,
    pub automatic: bool,
    pub beta: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: 0,
            retention: Default::default(),
            accent: [59, 130, 246],
            scale: 1.,
            animate: true,
            glass: 0,
            opacity: 215,
            compact: false,
            drive: 0,
            advanced: false,
            unit: 0,
            hidden: false,
            notifications: [true; 3],
            remember: false,
            window: None,
            single: true,
            minimized: false,
            tray: false,
            automatic: false,
            beta: false,
        }
    }
}
pub fn init(base: &Path) -> Result<()> {
    #[cfg(windows)]
    let _root = cleanup::windows::guard(base)?;
    let dir = base.join("config");
    fs::create_dir_all(&dir)?;
    #[cfg(windows)]
    let _lock = cleanup::windows::guard(&dir)?;
    let path = dir.join("folders.txt");
    if !path.try_exists()? {
        fs::File::create_new(path)?.write_all(ORIGINAL.as_bytes())?
    }
    Ok(())
}
pub fn write(base: &Path, name: &str, value: &impl Serialize) -> Result<()> {
    let dir = base.join("config");
    #[cfg(windows)]
    let _lock = cleanup::windows::guard(&dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    serde_json::to_writer_pretty(&mut tmp, value)?;
    tmp.as_file().sync_all()?;
    tmp.persist(dir.join(name))?;
    Ok(())
}
pub fn read<T: serde::de::DeserializeOwned + Default>(base: &Path, name: &str) -> Result<T> {
    let p = base.join("config").join(name);
    if !p.try_exists()? {
        return Ok(T::default());
    }
    Ok(serde_json::from_slice(&fs::read(p)?)?)
}
pub type Selection = BTreeSet<String>;
#[derive(Default, Serialize, Clone)]
pub struct Record {
    pub id: String,
    pub mode: String,
    pub duration: String,
    pub found: u64,
    pub deleted: u64,
    pub bytes: u64,
    pub freed: u64,
    pub errors: u64,
    pub status: String,
}
fn number(s: &str) -> u64 {
    s.split_once('(')
        .map_or(s, |v| v.1)
        .split_whitespace()
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}
fn parse(id: &str, s: &str) -> Option<Record> {
    let mut lines = s.lines();
    let head = lines.next()?;
    if !head.starts_with("CleanUp 3.") {
        return None;
    }
    let mut r = Record {
        id: id.into(),
        mode: head.split(" | ").nth(1)?.into(),
        status: "Incompleta".into(),
        ..Default::default()
    };
    if let Some(end) = lines.next().and_then(|l| l.split_once("Duração ")) {
        r.duration = end.1.into();
        let status = lines.next().unwrap_or_default();
        for l in lines {
            if let Some((k, v)) = l.split_once(": ") {
                match k {
                    "Arquivos encontrados" => r.found = number(v),
                    "Arquivos excluídos" => r.deleted = number(v),
                    "Espaço analisado" => r.bytes = number(v),
                    "Espaço liberado estimado" => r.freed = number(v),
                    "Links ignorados" => {
                        if let Some((_, count)) = v.split_once("Falhas: ") {
                            r.errors = number(count);
                            r.status = status.into()
                        }
                    }
                    _ => (),
                }
            }
        }
    }
    Some(r)
}
pub fn history(base: &Path) -> Result<Vec<Record>> {
    let dir = base.join("logs");
    if !dir.try_exists()? {
        return Ok(vec![]);
    }
    #[cfg(windows)]
    let _lock = cleanup::windows::guard(&dir)?;
    let mut out = vec![];
    for file in dir.read_dir()? {
        let f = file?;
        if !f.file_type()?.is_file() {
            continue;
        }
        let name = f.file_name().to_string_lossy().into_owned();
        if let Some(id) = name
            .strip_prefix("history_")
            .and_then(|s| s.strip_suffix(".log"))
            && id.chars().all(|c| c.is_ascii_digit() || "_-".contains(c))
            && let Ok(s) = fs::read_to_string(f.path())
            && let Some(r) = parse(id, &s)
        {
            out.push(r)
        }
    }
    out.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(out)
}
#[cfg(windows)]
#[allow(dead_code)]
pub fn export(path: std::path::PathBuf, records: &[&Record]) -> Result<()> {
    let mut f = fs::File::create_new(&path)?;
    match path.extension().and_then(|e| e.to_str()) {
        Some("json") => serde_json::to_writer_pretty(f, records)?,
        Some("txt") => {
            for r in records {
                writeln!(
                    f,
                    "{} | {} | {} | {} arquivos, {} bytes analisados | {} excluídos, {} bytes estimados | {} falhas | {}",
                    r.id,
                    r.mode,
                    r.duration,
                    r.found,
                    r.bytes,
                    r.deleted,
                    r.freed,
                    r.errors,
                    r.status
                )?
            }
        }
        _ => {
            let mut w = csv::WriterBuilder::new().has_headers(false).from_writer(f);
            w.write_record([
                "Data",
                "Operação",
                "Duração",
                "Arquivos",
                "Excluídos",
                "Bytes analisados",
                "Bytes liberados estimados",
                "Falhas",
                "Status",
            ])?;
            for r in records {
                w.serialize(r)?
            }
            w.flush()?
        }
    }
    Ok(())
}
pub fn total(records: &[Record]) -> u64 {
    records
        .iter()
        .filter(|r| r.status != "Incompleta" && !r.mode.to_uppercase().starts_with("SIM"))
        .fold(0, |sum, r| sum.saturating_add(r.freed))
}
pub fn drives() -> Vec<(String, u64, u64)> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::*;
        let mut out = vec![];
        for letter in 'A'..='Z' {
            let root = format!("{letter}:\\");
            let wide: Vec<_> = root.encode_utf16().chain([0]).collect();
            let (mut capacity, mut free) = (0, 0);
            unsafe {
                if GetDriveTypeW(wide.as_ptr()) == 3
                    && GetDiskFreeSpaceExW(
                        wide.as_ptr(),
                        std::ptr::null_mut(),
                        &mut capacity,
                        &mut free,
                    ) != 0
                    && capacity > 0
                {
                    out.push((root, capacity, free))
                }
            }
        }
        out
    }
    #[cfg(not(windows))]
    {
        let Ok(data) = std::process::Command::new("df")
            .args(["-B1", "--output=size,avail", "/"])
            .output()
        else {
            return vec![];
        };
        let text = String::from_utf8_lossy(&data.stdout);
        let mut numbers = text
            .split_whitespace()
            .filter_map(|v| v.parse::<u64>().ok());
        match (numbers.next(), numbers.next()) {
            (Some(cap), Some(free)) if cap > 0 => vec![("/".into(), cap, free)],
            _ => vec![],
        }
    }
}
pub fn open(p: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        if !p.try_exists()? {
            return Err(invalid("Arquivo indisponível"));
        }
        cleanup::windows::show_local(p)
    }
    #[cfg(not(windows))]
    {
        let _ = p;
        Err(invalid("Disponível no Windows"))
    }
}
#[test]
fn legacy_summary() {
    let r=parse("2026","CleanUp 3.0.0 | NORMAL | Início\nFim X | Duração 2s\nLimpeza concluída\nArquivos encontrados: 2\nEspaço analisado: 1.00 KiB (1024 bytes)\nEspaço liberado estimado: 25 B\nLinks ignorados: 0 | Falhas: 1").unwrap();
    assert_eq!((r.bytes, r.errors), (1024, 1));
    assert_eq!(total(&[r]), 25);
}
#[test]
fn preferences() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    init(tmp.path())?;
    write(
        tmp.path(),
        "settings.json",
        &Settings {
            scale: 1.3,
            ..Default::default()
        },
    )?;
    assert_eq!(read::<Settings>(tmp.path(), "settings.json")?.scale, 1.3);
    Ok(())
}
#[test]
fn previous_settings_keep_choices_without_opt_ins() -> Result<()> {
    let settings: Settings =
        serde_json::from_str(r#"{"theme":2,"scale":1.25,"compact":true,"accent":[45,119,235]}"#)?;
    assert!(settings.compact && settings.theme == 2 && settings.scale == 1.25);
    assert!(!settings.retention.enabled && !settings.tray && !settings.automatic);
    Ok(())
}
