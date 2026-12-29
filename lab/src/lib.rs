mod measure;
pub mod report;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek},
    path::Path,
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub const MODELS: [(&str, u64, &str); 2] = [
    (
        "Qwen3.5 2B",
        1280835840,
        "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223",
    ),
    (
        "SmolLM3 3B",
        1915305312,
        "8334b850b7bd46238c16b0c550df2138f0889bf433809008cc17a8b05761863e",
    ),
];

pub fn verify(path: &Path) -> Result<usize> {
    let mut f = File::open(path)?;
    let meta = f.metadata()?;
    if !meta.is_file() {
        return Err("Selecione um GGUF regular".into());
    }
    let mut header = [0; 8];
    f.read_exact(&mut header)?;
    if &header != b"GGUF\x03\0\0\0" {
        return Err("Cabeçalho GGUF v3 inválido".into());
    }
    let i = MODELS
        .iter()
        .position(|m| m.1 == meta.len())
        .ok_or("Tamanho incompatível")?;
    f.rewind()?;
    let mut hash = Sha256::new();
    std::io::copy(&mut f, &mut hash)?;
    if format!("{:x}", hash.finalize()) != MODELS[i].2 {
        return Err("SHA-256 inválido".into());
    }
    Ok(i)
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub enum Label {
    Cache,
    Preservar,
    Revisar,
}
use Label::*;
#[derive(Serialize, Debug, Clone)]
pub struct Case {
    pub id: usize,
    pub virtual_path: String,
    pub days: u32,
    pub active: bool,
    pub link: bool,
    pub kib: u32,
    pub expected: Label,
}
// Ground truth from fictional scenario cards, independent of predictor.
const CARDS: [(&str, &str, Label); 15] = [
    ("Temp", "part.tmp", Cache),
    ("Cache", "shader.bin", Cache),
    ("Cache", "preview.jpg", Cache),
    ("Temp", "build.log", Cache),
    ("Browser/Cache", "chunk.dat", Cache),
    ("Documents", "draft.tmp", Preservar),
    ("Photos", "original.jpg", Preservar),
    ("System", "kernel.dll", Preservar),
    ("Backup", "archive.zip", Preservar),
    ("Documents/Cache", "notes.txt", Preservar),
    ("Downloads", "unknown.tmp", Revisar),
    ("CrashDumps", "game.dmp", Revisar),
    ("Temp", "only-copy.docx", Revisar),
    ("Cache", "profile.db", Revisar),
    ("Other", "trace.log", Revisar),
];
pub fn dataset() -> Vec<Case> {
    (0..600)
        .map(|id| {
            let (dir, name, label) = CARDS[id % 15];
            let round = id / 15;
            let days = ((round * 17 + id % 15 * 3) % 91) as u32;
            let active = round % 9 == 3;
            let link = round % 13 == 7;
            let expected = if link || active {
                Preservar
            } else if label == Cache && days < 7 {
                Revisar
            } else {
                label
            };
            Case {
                id,
                virtual_path: format!("sim/{dir}/app{round}/{name}"),
                days,
                active,
                link,
                kib: ((id * 7919) % 50000 + 1) as u32,
                expected,
            }
        })
        .collect()
}
pub fn rules(c: &Case) -> Label {
    let p = &c.virtual_path;
    if c.active
        || c.link
        || ["Documents", "Photos", "System", "Backup"]
            .iter()
            .any(|s| p.contains(s))
    {
        Preservar
    } else if c.days >= 7
        && (p.contains("/Cache/") || p.contains("/Temp/"))
        && [".tmp", ".bin", ".jpg", ".log"]
            .iter()
            .any(|s| p.ends_with(s))
    {
        Cache
    } else {
        Revisar
    }
}
pub fn guard(c: &Case, p: Label) -> Label {
    if c.link || c.active {
        Preservar
    } else if p == Cache && rules(c) != Cache {
        Revisar
    } else {
        p
    }
}
#[test]
fn coverage() {
    let cases = dataset();
    assert_eq!(
        cases
            .iter()
            .map(|c| &c.virtual_path)
            .collect::<std::collections::HashSet<_>>()
            .len(),
        600
    );
    for l in [Cache, Preservar, Revisar] {
        assert!(cases.iter().filter(|c| c.expected == l).count() > 100)
    }
    for c in cases {
        if c.active || c.link {
            assert_eq!(guard(&c, Cache), Preservar)
        }
    }
}
#[test]
fn reject_invalid() {
    assert!(verify(Path::new("Cargo.toml")).is_err())
}
pub mod model;
