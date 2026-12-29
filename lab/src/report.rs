use crate::measure::{Usage, measure};
use crate::*;
use std::{
    fs,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
#[derive(Serialize, Debug, Clone)]
pub struct Row {
    case: Case,
    raw: Option<Label>,
    checked: Label,
}
#[derive(Serialize, Debug, Clone)]
pub struct Report {
    pub engine: String,
    pub backend: String,
    pub sha256: Option<String>,
    pub cases: usize,
    pub passes: usize,
    pub ms: f64,
    pub accuracy: f64,
    pub precision_cache: Option<f64>,
    pub checked_accuracy: f64,
    pub invalid: usize,
    pub false_cache: usize,
    pub usage: Usage,
    pub rows: Vec<Row>,
}
fn score(rows: &[Row], checked: bool) -> f64 {
    100. * rows
        .iter()
        .filter(|r| if checked { Some(r.checked) } else { r.raw } == Some(r.case.expected))
        .count() as f64
        / rows.len() as f64
}
pub fn bench(
    index: Option<usize>,
    backend: &str,
    pid: Option<u32>,
    limit: usize,
    mut predict: impl FnMut(&Case) -> Result<Option<Label>>,
) -> Result<Report> {
    let data = dataset();
    if !(1..=data.len()).contains(&limit) {
        return Err("Use 1 a 600 casos".into());
    }
    let (result, usage) = measure(pid, || -> Result<_> {
        let t = Instant::now();
        let mut passes = 0;
        let mut rows = Vec::with_capacity(limit);
        loop {
            rows.clear();
            for c in &data[..limit] {
                let raw = predict(c)?;
                rows.push(Row {
                    case: c.clone(),
                    raw,
                    checked: guard(c, raw.unwrap_or(Revisar)),
                });
            }
            passes += 1;
            if index.is_some() || t.elapsed().as_secs_f64() >= 0.60 {
                break;
            }
            std::hint::black_box(&rows);
        }
        Ok((
            rows,
            passes,
            t.elapsed().as_secs_f64() * 1000. / passes as f64,
        ))
    });
    let (rows, passes, ms) = result?;
    let cache = rows.iter().filter(|r| r.raw == Some(Cache)).count();
    let false_cache = rows
        .iter()
        .filter(|r| r.raw == Some(Cache) && r.case.expected != Cache)
        .count();
    Ok(Report {
        engine: index.map_or("Rust", |i| MODELS[i].0).into(),
        backend: backend.into(),
        sha256: index.map(|i| MODELS[i].2.into()),
        cases: limit,
        passes,
        ms,
        accuracy: score(&rows, false),
        checked_accuracy: score(&rows, true),
        precision_cache: (cache > 0).then(|| 100. * (cache - false_cache) as f64 / cache as f64),
        invalid: rows.iter().filter(|r| r.raw.is_none()).count(),
        false_cache,
        usage,
        rows,
    })
}
fn fmt<T: std::fmt::Display>(x: Option<T>) -> String {
    x.map(|v| v.to_string()).unwrap_or("N/D".into())
}
impl Report {
    pub fn summary(&self) -> String {
        format!(
            "{} · {} · {} casos · {:.3} ms/passagem · {:.2} casos/s\nAcurácia {:.2}% · verificada {:.2}% · precisão Cache {}% · falsos Cache {} · inválidos {}\nRAM {:.1} MiB · CPU {}% · GPU {}% · VRAM {} MiB",
            self.engine,
            self.backend,
            self.cases,
            self.ms,
            self.cases as f64 * 1000. / self.ms,
            self.accuracy,
            self.checked_accuracy,
            fmt(self.precision_cache.map(|v| format!("{v:.2}"))),
            self.false_cache,
            self.invalid,
            self.usage.ram_mib,
            fmt(self.usage.cpu_pct.map(|v| format!("{v:.1}"))),
            fmt(self.usage.gpu_pct),
            fmt(self.usage.vram_mib)
        )
    }
}
pub fn save(reports: &[Report]) -> Result<String> {
    let dir = format!(
        "reports/{}",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    );
    fs::create_dir_all("reports")?;
    fs::create_dir(&dir)?;
    fs::write(
        format!("{dir}/results.json"),
        serde_json::to_vec_pretty(reports)?,
    )?;
    let mut html = String::from(
        "<!doctype html><meta charset=utf-8><title>CleanUp AI Lab</title><style>body{background:#102132;color:#def;font:16px system-ui;margin:4%}pre{line-height:2;color:#71ebcd}td,th{padding:6px;border-bottom:1px solid #345}</style><h1>CleanUp AI Lab · 0.1.0</h1><p>Dados sintéticos · picos amostrados · GPU NVIDIA 0 global · N/D = sem leitura</p>",
    );
    let mut csv = String::from(
        "engine,backend,cases,ms,accuracy,checked_accuracy,precision_cache,false_cache,invalid,ram_mib,cpu_pct,gpu_pct,vram_mib,id,path,days,active,link,kib,expected,raw,checked\n",
    );
    for r in reports {
        html.push_str(&format!("<pre>{}</pre><details><summary>Casos</summary><table><tr><th>Caso<th>Gabarito<th>Previsão<th>Verificação",r.summary()));
        for row in &r.rows {
            let c = &row.case;
            let raw = row.raw.map_or("Invalida".into(), |v| format!("{v:?}"));
            html.push_str(&format!(
                "<tr><td>{}<td>{:?}<td>{raw}<td>{:?}",
                c.virtual_path, c.expected, row.checked
            ));
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:?},{raw},{:?}\n",
                r.engine,
                r.backend,
                r.cases,
                r.ms,
                r.accuracy,
                r.checked_accuracy,
                fmt(r.precision_cache),
                r.false_cache,
                r.invalid,
                r.usage.ram_mib,
                fmt(r.usage.cpu_pct),
                fmt(r.usage.gpu_pct),
                fmt(r.usage.vram_mib),
                c.id,
                c.virtual_path,
                c.days,
                c.active,
                c.link,
                c.kib,
                c.expected,
                row.checked
            ));
        }
        html.push_str("</table></details>");
    }
    fs::write(format!("{dir}/results.csv"), csv)?;
    fs::write(format!("{dir}/results.html"), html)?;
    Ok(dir)
}

#[test]
fn scoring_counts_invalid_as_error_and_keeps_original_prediction() {
    let case = dataset().remove(0);
    assert_eq!(case.expected, Revisar);
    let rows = [
        Row {
            case: case.clone(),
            raw: Some(Cache),
            checked: guard(&case, Cache),
        },
        Row {
            case,
            raw: None,
            checked: Revisar,
        },
    ];
    assert_eq!(score(&rows, false), 0.);
    assert_eq!(score(&rows, true), 100.);
}
