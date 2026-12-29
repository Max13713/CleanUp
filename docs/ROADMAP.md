# Roadmap do CleanUp

## 3.0.0 — validação pendente

- [ ] Validar menu, simulação, cores e logs no Windows x64.
- [ ] Conferir testes nativos de processos, arquivos bloqueados e junctions.
- [ ] Validar exclusões apenas em pastas temporárias isoladas com arquivos fictícios.

## 3.1.0 — interface gráfica (planejada)

- [ ] Avaliar framework gráfico Rust e distribuição portátil para Windows x64.
- [ ] Interface moderna e minimalista, em português brasileiro, com barra lateral e ícones.
- [ ] Dashboard com armazenamento, gráficos e histórico real.
- [ ] Simulação normal e avançada, progresso e cancelamento seguro.
- [ ] Tabela de caminhos com ativação/desativação, cadastro e edição; preservar os 16 destinos oficiais.
- [ ] Histórico visual e arquivos de log individuais.
- [ ] Temas claro e escuro, fundo sólido ou transparente, opacidade e desfoque ajustável quando suportado; fallback funcional.
- [ ] Preservar todas as proteções, confirmações e execução manual.
- [ ] Testar em Windows x64 antes de considerar a versão estável.

## Marcos sugeridos

- `v3.1.0-alpha.1`: interface inicial funcional.
- `v3.1.0-beta.1`: funcionalidades completas, em testes.
- `v3.1.0-rc.1`: candidata a lançamento.
- `v3.1.0`: somente após validação e aprovação do responsável.

Cada etapa funcional deve ter um commit com descrição clara. Não publicar releases nem fazer merge na `main` sem aprovação.
