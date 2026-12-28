# CleanUp 2.3.1

Limpador manual de arquivos temporários e caches do Windows.

## Estrutura

- `CleanUp.bat`: inicializador.
- `CleanUp.ps1`: programa PowerShell (salvar em UTF-8 com BOM).
- `config/folders.txt`: configuração existente, que deve ser preservada.
- `logs/cleanup_DATA_HORA.log`: detalhes da operação.
- `logs/history_DATA_HORA.log`: resumo da mesma operação.

## Logs por execução (2.3.1)

Ao selecionar 1, 2 ou 3 no menu, o CleanUp abre um par novo de arquivos.
Exemplo:

```text
logs/
  cleanup_2026-12-28_18-40-02-123.log
  history_2026-12-28_18-40-02-123.log
```

Os dois nomes usam a mesma data, hora e milissegundos. Se houver colisão,
é acrescentado um número; nenhum arquivo existente é sobrescrito. Os logs
antigos continuam intactos. Abrir o menu e escolher 0 não gera logs.
A configuração inválida e o cancelamento também são registrados.

O relatório detalhado registra eventos INFO, WARN e ERROR, resultados por
alvo, arquivos excluídos e erros. O histórico contém início, fim, duração,
modo, status, totais, pastas ausentes e ignoradas, links e falhas. Os tamanhos
são apresentados em B, KiB, MiB ou GiB e também em bytes exatos.
O espaço excluído é estimado, não medido diretamente no disco.
O histórico começa com um registro de início; se não houver resumo final,
a execução pode ter sido interrompida. Não há exclusão automática de logs.

O formato do menu e a lista de destinos autorizados foram mantidos.
O BAT respeita a política de execução vigente do Windows, sem forçá-la.


## Configuração

Cada linha usa `Nome|Caminho|Processos|Avancado`. Linhas vazias e linhas iniciadas por `#` são ignoradas.

Exemplos (não duplique entradas existentes):

```text
Discord Cache|%APPDATA%\discord\Cache|Discord|false
Steam HTML Cache|%LOCALAPPDATA%\Steam\htmlcache|steam;steamwebhelper|false
CrashDumps|%LOCALAPPDATA%\CrashDumps||true
```

Use nomes de processos sem `.exe`, separados por ponto e vírgula. Deixe o campo vazio se não houver processo associado. `false` inclui o alvo na simulação normal e nas duas limpezas; `true` inclui somente na avançada. Variáveis de ambiente são expandidas pelo Windows.

Novos caminhos devem estar dentro das raízes autorizadas em `Get-AllowedRoots`. Uma nova raiz exige revisão cuidadosa do código e da configuração. Não use pastas de documentos, perfis inteiros ou raízes de discos. Não use caminhos de rede, curingas, segmentos `..`, caminhos sobrepostos ou duplicados. Configuração inválida bloqueia a limpeza.

## Uso

1. Simulação: não exclui arquivos; analisa alvos normais.
2. Limpeza normal: analisa e solicita confirmação `SIM`.
3. Limpeza avançada: inclui alvos avançados, como CrashDumps.
0. Sair.

Feche os programas associados e jogos antes de limpar. Não desative proteções do Windows. Teste primeiro a simulação e confira os logs. Não execute limpeza real antes de validar o programa no Windows.

## Limitações

A exclusão é permanente. O tamanho liberado é estimado pelo tamanho lógico dos arquivos. Links e caminhos não verificáveis são ignorados; verificações não eliminam completamente condições de corrida entre validação e exclusão. Pastas não são removidas. O histórico não garante registro de interrupções inesperadas. CrashDumps podem ser úteis para diagnóstico. Não há agendamento.

Esta revisão não foi executada no Windows; mantenha uma cópia da versão anterior.
