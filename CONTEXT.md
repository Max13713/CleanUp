# Decisões da migração

## Experimento isolado de IA

A branch experimental/ai-lab parte de b3fed65. O pacote lab usa seu próprio Cargo.lock e não chama o motor. Use somente os pesos com hash conferido e mantenha relatórios, binários e modelos fora do Git. Valide inferência e uso de GPU em hardware compatível antes de qualquer integração.

A referência é o commit 6086000, tag local v2.3.1. O responsável relatou validação de simulação e limpeza normal no Windows para essa versão. Isso não valida o código novo.

A configuração original é comparada em tempo de execução com as linhas ativas da cópia legada incorporada no binário. A lista de caminhos avulsa é apenas histórica. Os cadastros flexíveis ficam separados, são avançados por padrão e exigem confirmação individual na limpeza.

O módulo windows concentra APIs via windows-sys. O inventário conserva tamanho, volume, identidade e última gravação. A remoção reabre o arquivo sem seguir reparse points, mantém diretórios ancestrais abertos sem compartilhar exclusão e usa o handle conferido. As verificações reduzem condições de corrida, sem garantir uma transação atômica entre a enumeração dos processos e a exclusão.

O console usa crossterm e uma barra própria. A lógica usa std::io::Result. tempfile também suporta a substituição do cadastro por um arquivo temporário no mesmo diretório. A exclusão Unix só é compilada para testes unitários.

Próxima validação em Windows x64 isolado: executar cargo test --locked, comparar menu, cores e simulação com a 2.3.1 e verificar junções, processos, bloqueios e arquivos substituídos. Não usar dados pessoais.

## Organização do repositório

O projeto Cargo fica na raiz, com `src/`, `tests/` e `config/`. A referência 2.3.1 fica em `legacy/2.3.1/`, e a distribuição Windows x64 3.0.0 previamente versionada fica em `dist/3.0.0-windows-x64/`. A reorganização não altera a lógica nem a versão do programa. O planejamento da interface gráfica está em `docs/ROADMAP.md`.

## 3.1.0-beta.1

A branch develop/3.1 integra a base Rust local e a organização da main em cabb45e. src/engine.rs concentra a autorização, seleção, inventário e cancelamento. src/gui/ contém os componentes e páginas. src/services.rs lê históricos, configurações e unidades. Os trabalhos usam canais e sinal atômico. Durante o inventário o total individual é desconhecido, por isso a interface exibe atividade e contagem. Durante a exclusão o total vem do inventário.

A distribuição GNU usa eframe/glow, gráficos desenhados no egui, rfd, window-vibrancy e ícone incorporado por windres. O desfoque nativo não expõe ajuste contínuo. As métricas históricas vêm dos resumos de texto existentes. Não há telemetria.

Validado em Linux com testes automatizados, compilação cruzada e inspeção visual da janela. A validação nativa em Windows 10 e 11 segue pendente. Não promover para estável antes dos testes nativos.

## 3.2.0 em validação

A branch develop/3.2 parte de f9dc7d4 em develop/3.1. Mantivemos egui/eframe e o motor Rust, com mensagens para revisão, progresso e resultados. O canal de autorização pertence à operação. Cada personalizado precisa de aceite no mesmo diálogo. As confirmações textuais foram substituídas na interface gráfica.

O ícone vem do original fornecido pelo responsável. Os materiais nativos dependem da composição do Windows e usam fundo sólido como alternativa. Histórico fica em Configurações. A retenção opcional trata somente pares completos, revalidados por identidade e bloqueados antes da remoção. Meses seguem o calendário local. Não há serviço de limpeza.

A verificação de versões consulta o GitHub com consentimento e não executa downloads de instaladores. Os testes locais e a compilação cruzada não substituem a validação nativa de NTFS, bandeja, inicialização, DPI e transparência.

## 3.3.0 em validação

Base fdbdaf3 em develop/3.2. Mantivemos o motor Rust, eframe e glow. A 3.2 desenhava preenchimento com opacidade sobre a base e aplicava tintura ou Mica. A 3.3 usa clear transparente, base sem preenchimento no vidro e verifica o retorno de DwmSetWindowAttribute com DWMSBT_TRANSIENTWINDOW. O efeito depende da composição do Windows. A API não oferece raio variável. DirectComposition com renderização própria exigiria novo backend e validação de mistura alfa, foco, DPI e desempenho. Não simulamos vidro com imagens.

A Lixeira usa SHQueryRecycleBinW e SHEmptyRecycleBinW em C: sob o usuário atual. As consultas são agregadas e não garantem identidade individual. Manter desligada durante testes nativos. Caminhos e Histórico compartilham filtros temporários e mantêm dados independentes da central da sessão. O formato anterior de seleção e os pares de logs continuam válidos. O README registra a conversão de escala e material.

## 3.3.1 em validação

Base develop/3.3 em 883485e. O fluxo cria os logs, valida os destinos e a seleção persistida, só então consulta a Lixeira no modo avançado. A versão 3.3.0 construía o nome de selection.json com separadores mistos. A comparação textual com o caminho final do Windows rejeita a diferença. A correção está na montagem do caminho. Não normalizar caminhos externos nem relaxar a comparação de identidade.

O teste portátil reproduz a divergência textual. A verificação por handle sobre arquivo temporário está condicionada a Windows e ainda precisa ser executada nesse sistema. Os logs anteriores eram insuficientes para determinar o caminho exato da interrupção. O motor permite substituir as operações de consulta e esvaziamento por funções fictícias nos testes. Não chamar a Lixeira real na suíte.

Raios em src/gui/theme.rs usam unidades lógicas de 8, 12, 16 e 20, com chaves arredondadas pela altura. Permanecem o efeito DWM e os limites da 3.3.0.
