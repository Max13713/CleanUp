use cleanup::{Result, invalid};
use crossterm::{
    cursor::MoveTo,
    execute,
    style::{Color::*, ResetColor, SetBackgroundColor, SetForegroundColor},
    terminal::{Clear, ClearType, SetTitle},
};
use std::io::{self, IsTerminal, Write};
#[cfg(any(windows, test))]
mod app;
fn color(c: crossterm::style::Color) {
    if io::stdout().is_terminal() {
        let _ = execute!(io::stdout(), SetForegroundColor(c));
    }
}
fn ask(label: &str) -> Result<String> {
    color(Cyan);
    print!("{label} ");
    io::stdout().flush()?;
    let mut s = String::new();
    if io::stdin().read_line(&mut s)? == 0 {
        return Err(invalid("Entrada encerrada"));
    }
    Ok(s.trim_end_matches(['\r', '\n']).into())
}
fn menu() -> Result<()> {
    #[cfg_attr(not(windows), allow(clippy::never_loop))]
    loop {
        if io::stdout().is_terminal() {
            execute!(
                io::stdout(),
                SetTitle("CleanUp 3.0.0"),
                SetBackgroundColor(Black),
                Clear(ClearType::All),
                MoveTo(0, 0)
            )?
        }
        color(Cyan);
        println!(
            "========================================
             CleanUp 3.0.0
========================================
1. Simulação (não exclui nada)
2. Limpeza normal
3. Limpeza avançada (inclui CrashDumps)
4. Gerenciar caminhos
0. Sair\n"
        );
        let choice = ask("Escolha uma opção:")?;
        #[cfg(windows)]
        if choice == "4" {
            app::run(&choice)?;
            continue;
        }
        return match choice.as_str() {
            "0" => Ok(()),
            "1" | "2" | "3" | "4" => {
                #[cfg(windows)]
                {
                    app::run(&choice)
                }
                #[cfg(not(windows))]
                Err(invalid("Operações disponíveis apenas no Windows x64"))
            }
            _ => Err(invalid("Opção inválida.")),
        };
    }
}
fn main() {
    let result = menu();
    if let Err(e) = &result {
        color(Red);
        eprintln!("Operação interrompida: {e}");
        if io::stdin().is_terminal() {
            let _ = ask("Pressione Enter para sair");
        }
    }
    if io::stdout().is_terminal() {
        let _ = execute!(io::stdout(), ResetColor);
    }
    if result.is_err() {
        std::process::exit(1)
    }
}
