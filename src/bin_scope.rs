// Shell operations are scoped to one fixed volume in the current user session.
use crate::{Result, invalid};
pub const LABEL: &str = "Lixeira • C: • usuário atual";
#[derive(PartialEq, Debug, Clone, Copy)]
pub struct Snapshot {
    pub items: usize,
    pub bytes: u64,
    pub(crate) volume: u32,
}
#[cfg(windows)]
use windows_sys::Win32::{Storage::FileSystem::*, UI::Shell::*};
#[cfg(windows)]
const ROOT: *const u16 = windows_sys::core::w!("C:\\");
#[cfg(windows)]
pub fn query() -> Result<Snapshot> {
    let mut volume = 0;
    let mut data = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        if GetDriveTypeW(ROOT) != 3 {
            return Err(invalid("Volume fixo C: indisponível"));
        }
        if GetVolumeInformationW(
            ROOT,
            std::ptr::null_mut(),
            0,
            &mut volume,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
        ) == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        let hr = SHQueryRecycleBinW(ROOT, &mut data);
        if hr != 0 {
            return Err(invalid(&format!("SHQueryRecycleBinW • HRESULT {hr:#010x}")));
        }
        if data.i64Size < 0 || data.i64NumItems < 0 {
            return Err(invalid("Contagem ou tamanho inválido retornado pelo Shell"));
        }
    }
    Ok(Snapshot {
        items: data.i64NumItems as usize,
        bytes: data.i64Size as u64,
        volume,
    })
}
#[cfg(not(windows))]
pub fn query() -> Result<Snapshot> {
    Err(invalid("Requer Windows"))
}
fn empty() -> Result<()> {
    #[cfg(windows)]
    {
        let hr = unsafe {
            SHEmptyRecycleBinW(
                std::ptr::null_mut(),
                ROOT,
                SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
            )
        };
        if hr == 0 {
            Ok(())
        } else {
            Err(invalid(&format!(
                "Falha ou cancelamento no Shell • {hr:#x}"
            )))
        }
    }
    #[cfg(not(windows))]
    Err(invalid("Requer Windows"))
}
fn checked(
    before: Snapshot,
    mut inspect: impl FnMut() -> Result<Snapshot>,
    run: impl FnOnce() -> Result<()>,
    stop: impl Fn() -> bool,
) -> Result<()> {
    if before.items == 0 || inspect()? != before || stop() {
        return Err(invalid("Escopo alterado ou operação cancelada"));
    }
    run()?;
    let after = inspect()?;
    if after.volume != before.volume || after.items != 0 || after.bytes != 0 {
        return Err(invalid(&format!("Estado final divergente • {after:?}")));
    }
    Ok(())
}
pub fn apply(before: Snapshot, stop: impl Fn() -> bool) -> Result<()> {
    checked(before, query, empty, stop)
}
#[test]
fn fake_shell() {
    let a = Snapshot {
        items: 1,
        bytes: 14,
        volume: 7,
    };
    let zero = Snapshot {
        items: 0,
        bytes: 0,
        ..a
    };
    for other in [
        zero,
        Snapshot { volume: 8, ..a },
        Snapshot { bytes: 13, ..a },
    ] {
        assert!(checked(a, || Ok(other), || panic!(), || false).is_err())
    }
    assert!(checked(a, || Ok(a), || panic!(), || true).is_err());
    assert!(checked(a, || Ok(a), || Ok(()), || false).is_err());
    let mut it = [a, zero].into_iter();
    checked(a, || Ok(it.next().unwrap()), || Ok(()), || false).unwrap();
}
