# CleanUp
- Trabalhe no checkout existente, em uma branch de desenvolvimento. Preserve o histórico e a referência imutável em legacy/2.3.1.
- Mantenha os 16 destinos oficiais e as associações de processos. Exija autorização do responsável para mudar a lista. CrashDumps é exclusivo do modo avançado.
- A execução é manual. Mantenha a revisão e a autorização explícita por operação, a validação por handle, o bloqueio de links e a preservação de diretórios. Em caso de dúvida, preserve o arquivo.
- Use apenas dados fictícios em pastas temporárias isoladas nos testes. Nunca teste exclusões em caches reais. Não versione logs ou cadastros pessoais.
- Atualize README.md, CONTEXT.md e CHANGELOG.md conforme as mudanças. Rode as verificações do README, distinguindo compilação cruzada de testes executados no Windows.

## Git e distribuição
- Desenvolva em branch separada, com commits pequenos por etapa funcional após os testes pertinentes.
- Use Conventional Commits. Registre resultados e limitações da validação; compilação cruzada não equivale a testes nativos no Windows.
- Preserve arquivos históricos e não reescreva o histórico. Não faça merge na main nem publique releases sem autorização do responsável.
- Não versione logs, configurações pessoais, executáveis novos ou artefatos de compilação. Mantenha a distribuição 3.0.0 histórica intacta.

## Interface 3.2
- Mantenha a interface em português brasileiro e o motor separado do egui. Exclusões passam pelo motor, com revisão e confirmação individual de personalizados no mesmo modal, sem digitação.
- Preserve os formatos de log 3.0 e os 16 destinos. Não inclua dados pessoais nos pacotes. Teste cancelamento e simulação avançada em isolamento.
- Verifique o subsistema Windows GUI e a presença do ícone. Classifique a versão como em validação até concluir os testes nativos.
- Na GUI, use uma revisão por inventário sem exigir SIM, CADASTRAR ou redigitação de caminhos. Não reutilize autorizações.
- Preserve retenção, início com Windows, bandeja e consultas automáticas como opções desativadas de fábrica. Teste pares incompletos, bloqueados, links e limites de calendário em diretórios temporários.
- Registre capturas separadamente dos fontes. Valide temas, controles, bandeja, DPI e comportamento de fechamento em Windows antes de classificar a versão como estável.

## Continuidade da 3.3
- Preserve a Lixeira como fluxo separado em src/bin_scope.rs, desligado ao abrir e exclusivo do modo avançado. Use apenas mocks nos testes. Nunca enumere ou apague diretamente a pasta protegida.
- A seleção, o escopo e o inventário devem ser revalidados. Filtros em Configurações não mudam a seleção. A central de avisos não remove registros.
- Preserve a composição nativa sem capturar tela. Não exponha ajuste de desfoque sem comprovar o efeito. Confira os comandos do README e mantenha as referências privadas fora do Git.
