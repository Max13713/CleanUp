use cleanup_ai_lab::*;
fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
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
