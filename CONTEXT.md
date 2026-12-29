# Decisões da migração

A referência é o commit 6086000, tag local v2.3.1. O responsável relatou validação de simulação e limpeza normal no Windows para essa versão. Isso não valida o código novo.

A configuração original é comparada em tempo de execução com as linhas ativas da cópia legada incorporada no binário. A lista de caminhos avulsa é apenas histórica. Os cadastros flexíveis ficam separados, são avançados por padrão e exigem confirmação individual na limpeza.

O módulo windows concentra APIs via windows-sys. O inventário conserva tamanho, volume, identidade e última gravação. A remoção reabre o arquivo sem seguir reparse points, mantém diretórios ancestrais abertos sem compartilhar exclusão e usa o handle conferido. As verificações reduzem condições de corrida, sem garantir uma transação atômica entre a enumeração dos processos e a exclusão.

O console usa crossterm e uma barra própria. A lógica usa std::io::Result. tempfile também suporta a substituição do cadastro por um arquivo temporário no mesmo diretório. A exclusão Unix só é compilada para testes unitários.

Próxima validação em Windows x64 isolado: executar cargo test --locked, comparar menu, cores e simulação com a 2.3.1 e verificar junções, processos, bloqueios e arquivos substituídos. Não usar dados pessoais.

## Organização do repositório

O projeto Cargo fica na raiz, com `src/`, `tests/` e `config/`. A referência 2.3.1 fica em `legacy/2.3.1/`, e a distribuição Windows x64 3.0.0 previamente versionada fica em `dist/3.0.0-windows-x64/`. A reorganização não altera a lógica nem a versão do programa. O planejamento da interface gráfica está em `docs/ROADMAP.md`.
