use crate::{Error, Result, config::*, invalid};
use std::{
    fs::{File, OpenOptions},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    System::{Com::CoTaskMemFree, Diagnostics::ToolHelp::*},
    UI::Shell::*,
};

fn known(id: windows_sys::core::GUID) -> Result<PathBuf> {
    let mut ptr = null_mut();
    // SHGetKnownFolderPath returns a COM-allocated NUL-terminated string.
    unsafe {
        if SHGetKnownFolderPath(&id, KF_FLAG_DONT_VERIFY as u32, null_mut(), &mut ptr) < 0 {
            return Err(invalid("Pasta do Windows indisponível"));
        }
        let mut n = 0;
        while *ptr.add(n) != 0 {
            n += 1
        }
        let text = String::from_utf16(std::slice::from_raw_parts(ptr, n));
        CoTaskMemFree(ptr.cast());
        Ok(text.map_err(|_| invalid("Nome inválido"))?.into())
    }
}
pub fn resolve(all: &mut [Target], base: &Path) -> Result<()> {
    let local = known(FOLDERID_LocalAppData)?;
    let roaming = known(FOLDERID_RoamingAppData)?;
    let win = known(FOLDERID_Windows)?;
    let profile = known(FOLDERID_Profile)?;
    let vars = [
        ("%LOCALAPPDATA%", &local),
        ("%APPDATA%", &roaming),
        ("%WINDIR%", &win),
        ("%USERPROFILE%", &profile),
    ];
    for (i, t) in all.iter_mut().enumerate() {
        let mut s = t.raw.clone();
        for (var, p) in vars {
            if let Some(rest) = s.strip_prefix(var) {
                if !rest.starts_with('\\') {
                    return Err(invalid("Separador ausente"));
                }
                s = format!("{}{rest}", p.display());
                break;
            }
        }
        let p = PathBuf::from(&s);
        if !p.is_absolute() || s.starts_with("\\\\") || overlap(&p, base) {
            return Err(invalid("Destino não local ou sobreposto ao CleanUp"));
        }
        // Reject redirected network folders even for the official roots.
        if s.as_bytes().get(1..3) != Some(b":\\") {
            return Err(invalid("Unidade inválida"));
        }
        if i >= 16 {
            check_path(&s)?;
        }

        let drive: Vec<u16> = s[..3].encode_utf16().chain([0]).collect();
        if unsafe { GetDriveTypeW(drive.as_ptr()) } != 3 {
            return Err(invalid("Use uma unidade local fixa"));
        }
        if i >= 16 {
            for id in [
                FOLDERID_Windows,
                FOLDERID_ProgramFiles,
                FOLDERID_ProgramFilesX86,
                FOLDERID_ProgramData,
                FOLDERID_Desktop,
                FOLDERID_Documents,
                FOLDERID_Downloads,
                FOLDERID_Pictures,
                FOLDERID_Music,
                FOLDERID_Videos,
                FOLDERID_Public,
            ] {
                if overlap(&p, &known(id)?) {
                    return Err(invalid("Pasta protegida"));
                }
            }
            if [&profile, &local, &roaming].iter().any(|a| inside(a, &p))
                || p.components()
                    .nth(1)
                    .is_some_and(|c| c.as_os_str().eq_ignore_ascii_case("Users"))
                    && !inside(&p, &profile)
            {
                return Err(invalid("Perfil protegido"));
            }
        }
        t.path = p;
    }
    unique(all)
}
pub fn running(names: &[String]) -> Result<bool> {
    if names.is_empty() {
        return Ok(false);
    }
    // Snapshot handle is closed on every exit from the loop.
    unsafe {
        let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if h == INVALID_HANDLE_VALUE {
            return Err(Error::last_os_error());
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(h, &mut entry);
        let result = loop {
            if ok == 0 {
                break if GetLastError() == ERROR_NO_MORE_FILES {
                    Ok(false)
                } else {
                    Err(Error::last_os_error())
                };
            }
            let n = entry
                .szExeFile
                .iter()
                .position(|x| *x == 0)
                .unwrap_or(entry.szExeFile.len());
            let exe = String::from_utf16_lossy(&entry.szExeFile[..n]);
            if names
                .iter()
                .any(|name| exe.eq_ignore_ascii_case(&format!("{name}.exe")))
            {
                break Ok(true);
            }
            ok = Process32NextW(h, &mut entry);
        };
        CloseHandle(h);
        result
    }
}
fn open(path: &Path, delete: bool) -> Result<File> {
    open_checked(path, delete, false)
}
fn open_checked(path: &Path, delete: bool, exclusive: bool) -> Result<File> {
    let expected = format!(r"\\?\{}", path.display());
    let failure = |reason: &str, actual: &str, code: Option<i32>| {
        invalid(&format!(
            "{reason} | Caminho: {} | Esperado: {expected} | Retornado pelo Windows: {actual} | Código: {}",
            path.display(),
            code.map_or_else(|| "indisponível".into(), |n| n.to_string())
        ))
    };
    let file = OpenOptions::new()
        .access_mode(
            FILE_READ_ATTRIBUTES
                | if exclusive { FILE_READ_DATA } else { 0 }
                | if delete { DELETE } else { 0 },
        )
        .share_mode(if exclusive {
            0
        } else if delete {
            FILE_SHARE_READ
        } else {
            FILE_SHARE_READ | FILE_SHARE_WRITE
        })
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .map_err(|e| {
            // Preserve NotFound so the engine can distinguish absent folders.
            std::io::Error::new(
                e.kind(),
                failure(
                    &format!("Abertura por handle: {e}"),
                    "indisponível",
                    e.raw_os_error(),
                ),
            )
        })?;
    let mut buf = vec![0u16; 32768];
    let n = unsafe {
        GetFinalPathNameByHandleW(file.as_raw_handle(), buf.as_mut_ptr(), buf.len() as u32, 0)
    } as usize;
    if n == 0 {
        let err = Error::last_os_error();
        return Err(failure(
            &format!("GetFinalPathNameByHandleW: {err}"),
            "indisponível",
            err.raw_os_error(),
        ));
    }
    if n >= buf.len() {
        return Err(failure(
            "Caminho final excede o buffer",
            "indisponível",
            None,
        ));
    }
    let actual = String::from_utf16(&buf[..n])
        .map_err(|_| failure("Nome ambíguo", "UTF-16 inválido", None))?;
    // Never normalize, canonicalize or resolve user-controlled components here.
    if path.to_str().is_none() || !matches_handle_path(&expected, &actual) {
        return Err(failure("Caminho redirecionado ou ambíguo", &actual, None));
    }
    Ok(file)
}
fn info(file: &File) -> Result<BY_HANDLE_FILE_INFORMATION> {
    let mut data = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut data) } == 0 {
        return Err(Error::last_os_error());
    }
    if data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(invalid("Reparse point"));
    }
    Ok(data)
}
pub fn guard(path: &Path) -> Result<Vec<File>> {
    let mut locks = vec![];
    for part in path
        .ancestors()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .skip(1)
    {
        let f = open(part, false)?;
        if info(&f)?.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY == 0 {
            return Err(invalid("Diretório inválido"));
        }
        locks.push(f)
    }
    Ok(locks)
}
fn identity(f: &File) -> Result<[u64; 4]> {
    let d = info(f)?;
    if d.nNumberOfLinks != 1 || d.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0 {
        return Err(invalid("Link ou diretório"));
    }
    let join = |a: u32, b: u32| ((a as u64) << 32) | b as u64;
    Ok([
        join(d.nFileSizeHigh, d.nFileSizeLow),
        d.dwVolumeSerialNumber as u64,
        join(d.nFileIndexHigh, d.nFileIndexLow),
        join(
            d.ftLastWriteTime.dwHighDateTime,
            d.ftLastWriteTime.dwLowDateTime,
        ),
    ])
}
pub fn stamp(p: &Path) -> Result<[u64; 4]> {
    identity(&open(p, false)?)
}
pub fn remove(path: &Path, expected: [u64; 4]) -> Result<()> {
    let _locks = guard(path.parent().ok_or(invalid("Sem pasta"))?)?;
    let file = open(path, true)?;
    if identity(&file)? != expected {
        return Err(invalid("Arquivo alterado"));
    }
    dispose(file, path)
}
pub fn lock_log(path: &Path, expected: [u64; 4]) -> Result<File> {
    let file = open_checked(path, true, true)?;
    if identity(&file)? != expected {
        return Err(invalid("Registro alterado"));
    }
    Ok(file)
}
pub fn dispose(file: File, path: &Path) -> Result<()> {
    let flag = FILE_DISPOSITION_INFO { DeleteFile: true };
    // Delete by validated handle, never reopen the name for deletion.
    if unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            (&flag as *const FILE_DISPOSITION_INFO).cast(),
            size_of_val(&flag) as u32,
        )
    } == 0
    {
        return Err(Error::last_os_error());
    }
    drop(file);
    if path.try_exists()? {
        return Err(invalid("Exclusão não confirmada"));
    }
    Ok(())
}

pub fn show_local(path: &Path) -> Result<()> {
    let windows = known(FOLDERID_Windows)?;
    let dir = path.is_dir();
    let _locks = guard(if dir {
        path
    } else {
        path.parent().ok_or(invalid("Sem diretório"))?
    })?;
    if !dir {
        stamp(path)?;
    }
    let command = if dir {
        "explorer.exe"
    } else {
        "System32\\notepad.exe"
    };
    std::process::Command::new(windows.join(command))
        .arg(path)
        .spawn()?;
    Ok(())
}
