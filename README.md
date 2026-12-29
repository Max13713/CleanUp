# CleanUp 3.1.0-beta.1

Utilitário portátil para Windows 10 e 11 x64 em português brasileiro. **Em validação.** A compilação cruzada foi concluída. Ainda faltam testes nativos em Windows, inclusive NTFS, bloqueios, DPI, transparência e drivers. Até lá, use apenas uma máquina de testes com dados fictícios.

## Primeira execução

Extraia o ZIP inteiro para uma pasta local gravável fora dos destinos de limpeza. Abra **CleanUp.exe** como usuário comum. Não há agendamento, elevação automática nem limpeza ao iniciar ou sair. O programa cria a configuração oficial se ausente e a pasta de logs quando uma operação precisa dela.

A interface usa egui/eframe e OpenGL via glow. Requer driver gráfico compatível. As importações diretas do executável são DLLs do Windows. Não requer Rust, PowerShell, BAT, WebView2 ou .NET. Para abrir relatórios e pastas utiliza o Bloco de Notas e o Explorador do Windows.

## Da versão 3.0 para a 3.1

O console deu lugar à janela gráfica. Foram acrescentados simulação avançada, seleção individual, cancelamento, gráficos e preferências locais. Para migrar, com o aplicativo fechado, copie os logs anteriores para logs/ e os cadastros para config/custom_folders.txt. Preserve uma cópia de segurança. Não transporte executáveis antigos para a nova pasta.

- **Visão geral** mostra unidades fixas locais, espaço real, potencial da última simulação concluída e histórico de exclusões. O seletor altera o gráfico da unidade. As análises e totais históricos abrangem todas as unidades. O potencial pode estar desatualizado.
- **Limpeza** oferece simulação e limpeza em modo normal ou avançado. O normal inclui até 15 caminhos oficiais mais os personalizados normais ativos. O avançado inclui também CrashDumps e os demais avançados ativos. As duas simulações preservam os arquivos. Dumps podem ser úteis para diagnóstico.
- **Gerenciar caminhos** permite pesquisar, filtrar e alterar a seleção. Restaurar padrão reativa os 16 oficiais e desativa os personalizados. As definições oficiais permanecem protegidas.
- **Histórico** lê os pares cleanup_DATA_HORA.log e history_DATA_HORA.log da 3.0 e 3.1. Filtre pelo início da data, tipo, status ou texto. Consulte o detalhe ou exporte para um arquivo novo em CSV, TXT ou JSON. Registros sem resumo são incompletos e não entram no total liberado. Logs contêm caminhos pessoais e ficam no computador.
- **Configurações** permite escolher tema automático, claro ou escuro, cor, animações, escala e fundo. Acrylic e Mica dependem do Windows e da composição gráfica. Mica reflete o papel de parede. A intensidade de desfoque é controlada pelo sistema. Ajuste a opacidade do fundo quando disponível. Se o efeito falhar, use o fundo sólido.
- **Sobre** dá acesso à documentação e à licença.

## Segurança

**Excluir é permanente, inclusive nas subpastas.** Simule primeiro. Feche os programas associados. Revise a tabela e digite o caminho expandido de cada destino personalizado solicitado e depois SIM. Não há exclusão de diretórios. Cancelar interrompe novas exclusões assim que possível. Não recupera arquivos já removidos. Espere o resumo antes de fechar.

O inventário verifica ancestrais, links, junctions, identidade e volume. A remoção usa o mesmo handle validado e confere os processos novamente. Falhas de acesso, arquivos em uso e alterações concorrentes podem impedir operações. As verificações reduzem riscos sem tornar o sistema de arquivos imutável. Sem o par inicial de logs a operação é bloqueada. O espaço liberado é estimado pelo tamanho lógico dos arquivos excluídos.

## Caminhos personalizados

Em Gerenciar caminhos, escolha Adicionar. Selecione uma pasta de cache específica em unidade local fixa. Informe nome, processos sem .exe separados por ponto e vírgula e modo. O padrão é avançado. Analise a prévia, digite CADASTRAR e SIM e salve. Remover apaga somente o cadastro. Nunca cadastre uma pasta com documentos ou arquivos pessoais.

O formato UTF-8 é Nome|Caminho|Processos|Avancado. Mantenha intacto config/folders.txt. A lista oficial é comparada com a referência incorporada. Caminhos sobrepostos, raízes, diretórios protegidos e caminhos ambíguos são bloqueados. Configurações inválidas podem exigir correção manual com o programa fechado. Não execute duas instâncias para editar simultaneamente.

Os cadastros, preferências e seleção ficam em config/custom_folders.txt, config/settings.json e config/selection.json. Não distribua esses arquivos.

## Desenvolvimento e testes

Use Rust 1.101.0 com o alvo x86_64-pc-windows-gnu e MinGW-w64, incluindo windres. Na nuvem, execute primeiro `source /workspace/cleanup-rust.env`.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets -- -D warnings
cargo test --locked --target x86_64-pc-windows-gnu --no-run
cargo build --locked --release --target x86_64-pc-windows-gnu
```

O binário sai em target/x86_64-pc-windows-gnu/release/CleanUp.exe. O modo --no-run apenas compila. Em Windows use cargo test --locked --target x86_64-pc-windows-gnu com GNU instalado. Os testes de exclusão usam apenas arquivos fictícios em pastas temporárias. O teste de junction usa mklink. No Linux a janela serve para revisar o layout e as operações nativas ficam indisponíveis.

O código-fonte preserva legacy/2.3.1 e o repositório mantém dist/3.0.0-windows-x64 como referência histórica. Licença MIT.
