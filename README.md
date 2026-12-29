# CleanUp 3.2.0

Utilitário portátil para Windows 10 e 11 x64 em português brasileiro. **Em validação.** A compilação cruzada foi concluída. Ainda faltam testes nativos em Windows, inclusive NTFS, bloqueios, DPI, transparência e drivers. Até lá, use apenas uma máquina de testes com dados fictícios.

## Primeira execução

Extraia o ZIP inteiro para uma pasta local gravável fora dos destinos de limpeza. Abra **CleanUp.exe** como usuário comum. A limpeza de caches é manual, sem agendamento ou elevação automática. O programa cria a configuração oficial se ausente e a pasta de logs quando uma operação precisa dela.

A interface usa egui/eframe e OpenGL via glow. Requer driver gráfico compatível. As importações diretas do executável são DLLs do Windows. Não requer Rust, PowerShell, BAT, WebView2 ou .NET. Para abrir relatórios e pastas utiliza o Bloco de Notas e o Explorador do Windows.

## Uso da versão 3.2

- **Visão geral** mostra armazenamento, a última simulação e estatísticas baseadas nos registros disponíveis. O espaço recuperável pode mudar depois da análise.
- **Limpeza** oferece simulação e limpeza nos modos normal e avançado. Somente o avançado inclui CrashDumps. A política NVIDIA permanece inalterada. Durante o inventário o total é desconhecido. Acompanhe o destino atual, os contadores e o resultado final.
- **Gerenciar caminhos** permite pesquisar, validar, selecionar ou desativar destinos. Restaurar a seleção ativa os oficiais e desativa os personalizados.
- **Configurações** reúne Geral, Aparência, Limpeza, Notificações, Histórico, Segurança e Atualizações. **Sobre** abre a documentação local.
- O botão de navegação alterna a largura da barra lateral. A barra de título personalizada permite arrastar, maximizar por duplo clique, minimizar e fechar. O suporte a Snap e à acessibilidade precisa de verificação nativa.

## Preferências e privacidade

A aparência pode seguir o sistema ou usar tema claro ou escuro. O fundo sólido é a alternativa quando Acrylic ou Mica não está disponível. O Windows controla o desfoque. Cor, escala e animações são ajustáveis. A opção de arquivos ocultos acrescenta nomes ao log detalhado sem mudar o inventário.

Em Geral, o início com Windows grava a entrada CleanUpPortable em HKCU na chave Run do usuário. Desative antes de mover o executável. A bandeja e a inicialização são opcionais e vêm desativadas. Use Encerrar no menu da bandeja para sair. Iniciar o aplicativo nunca inicia a limpeza de caches. Apenas uma instância é a preferência inicial.

A consulta de atualizações usa a API pública do GitHub, sob demanda ou ao abrir se habilitada. Consulta até 100 publicações e permite incluir pré-lançamentos. O GitHub recebe metadados normais de conexão, como o endereço IP. Sem telemetria, envio de logs, download ou instalação automática.

## Histórico e retenção

Cada operação cria um par em `logs/` com o mesmo identificador de data e hora e sufixo em caso de colisão. Em **Configurações → Histórico**, pesquise por nome ou abra o calendário, clique no mês para escolher outro e filtre por ano, mês ou dia. Abra o nome para ler, copiar ou exportar. Os arquivos podem conter caminhos pessoais.

A retenção vem desligada. Se confirmada, verifica pares ao abrir e periodicamente a cada seis horas enquanto o aplicativo estiver em execução e livre. O corte usa a data local menos a quantidade de dias, semanas ou meses civis. Um mês antes de 31 de março é o último dia de fevereiro. O dia do corte é preservado. A remoção manual de antigos ou de todos os pares exige prévia e confirmação e independe dos filtros. Pares incompletos, links e conteúdo não reconhecido são preservados. A exclusão dos dois arquivos não é atômica. Confira falhas parciais. O painel reflete somente os registros disponíveis.

Extraia em uma pasta de testes separada. Guarde uma cópia de config e logs antes de migrar. Os campos anteriores de preferências são lidos com padrões para os novos campos. Para voltar à 3.1, use a cópia anterior e o executável correspondente.

## Segurança

**Excluir é permanente, inclusive nas subpastas.** Simule primeiro. Feche os programas associados. Revise o inventário no diálogo, autorize cada personalizado individualmente e confirme a exclusão. Cancelar é a opção inicial. A autorização vale apenas para aquela operação. Não há exclusão de diretórios. Cancelar interrompe novas exclusões assim que possível. Não recupera arquivos já removidos. Espere o resumo antes de fechar.

O inventário verifica ancestrais, links, junctions, identidade e volume. A remoção usa o mesmo handle validado e confere os processos novamente. Falhas de acesso, arquivos em uso e alterações concorrentes podem impedir operações. As verificações reduzem riscos sem tornar o sistema de arquivos imutável. Sem o par inicial de logs a operação é bloqueada. O espaço liberado é estimado pelo tamanho lógico dos arquivos excluídos.

## Caminhos personalizados

Em Gerenciar caminhos, escolha Adicionar. Selecione uma pasta de cache específica em unidade local fixa. Informe nome, processos sem .exe separados por ponto e vírgula e modo. O padrão é avançado. Confira a prévia com subpastas e confirme uma vez. Os processos são opcionais. Renomear dispensa confirmação. Remover apaga somente o cadastro. Nunca cadastre uma pasta com documentos ou arquivos pessoais.

O formato UTF-8 é Nome|Caminho|Processos|Avancado. Mantenha intacto config/folders.txt. A lista oficial é comparada com a referência incorporada. Caminhos sobrepostos, raízes, diretórios protegidos e caminhos ambíguos são bloqueados. Configurações inválidas podem exigir correção manual com o programa fechado. Não execute duas instâncias para editar simultaneamente.

Os cadastros, preferências e seleção ficam em config/custom_folders.txt, config/settings.json e config/selection.json. Não distribua esses arquivos.

## Desenvolvimento e testes

Use Rust 1.101.0 com o alvo x86_64-pc-windows-gnu e MinGW-w64, incluindo windres, além de CMake e ferramentas C para as dependências TLS. Na nuvem, execute primeiro `source /workspace/cleanup-rust.env`.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo clippy --locked --workspace --target x86_64-pc-windows-gnu --all-targets -- -D warnings
cargo test --locked --target x86_64-pc-windows-gnu --no-run
cargo build --locked --release --target x86_64-pc-windows-gnu
```

O binário sai em target/x86_64-pc-windows-gnu/release/CleanUp.exe. O modo --no-run apenas compila. Em Windows use cargo test --locked --target x86_64-pc-windows-gnu com GNU instalado. Os testes de exclusão usam apenas arquivos fictícios em pastas temporárias. O teste de junction usa mklink. No Linux a janela serve para revisar o layout e as operações nativas ficam indisponíveis.

O código-fonte preserva legacy/2.3.1 e o repositório mantém dist/3.0.0-windows-x64 como referência histórica. Licença MIT.
