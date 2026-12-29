# CleanUp 3.0.0

Utilitário portátil e manual para analisar e limpar arquivos temporários no Windows x64, desenvolvido em Rust.

> **Status:** a versão 3.0.0 (console) está em validação no Windows. A versão 3.1, com interface gráfica, está planejada; ainda não está disponível nesta base.

## Versões

| Versão | Situação | Local |
| --- | --- | --- |
| 3.1 | Planejada — interface gráfica | [Roadmap](docs/ROADMAP.md) |
| 3.0.0 | Rust — em validação | [Código-fonte](src/) · [Distribuição Windows x64](dist/3.0.0-windows-x64/) |
| 2.3.1 | Referência PowerShell | [Versão legada](legacy/2.3.1/) |

## Estrutura do repositório

- `src/`: código Rust atual.
- `tests/`: testes automatizados com dados fictícios.
- `config/`: definição oficial dos 16 destinos.
- `legacy/2.3.1/`: referência PowerShell e documentação histórica.
- `dist/3.0.0-windows-x64/`: distribuição 3.0.0 previamente armazenada no repositório.
- `docs/`: planejamento e documentação auxiliar.
- [`CHANGELOG.md`](CHANGELOG.md): histórico de versões.
- [`CONTEXT.md`](CONTEXT.md) e [`AGENTS.md`](AGENTS.md): contexto e orientações de desenvolvimento.

Para distribuições futuras, prefira o GitHub Releases após aprovação do responsável, em vez de adicionar novos executáveis ao código-fonte.

## Uso

Extraia o ZIP para uma pasta local gravável fora dos destinos de limpeza, por exemplo em uma subpasta própria de ferramentas. Mantenha `config/folders.txt` ao lado do executável na estrutura fornecida. Abra `CleanUp.exe` como usuário comum. O programa funciona sem BAT, PowerShell ou instalação do Rust.

| Opção | Efeito |
|---|---|
| 1. Simulação | Analisa os 15 destinos normais e personalizados normais. Nenhum arquivo do inventário é removido. |
| 2. Limpeza normal | Analisa os mesmos destinos e aguarda confirmação. |
| 3. Limpeza avançada | Inclui CrashDumps e personalizados avançados. Dumps podem ser úteis para diagnóstico. |
| 4. Gerenciar caminhos | Lista, adiciona, edita, remove cadastros personalizados e valida a configuração. |
| 0. Sair | Encerra sem criar logs. |

**A exclusão é permanente e inclui arquivos nas subpastas.** As pastas permanecem. Confira a simulação antes de limpar. Feche jogos e programas associados. Cada destino personalizado selecionado para limpeza exige digitar seu caminho expandido. Digite exatamente `SIM` na confirmação final ou qualquer outra resposta para cancelar. Não use limpezas reais antes da validação em Windows isolado.

## Destinos

O arquivo externo UTF-8 `config/folders.txt` contém os 16 destinos da versão 2.3.1. Alterar campos, ordem ou destinos oficiais bloqueia a operação. Linhas vazias e comentários iniciados por # são ignorados.

Para cadastrar uma pasta local de outra unidade fixa, selecione 4 e depois 2. Informe nome, caminho absoluto sem barra final, processos sem .exe separados por ponto e vírgula e modo. Enter seleciona o modo avançado. Confira a prévia, digite CADASTRAR e depois SIM. O cadastro não exclui arquivos. Editar substitui os campos do item escolhido e remover apaga apenas o cadastro.

O programa cria `config/custom_folders.txt` na primeira gravação. Exemplo do formato Nome|Caminho|Processos|Avancado:

```text
Cache de exemplo|D:\Aplicativos\Exemplo\Cache|Exemplo;Auxiliar|true
```

São reconhecidos os prefixos %LOCALAPPDATA%, %APPDATA%, %USERPROFILE% e %WINDIR% com os locais conhecidos do Windows. Use a interface para cadastrar. Um arquivo inválido pode exigir correção manual com o programa fechado. Não execute duas instâncias para editar simultaneamente.

## Proteções e limites

- Rejeita raízes, rede, padrões ambíguos, sobreposições, pastas críticas e destinos que se cruzem com a instalação. Use uma pasta específica, sem arquivos pessoais. Pastas personalizadas podem conter dados importantes mesmo quando passam pelas validações.
- Ignora programas associados em execução, links simbólicos, junctions, outros reparse points e arquivos com múltiplos links físicos. Falhas de acesso ou de verificação podem reduzir o inventário.
- Confere novamente os processos e a identidade dos arquivos antes da remoção. Mudanças simultâneas no sistema ainda podem afetar os resultados. Arquivos bloqueados podem permanecer.
- As operações 1 a 3 criam automaticamente `logs/cleanup_DATA_HORA.log` e `logs/history_DATA_HORA.log` com milissegundos e sufixo em colisões. Incluem cancelamentos e erros de configuração. Sem logs iniciais, a operação é bloqueada. Um histórico sem resumo pode indicar interrupção.
- O espaço liberado é uma estimativa baseada no tamanho lógico. Os logs contêm caminhos locais e permanecem no computador.

## Desenvolvimento

O arquivo rust-toolchain.toml fixa Rust 1.101.0. Na nuvem, ative o ambiente com `source /workspace/cleanup-rust.env`. A compilação cruzada usa MinGW-w64.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets -- -D warnings
cargo test --locked --target x86_64-pc-windows-gnu --no-run
cargo build --locked --release --target x86_64-pc-windows-gnu
```

O executável fica em `target/x86_64-pc-windows-gnu/release/CleanUp.exe`. Copie a pasta config com apenas folders.txt para a distribuição. O modo --no-run apenas compila os testes. Rode cargo test --locked em Windows x64 para testar as APIs nativas. O teste de junction usa mklink em uma pasta temporária.

A referência PowerShell, o BAT, o README e a configuração anteriores estão em `legacy/2.3.1/`. Licença MIT.
