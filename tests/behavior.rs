use cleanup::{Result, config::*, inventory::*, logger::*};
use std::fs;

#[test]
fn original_contract() -> Result<()> {
    let all = official(include_str!("../config/folders.txt"))?;
    assert_eq!(all.len(), 16);
    for mode in ["1", "2"] {
        assert_eq!(all.iter().filter(|t| t.selected(mode)).count(), 15)
    }
    assert_eq!(all.iter().filter(|t| t.selected("3")).count(), 16);
    assert_eq!(all[15].name, "CrashDumps");
    assert!(all[15].advanced);
    assert!(official(&ORIGINAL.replace("||true", "||false")).is_err());
    assert!(official(&ORIGINAL.replace("|Discord|", "||")).is_err());
    Ok(())
}
#[test]
fn blocked_paths() {
    for p in [
        r"C:\",
        r"\\server\folder",
        r"C:\Windows\Temp",
        r"D:\..\x",
        r"D:\test.",
        r"C:\x:stream",
        r"C:\*\cache",
        r"C:relative",
        r"D:\PROGRA~1",
        r"C:\bad\.\dir",
        r"%BAD%\Cache",
    ] {
        assert!(check_path(p).is_err(), "{p}")
    }
    assert!(check_path(r"E:\jogo\cache").is_ok())
}
#[test]
fn malformed() {
    for s in [
        "a|b|c",
        "a|b|c|yes",
        "a||c|true",
        "|b|c|true",
        "a|b|app.exe|true",
        "a|b|*|true",
        "a|b|;;|true",
    ] {
        assert!(parse(s).is_err(), "{s}")
    }
    assert!(confirmed("SIM"));
    for s in ["sim", "SIM ", "S", ""] {
        assert!(!confirmed(s))
    }
}
#[test]
fn overlap_rejected() -> Result<()> {
    let mut a = parse("Cache|a||false")?;
    a.path = "drive/cache".into();
    let mut b = parse("CacheB|b||true")?;
    b.path = "drive/CACHE/sub".into();
    assert!(unique(&[a.clone(), b.clone()]).is_err());
    b.path = "drive/cacheTwo".into();
    unique(&[a, b])
}
#[test]
fn custom_round_trip() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    fs::create_dir(root.join("config"))?;
    fs::write(root.join("config/folders.txt"), ORIGINAL)?;
    let sentinel = root.join("keep");
    fs::write(&sentinel, "keep")?;
    let mut t = parse(r"Área|D:\jogo\temp|game;client|true")?;
    save(root, &[t.clone()])?;
    assert_eq!(load(root)?[16], t);
    t.name = "Outro".into();
    save(root, &[t.clone()])?;
    assert_eq!(load(root)?[16], t);
    save(root, &[])?;
    assert_eq!(load(root)?.len(), 16);
    assert!(sentinel.exists());
    assert_eq!(
        fs::read_to_string(root.join("config/folders.txt"))?,
        ORIGINAL
    );
    Ok(())
}
#[test]
fn ignores_hard_links() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let a = tmp.path().join("orig");
    fs::write(&a, "keep")?;
    fs::hard_link(a, tmp.path().join("copy"))?;
    assert!(scan(tmp.path(), |_| {})?.files.is_empty());
    Ok(())
}
#[test]
fn directory_link() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("dir");
    let protected = tmp.path().join("protected");
    fs::create_dir(&dir)?;
    fs::create_dir(&protected)?;
    fs::write(protected.join("test"), "keep")?;
    let link = dir.join("link");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&protected, &link)?;
    #[cfg(windows)]
    assert!(
        std::process::Command::new("cmd.exe")
            .args(["/D", "/C", "mklink", "/J"])
            .arg(&link)
            .arg(&protected)
            .status()?
            .success()
    );
    let inv = scan(&dir, |_| {})?;
    assert_eq!(inv.links, 1);
    assert!(inv.files.is_empty() && scan(&link, |_| {}).is_err());
    assert!(protected.join("test").exists());
    Ok(())
}
#[test]
fn logs_and_units() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("logs");
    let mut logs = Logs::new(&dir, "NORMAL")?;
    logs.event("detalhe")?;
    logs.finish("Cancelada")?;
    for kind in ["cleanup", "history"] {
        let text = fs::read_to_string(dir.join(format!("{kind}_{}.log", logs.id)))?;
        assert!(text.contains("Cancelada") && text.contains("NORMAL"));
        assert_eq!(text.contains("detalhe"), kind == "cleanup")
    }
    assert_eq!(size(1024), "1.00 KiB (1024 bytes)");
    Ok(())
}
#[cfg(windows)]
#[test]
fn active_process() -> Result<()> {
    let exe = std::env::current_exe()?;
    assert!(cleanup::windows::running(&[exe
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .into_owned()])?);
    Ok(())
}

#[cfg(windows)]
#[test]
fn locked_file() -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let tmp = tempfile::tempdir()?;
    let file = tmp.path().join("locked");
    fs::write(&file, "keep")?;
    let inv = scan(tmp.path(), |_| {})?;
    let _lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&file)?;
    assert!(delete(tmp.path(), &file, inv.files[0].1).is_err());
    assert!(file.exists());
    Ok(())
}
#[test]
fn failed_save_preserves_previous() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("config").join(CUSTOM);
    fs::create_dir_all(&path)?;
    fs::write(path.join("sentinel"), "original")?;
    assert!(save(tmp.path(), &[]).is_err());
    assert_eq!(fs::read_to_string(path.join("sentinel"))?, "original");
    Ok(())
}
