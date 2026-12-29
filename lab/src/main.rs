mod gui;
use cleanup_ai_lab::*;
fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        None => gui::open()?,
        Some("compare") => {
            let a: Vec<_> = std::env::args().collect();
            let n = a.get(4).map_or(Ok(600), |s| s.parse())?;
            let baseline = report::bench(None, "CPU", None, n, |c| Ok(Some(rules(c))))?;
            let ai = model::run(
                std::path::Path::new(a.get(2).ok_or("GGUF")?),
                a.get(3).map_or("CPU", String::as_str),
                n,
                None,
                |_| true,
            )?;
            println!(
                "{}\n{}\n{}",
                baseline.summary(),
                ai.summary(),
                report::save(&[baseline, ai])?
            );
        }
        Some("rules") => {
            let r = report::bench(None, "CPU", None, 600, |c| Ok(Some(rules(c))))?;
            println!("{}\n{}", r.summary(), report::save(&[r])?);
        }
        Some("dataset") => println!("{}", serde_json::to_string(&dataset())?),
        Some("verify") => println!(
            "{}",
            MODELS[verify(std::path::Path::new(
                &std::env::args().nth(2).ok_or("Informe o caminho GGUF")?
            ))?]
            .0
        ),
        _ => println!("CleanUp AI Lab 0.1.0 | dataset | verify MODELO.gguf"),
    }
    Ok(())
}
