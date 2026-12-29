#[cfg(windows)]
use crate::windows as platform;
use crate::{Result, invalid};
use std::{
    fs,
    path::{Path, PathBuf},
};
#[cfg(unix)]
mod platform {
    use super::*;
    use std::os::unix::fs::MetadataExt;
    pub fn guard(p: &Path) -> Result<()> {
        for dir in p.ancestors() {
            if !dir.as_os_str().is_empty() && !fs::symlink_metadata(dir)?.is_dir() {
                return Err(invalid("Diretório inseguro"));
            }
        }
        Ok(())
    }
    pub fn stamp(p: &Path) -> Result<[u64; 4]> {
        let m = fs::symlink_metadata(p)?;
        if !m.is_file() || m.nlink() != 1 {
            return Err(invalid("Link ou diretório"));
        }
        Ok([m.len(), m.dev(), m.ino(), m.mtime_nsec() as u64])
    }
}
#[derive(Default)]
pub struct Inventory {
    pub files: Vec<(PathBuf, [u64; 4])>,
    pub links: usize,
    pub errors: Vec<String>,
    pub bytes: u64,
}
pub fn scan(root: &Path, progress: impl FnMut(usize)) -> Result<Inventory> {
    scan_until(root, progress, || false)
}
pub fn scan_until(
    root: &Path,
    mut progress: impl FnMut(usize),
    stop: impl Fn() -> bool,
) -> Result<Inventory> {
    let mut inv = Inventory::default();
    let mut stack = vec![root.to_owned()];
    #[cfg(windows)]
    let _root = platform::guard(root)?;
    #[cfg(unix)]
    platform::guard(root)?;
    while let Some(dir) = stack.pop() {
        if stop() {
            break;
        }
        let visit = || -> Result<()> {
            #[cfg(windows)]
            let _guard = platform::guard(&dir)?;
            #[cfg(unix)]
            platform::guard(&dir)?;
            for item in fs::read_dir(&dir)? {
                if stop() {
                    break;
                }
                let p = item?.path();
                let m = fs::symlink_metadata(&p)
                    .map_err(|e| crate::logger::diagnostic("Metadados", "Entrada", &p, e))?;
                #[cfg(windows)]
                let link = std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0;
                #[cfg(unix)]
                let link = m.is_symlink();
                if link {
                    inv.links += 1
                } else if m.is_dir() {
                    stack.push(p)
                } else if m.is_file() {
                    match platform::stamp(&p) {
                        Ok(id) => {
                            inv.bytes += id[0];
                            inv.files.push((p, id));
                            progress(inv.files.len())
                        }
                        Err(e) => inv.errors.push(
                            crate::logger::diagnostic("Identidade do arquivo", "Arquivo", &p, e)
                                .to_string(),
                        ),
                    }
                }
            }
            Ok(())
        };
        let mut visit = visit;
        if let Err(e) = visit() {
            inv.errors.push(
                crate::logger::diagnostic("Leitura de diretório", "Subpasta", &dir, e).to_string(),
            )
        }
    }
    Ok(inv)
}
pub fn confirmed(answer: &str) -> bool {
    answer == "SIM"
}
pub fn delete(root: &Path, p: &Path, id: [u64; 4]) -> Result<()> {
    if !p.starts_with(root) || p.components().any(|c| c == std::path::Component::ParentDir) {
        return Err(invalid("Fora do destino"));
    }
    #[cfg(windows)]
    return platform::remove(p, id);
    #[cfg(all(unix, test))]
    {
        platform::guard(p.parent().unwrap())?;
        if platform::stamp(p)? != id {
            return Err(invalid("Alterado"));
        }
        fs::remove_file(p)
    }
    #[cfg(all(unix, not(test)))]
    {
        let _ = id;
        Err(invalid("Exclusão disponível apenas no Windows"))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_cleanup() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("cache");
        fs::create_dir(&root)?;
        let outside = tmp.path().join("protected");
        fs::write(&outside, "keep")?;
        let file = root.join("sample");
        fs::write(&file, "abc")?;
        let data = scan(&root, |_| {})?;
        assert_eq!(data.bytes, 3);
        let id = data.files[0].1;
        assert!(delete(&root, &outside, id).is_err());
        fs::write(root.join("new"), "new")?;
        delete(&root, &file, id)?;
        assert!(root.is_dir() && !file.exists() && root.join("new").exists() && outside.exists());
        Ok(())
    }
    #[test]
    fn changed_file() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let p = tmp.path().join("a");
        fs::write(&p, "foo")?;
        let id = scan(tmp.path(), |_| {})?.files[0].1;
        fs::write(&p, "changed")?;
        assert!(delete(tmp.path(), &p, id).is_err() && p.exists());
        Ok(())
    }
}
