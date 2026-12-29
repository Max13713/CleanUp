use super::*;
#[cfg(windows)]
use cleanup::windows::*;
use cleanup::{config::*, inventory::*, logger::*};
#[cfg(windows)]
use std::{env, path::Path};

fn progress(n: usize, total: usize, label: &str) {
    if !io::stdout().is_terminal() {
        return;
    }
    let k = n * 20 / total.max(1);
    print!(
        "\r[{}{}] {n}/{total} {label}        ",
        "█".repeat(k),
        " ".repeat(20 - k)
    );
    let _ = io::stdout().flush();
}
#[cfg(windows)]
fn targets(base: &Path) -> Result<Vec<Target>> {
    let _lock = guard(&base.join("config"))?;
    let mut all = load(base)?;
    resolve(&mut all, base)?;
    Ok(all)
}
#[cfg(windows)]
fn manage(base: &Path) -> Result<()> {
    loop {
        println!(
            "\n========== GERENCIAR CAMINHOS ==========
1. Listar caminhos cadastrados
2. Adicionar caminho
3. Editar caminho personalizado
4. Remover caminho personalizado
5. Validar configuração
0. Voltar"
        );
        let action = ask("Escolha:")?;
        if action == "0" {
            return Ok(());
        }
        let _lock = guard(&base.join("config"))?;
        let mut all = targets(base)?;
        for (i, t) in all.iter().enumerate() {
            println!(
                "{} [{}] {} => {}",
                i + 1,
                if i < 16 { "oficial" } else { "personalizado" },
                t.line(),
                t.path.display()
            );
        }
        match action.as_str() {
            "1" => continue,
            "5" => {
                for t in &all {
                    if let Err(e) = guard(&t.path) {
                        println!("Ausente ou inseguro: {} ({e})", t.name)
                    }
                }
                println!("Estrutura válida. {} destinos.", all.len());
                continue;
            }
            "2" | "3" | "4" => {}
            _ => {
                println!("Opção inválida");
                continue;
            }
        }
        let i = if action == "2" {
            all.len()
        } else {
            let index = ask("Número do caminho personalizado:")?
                .parse::<usize>()
                .unwrap_or_default();
            if index <= 16 || index > all.len() {
                println!("Selecione apenas um cadastro personalizado.");
                continue;
            }
            index - 1
        };
        if action == "4" {
            println!("Remover apenas o cadastro de {}", all[i].path.display());
            all.remove(i);
        } else {
            let name = ask("Nome:")?;
            let path = ask("Caminho absoluto:")?;
            let apps = ask("Processos sem .exe, separados por ; (opcional):")?;
            let adv = match ask("Somente limpeza avançada? [S/n]")?
                .to_uppercase()
                .as_str()
            {
                "" | "S" => true,
                "N" => false,
                _ => {
                    println!("Resposta inválida");
                    continue;
                }
            };
            let t = parse(&format!("{name}|{path}|{apps}|{adv}"))?;
            if i == all.len() {
                all.push(t)
            } else {
                all[i] = t
            }
            resolve(&mut all, base)?;
            let t = &all[i];
            if running(&t.processes)? {
                return Err(invalid("Programa associado aberto"));
            }
            let inv = scan(&t.path, |_| {})?;
            if !inv.errors.is_empty() {
                return Err(invalid("Análise incompleta, cadastro cancelado"));
            }
            color(Yellow);
            println!(
                "Prévia: {}\n{}\n{} arquivos | {} | {} links ignorados\nA limpeza excluirá arquivos também nas subpastas.",
                t.line(),
                t.path.display(),
                inv.files.len(),
                size(inv.bytes),
                inv.links
            );
            if ask("Digite CADASTRAR para autorizar este destino:")? != "CADASTRAR" {
                continue;
            }
        }
        if confirmed(&ask("Digite SIM para salvar a alteração:")?) {
            save(base, &all[16..])?;
            println!("Configuração salva.")
        } else {
            println!("Alteração cancelada.")
        }
    }
}
#[derive(Default)]
struct Stats {
    found: usize,
    bytes: u64,
    deleted: usize,
    freed: u64,
    ignored: usize,
    missing: usize,
    links: usize,
    errors: usize,
}
impl Stats {
    fn summary(&self) -> String {
        format!(
            "============= RESUMO =============
Arquivos encontrados: {}
Espaço analisado: {}
Arquivos excluídos: {}
Espaço liberado estimado: {}
Pastas ignoradas: {} | Ausentes: {}
Links ignorados: {} | Falhas: {}",
            self.found,
            size(self.bytes),
            self.deleted,
            size(self.freed),
            self.ignored,
            self.missing,
            self.links,
            self.errors
        )
    }
}
fn operate(
    all: &[Target],
    mut running: impl FnMut(&[String]) -> Result<bool>,
    mut ask: impl FnMut(&str) -> Result<String>,
    choice: &str,
    logs: &mut Logs,
    s: &mut Stats,
) -> Result<&'static str> {
    let selected: Vec<_> = all.iter().filter(|t| t.selected(choice)).collect();
    let mut plans = vec![];
    for (i, t) in selected.iter().enumerate() {
        progress(i + 1, selected.len(), "Analisando pastas");
        color(Grey);
        println!("\n[ANALISANDO] {} | {}", t.name, t.path.display());
        let result = running(&t.processes).and_then(|open| {
            if open {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "Programa associado aberto",
                ));
            }
            scan(&t.path, |n| {
                if n % 100 == 0 && io::stdout().is_terminal() {
                    print!("\rInventariando: {n} arquivos");
                    let _ = io::stdout().flush();
                }
            })
        });
        let inv = match result {
            Ok(v) => v,
            Err(e) => {
                let label = match e.kind() {
                    io::ErrorKind::NotFound => {
                        s.missing += 1;
                        color(DarkGrey);
                        "AUSENTE"
                    }
                    _ => {
                        s.ignored += 1;
                        if e.kind() != io::ErrorKind::WouldBlock {
                            s.errors += 1
                        }
                        color(Yellow);
                        "IGNORADA"
                    }
                };
                let msg = format!("[{label}] {} | {e}", t.name);
                println!("{msg}");
                logs.event(&format!("[WARN] {msg}"))?;
                continue;
            }
        };
        s.found += inv.files.len();
        s.bytes += inv.bytes;
        s.links += inv.links;
        s.errors += inv.errors.len();
        for e in &inv.errors {
            logs.event(&format!("[ERROR] {e}"))?
        }
        let label = if choice == "1" {
            "SIMULAÇÃO"
        } else {
            "PRONTO"
        };
        let msg = format!(
            "[{label}] {} | {} | {} arquivos | {} | {} links | {} falhas",
            t.name,
            t.path.display(),
            inv.files.len(),
            size(inv.bytes),
            inv.links,
            inv.errors.len()
        );
        color(Cyan);
        println!("\n{msg}");
        logs.event(&format!("[INFO] {msg}"))?;
        if choice != "1" {
            plans.push((*t, inv))
        }
    }
    if choice == "1" {
        return Ok("SIMULAÇÃO CONCLUÍDA - nenhum arquivo foi excluído.");
    }
    color(Yellow);
    println!("ATENÇÃO: exclusão permanente dos arquivos listados, incluindo subpastas.");
    for (t, _) in &plans {
        if all[16..].contains(t)
            && ask(&format!(
                "Destino personalizado {}. Digite o caminho completo para autorizar:",
                t.path.display()
            ))? != t.path.to_string_lossy()
        {
            return Ok("Cancelada");
        }
    }
    if !confirmed(&ask("Digite SIM para confirmar. Outra resposta cancela:")?) {
        return Ok("Cancelada");
    }
    for (t, inv) in plans {
        let before = s.deleted;
        let old_bytes = s.freed;
        let old_errors = s.errors;
        let count = inv.files.len();
        for (i, (p, id)) in inv.files.into_iter().enumerate() {
            if running(&t.processes)? {
                s.ignored += 1;
                logs.event(&format!("[WARN] {} interrompido, programa aberto", t.name))?;
                break;
            }
            progress(i + 1, count, &t.name);
            match delete(&t.path, &p, id) {
                Ok(()) => {
                    s.deleted += 1;
                    s.freed += id[0];
                    logs.event(&format!(
                        "[INFO] Excluído {} | {}",
                        p.display(),
                        size(id[0])
                    ))?
                }
                Err(e) => {
                    s.errors += 1;
                    logs.event(&format!("[ERROR] {} | {e}", p.display()))?
                }
            }
        }
        let msg = format!(
            "{} | Excluídos: {} | Liberado estimado: {} | Falhas: {}",
            t.name,
            s.deleted - before,
            size(s.freed - old_bytes),
            s.errors - old_errors
        );
        println!("\n{msg}");
        logs.event(&msg)?;
    }
    Ok("Limpeza concluída")
}
#[cfg(windows)]
pub fn run(choice: &str) -> Result<()> {
    let exe = env::current_exe()?;
    let base = exe.parent().ok_or(invalid("Sem diretório do executável"))?;
    let _lock = guard(base)?;
    if choice == "4" {
        return manage(base);
    }
    let mode = match choice {
        "1" => "SIMULAÇÃO",
        "2" => "NORMAL",
        _ => "AVANÇADA",
    };
    println!("Modo: {mode}");
    let mut logs = Logs::new(&base.join("logs"), mode)?;
    let mut stats = Stats::default();
    let result = targets(base).and_then(|all| {
        operate(
            &all,
            running,
            |label| {
                if io::stdin().is_terminal() {
                    ask(label)
                } else {
                    Ok(String::new())
                }
            },
            choice,
            &mut logs,
            &mut stats,
        )
    });
    let status = match &result {
        Ok(msg) => msg.to_string(),
        Err(e) => {
            stats.errors += 1;
            format!("Interrompida | totais parciais | {e}")
        }
    };
    let summary = format!("{status}\n{}", stats.summary());
    logs.finish(&summary)?;
    color(if stats.errors > 0 || status == "Cancelada" {
        Yellow
    } else {
        Green
    });
    println!("{summary}");
    color(DarkGrey);
    println!("Logs: {} | {}", base.join("logs").display(), logs.id);
    result?;
    ask("Pressione Enter para sair")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn simulation_and_cancel() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut all = official(ORIGINAL)?;
        for (i, t) in all.iter_mut().enumerate() {
            t.path = tmp.path().join(i.to_string());
            fs::create_dir(&t.path)?;
            fs::write(t.path.join("sample"), "123")?;
        }
        for (choice, expected) in [("1", 12), ("2", 12), ("3", 13)] {
            let mut logs = Logs::new(&tmp.path().join("logs"), choice)?;
            let mut stats = Stats::default();
            let status = operate(
                &all,
                |apps| Ok(apps.iter().any(|s| s == "Discord")),
                |_| {
                    assert_ne!(choice, "1");
                    Ok("sim".into())
                },
                choice,
                &mut logs,
                &mut stats,
            )?;
            assert_eq!(stats.found, expected);
            assert_eq!(stats.ignored, 3);
            assert_eq!(stats.deleted, 0);
            assert_eq!(stats.errors, 0);
            assert!(all.iter().all(|t| t.path.join("sample").is_file()));
            logs.finish(&format!("{status} {}", stats.summary()))?;
        }
        Ok(())
    }
}
