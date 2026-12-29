use crate::{Result, invalid};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub const ORIGINAL: &str = include_str!("../legacy/2.3.1/config/folders.txt");
pub const CUSTOM: &str = "custom_folders.txt";
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub name: String,
    pub raw: String,
    pub processes: Vec<String>,
    pub advanced: bool,
    pub path: PathBuf,
}
impl Target {
    pub fn line(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            self.name,
            self.raw,
            self.processes.join(";"),
            self.advanced
        )
    }
    pub fn selected(&self, mode: &str) -> bool {
        !self.advanced || mode == "3"
    }
}
fn lines(s: &str) -> impl Iterator<Item = &str> {
    s.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
}
pub fn parse(line: &str) -> Result<Target> {
    let fields: Vec<_> = line.split('|').map(str::trim).collect();
    let [name, raw, apps, adv] = fields[..] else {
        return Err(invalid("Esperados quatro campos"));
    };
    if name.is_empty()
        || name.starts_with('#')
        || raw.is_empty()
        || line.chars().any(char::is_control)
    {
        return Err(invalid("Nome ou caminho inválido"));
    }
    let mut processes = vec![];
    if !apps.is_empty() {
        for app in apps.split(';').map(str::trim) {
            if app.is_empty()
                || app.to_ascii_lowercase().ends_with(".exe")
                || !app
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
            {
                return Err(invalid("Use processos sem .exe separados por ;"));
            }
            processes.push(app.to_string())
        }
    }
    Ok(Target {
        name: name.into(),
        raw: raw.into(),
        processes,
        advanced: adv.parse().map_err(|_| invalid("Use true ou false"))?,
        path: PathBuf::new(),
    })
}
pub fn check_path(s: &str) -> Result<()> {
    let bytes = s.as_bytes();
    if bytes.len() < 4
        || !bytes[0].is_ascii_alphabetic()
        || &bytes[1..3] != b":\\"
        || s[3..].contains([':', '*', '?', '/', '%', '"', '<', '>', '|', '~'])
        || s.chars().any(char::is_control)
        || s[3..].split('\\').any(|c| {
            c.is_empty()
                || c.ends_with(['.', ' '])
                || matches!(
                    c.to_ascii_lowercase().as_str(),
                    "windows"
                        | "system32"
                        | "program files"
                        | "program files (x86)"
                        | "programdata"
                        | "$recycle.bin"
                        | "system volume information"
                        | "recovery"
                        | "boot"
                        | "efi"
                        | "windowsapps"
                )
        })
    {
        return Err(invalid("Caminho personalizado inválido ou protegido"));
    }
    Ok(())
}
pub fn inside(path: &Path, root: &Path) -> bool {
    let mut parts = path.components();
    root.components().all(|r| {
        parts.next().is_some_and(|p| {
            p.as_os_str().to_string_lossy().to_uppercase()
                == r.as_os_str().to_string_lossy().to_uppercase()
        })
    })
}
pub fn overlap(a: &Path, b: &Path) -> bool {
    inside(a, b) || inside(b, a)
}
pub fn unique(all: &[Target]) -> Result<()> {
    for (i, t) in all.iter().enumerate() {
        if all[..i]
            .iter()
            .any(|o| o.name.to_uppercase() == t.name.to_uppercase() || overlap(&o.path, &t.path))
        {
            return Err(invalid("Nome repetido ou destinos sobrepostos"));
        }
    }
    Ok(())
}
pub fn official(text: &str) -> Result<Vec<Target>> {
    if !lines(text).eq(lines(ORIGINAL)) {
        return Err(invalid(
            "Os 16 destinos oficiais devem corresponder à versão 2.3.1",
        ));
    }
    lines(text).map(parse).collect()
}
pub fn load(base: &Path) -> Result<Vec<Target>> {
    let path = base.join("config").join("folders.txt");
    let mut all = fs::read_to_string(&path)
        .and_then(|text| official(&text))
        .map_err(|e| crate::logger::diagnostic("Leitura", "Destinos oficiais", &path, e))?;
    let file = base.join("config").join(CUSTOM);
    if file.try_exists()? {
        for l in lines(
            &fs::read_to_string(&file)
                .map_err(|e| crate::logger::diagnostic("Leitura", "Personalizados", &file, e))?,
        ) {
            all.push(
                parse(l).map_err(|e| {
                    crate::logger::diagnostic("Validação", "Personalizados", &file, e)
                })?,
            )
        }
    }
    Ok(all)
}
pub fn save(base: &Path, custom: &[Target]) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(base.join("config"))?;
    writeln!(tmp, "# Nome|Caminho|Processos|Avancado")?;
    for t in custom {
        writeln!(tmp, "{}", t.line())?
    }
    tmp.as_file().sync_all()?;
    tmp.persist(base.join("config").join(CUSTOM))?;
    Ok(())
}

// Keep the exact Windows spelling, including separators and namespace prefix.
#[cfg(any(windows, test))]
pub(crate) fn matches_handle_path(expected: &str, actual: &str) -> bool {
    expected.eq_ignore_ascii_case(actual)
}

#[test]
fn strict_comparison_reproduces_mixed_separator_failure() {
    let actual = r"\\?\C:\CleanUp\config\selection.json";
    assert!(!matches_handle_path(
        r"\\?\C:\CleanUp\config/selection.json",
        actual
    ));
    assert!(matches_handle_path(
        r"\\?\C:\CleanUp\config\selection.json",
        actual
    ));
    assert!(!matches_handle_path(
        r"\\?\C:\CleanUp\other\selection.json",
        actual
    ));
    assert!(!matches_handle_path(
        r"\\?\C:\CleanUp\other\..\config\selection.json",
        actual
    ));
}
