# ============================================================
# CleanUp 2.3.1
# Limpador manual de arquivos temporários e caches do Windows
# Compatibilidade: Windows PowerShell 5.1 e PowerShell 7+
# ============================================================

$ErrorActionPreference = 'Stop'

# ------------------------------------------------------------
# CONFIGURAÇÃO UTF-8
# ------------------------------------------------------------

try {
    [Console]::InputEncoding = New-Object System.Text.UTF8Encoding $false
    [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
    $OutputEncoding = New-Object System.Text.UTF8Encoding $false
}
catch {
    # Continua caso o terminal não permita alterar a codificação.
}

$Version = '2.3.1'
$Root = $PSScriptRoot
$LogDir = Join-Path $Root 'logs'
$LogFile = $null
$HistoryFile = $null
$RunId = $null
$RunStart = $null
$RunClock = $null
$ConfigFile = Join-Path $Root 'config\folders.txt'


# ------------------------------------------------------------
# FUNÇÕES GERAIS
# ------------------------------------------------------------

function Write-Log {
    param(
        [string]$Message,
        [string]$Level = 'INFO'
    )

    $line = '{0} [{1}] {2}' -f (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'), $Level, $Message
    Add-Content -LiteralPath $LogFile -Value $line -Encoding UTF8
}

function Initialize-RunLogs {
    $script:RunStart = Get-Date
    $script:RunClock = [Diagnostics.Stopwatch]::StartNew()
    New-Item -ItemType Directory -Path $LogDir -Force | Out-Null

    # A data e a hora são compartilhadas pelo par; o sufixo identifica colisões.
    $stamp = $RunStart.ToString('yyyy-MM-dd_HH-mm-ss-fff')
    $script:RunId = $stamp
    $suffix = 0

    while ($true) {
        $script:LogFile = Join-Path $LogDir ("cleanup_{0}.log" -f $RunId)
        $script:HistoryFile = Join-Path $LogDir ("history_{0}.log" -f $RunId)
        if ((Test-Path -LiteralPath $LogFile) -or (Test-Path -LiteralPath $HistoryFile)) {
            $suffix++
            $script:RunId = '{0}_{1:D3}' -f $stamp, $suffix
            continue
        }

        # CreateNew impede sobrescrita inclusive em execuções simultâneas.
        try {
            $handle = [IO.File]::Open($LogFile, [IO.FileMode]::CreateNew)
            $handle.Dispose()
        }
        catch [IO.IOException] {
            if (Test-Path -LiteralPath $LogFile) {
                $suffix++
                $script:RunId = '{0}_{1:D3}' -f $stamp, $suffix
                continue
            }
            throw
        }
        $handle = [IO.File]::Open($HistoryFile, [IO.FileMode]::CreateNew)
        $handle.Dispose()
        break
    }

    $header = @(
        '============================================================'
        "CLEANUP $Version"
        "Execução: $RunId"
        "Início: $($RunStart.ToString('dd/MM/yyyy HH:mm:ss'))"
        "Modo: $mode"
        '============================================================'
    )
    Add-Content -LiteralPath $LogFile -Value $header -Encoding UTF8
    Add-Content -LiteralPath $HistoryFile -Value ($header + 'Estado inicial: operação iniciada (aguarde o resumo final).') -Encoding UTF8
}

function Format-LogSize {
    param([long]$Bytes)
    if ($Bytes -ge 1GB) { $display = '{0:N2} GiB' -f ($Bytes / 1GB) }
    elseif ($Bytes -ge 1MB) { $display = '{0:N2} MiB' -f ($Bytes / 1MB) }
    elseif ($Bytes -ge 1KB) { $display = '{0:N2} KiB' -f ($Bytes / 1KB) }
    else { $display = "$Bytes B" }
    return "$display ($Bytes bytes)"
}

function Write-History {
    param(
        [string]$Status,
        [long]$Deleted = 0,
        [long]$Bytes = 0,
        [int]$Failures = 0,
        [switch]$Incomplete
    )

    $duration = $RunClock.Elapsed.ToString('hh\:mm\:ss\.fff')
    $summary = @(
        ''
        '===================== RESUMO FINAL ========================='
        "Status: $Status"
        "Fim: $(Get-Date -Format 'dd/MM/yyyy HH:mm:ss')"
        "Duração: $duration"
        "Arquivos encontrados: $grandFiles"
        "Espaço analisado: $(Format-LogSize $grandBytes)"
        "Arquivos excluídos: $Deleted"
        "Espaço excluído estimado: $(Format-LogSize $Bytes)"
        "Pastas ignoradas: $ignored"
        "Pastas ausentes: $missing"
        "Links ignorados: $grandLinks"
        "Falhas: $Failures"
    )
    if ($Incomplete) {
        $summary += 'ATENÇÃO: totais parciais; podem não incluir a operação interrompida.'
    }
    $summary += '============================================================'
    Add-Content -LiteralPath $LogFile -Value $summary -Encoding UTF8
    Add-Content -LiteralPath $HistoryFile -Value $summary -Encoding UTF8
    Write-Host "Log: $LogFile" -ForegroundColor DarkGray
    Write-Host "Histórico: $HistoryFile" -ForegroundColor DarkGray
}

function Format-Size {
    param([long]$Bytes)

    if ($Bytes -ge 1GB) {
        return ('{0:N2} GB' -f ($Bytes / 1GB))
    }

    if ($Bytes -ge 1MB) {
        return ('{0:N2} MB' -f ($Bytes / 1MB))
    }

    if ($Bytes -ge 1KB) {
        return ('{0:N2} KB' -f ($Bytes / 1KB))
    }

    return "$Bytes bytes"
}

function Write-Separator {
    Write-Host "========================================" -ForegroundColor Cyan
}

# ------------------------------------------------------------
# VALIDAÇÃO DE CAMINHOS
# ------------------------------------------------------------

function Test-IsInsideRoot {
    param(
        [string]$Path,
        [string]$Base
    )

    try {
        $fullPath = [IO.Path]::GetFullPath($Path).TrimEnd('\')
        $fullBase = [IO.Path]::GetFullPath($Base).TrimEnd('\')

        if ([string]::Equals(
            $fullPath,
            $fullBase,
            [StringComparison]::OrdinalIgnoreCase
        )) {
            return $true
        }

        return $fullPath.StartsWith(
            ($fullBase + '\'),
            [StringComparison]::OrdinalIgnoreCase
        )
    }
    catch {
        return $false
    }
}

function Test-ReparsePoint {
    param([string]$Path)

    # Falha ao consultar o caminho deve ser tratada como insegura.
    try {
        $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop

        return (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0)
    }
    catch {
        return $true
    }
}

function Test-PathChainSafe {
    param([string]$Path)

    # Verifica o item e todos os diretórios ancestrais.
    # Se algum item não puder ser consultado, bloqueia por precaução.
    try {
        $currentPath = [IO.Path]::GetFullPath($Path)

        while (-not [string]::IsNullOrWhiteSpace($currentPath)) {
            $item = Get-Item -LiteralPath $currentPath -Force -ErrorAction Stop

            if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
                return $false
            }

            $parent = Split-Path -Path $currentPath -Parent

            if ([string]::IsNullOrWhiteSpace($parent) -or
                [string]::Equals($parent, $currentPath, [StringComparison]::OrdinalIgnoreCase)) {
                break
            }

            $currentPath = $parent
        }

        return $true
    }
    catch {
        return $false
    }
}

function Test-ProcessRunning {
    param([string[]]$Names)

    foreach ($name in $Names) {
        if ([string]::IsNullOrWhiteSpace($name)) {
            continue
        }

        if (Get-Process -Name $name -ErrorAction SilentlyContinue) {
            return $true
        }
    }

    return $false
}

# ------------------------------------------------------------
# PASTAS AUTORIZADAS
# ------------------------------------------------------------

function Get-AllowedRoots {
    return @(
        (Join-Path $env:windir 'Temp')
        (Join-Path $env:LOCALAPPDATA 'Temp')

        (Join-Path $env:APPDATA 'discord\Cache')
        (Join-Path $env:APPDATA 'discord\Code Cache')
        (Join-Path $env:APPDATA 'discord\GPUCache')

        (Join-Path $env:LOCALAPPDATA 'NVIDIA\DXCache')

        (Join-Path $env:LOCALAPPDATA 'Google\Chrome\User Data\Default\Code Cache')
        (Join-Path $env:LOCALAPPDATA 'Google\Chrome\User Data\Default\Cache')
        (Join-Path $env:LOCALAPPDATA 'Google\Chrome\User Data\Default\GPUCache')
        (Join-Path $env:LOCALAPPDATA 'Google\Chrome\User Data\Default\DawnGraphiteCache')
        (Join-Path $env:LOCALAPPDATA 'Google\Chrome\User Data\ShaderCache')

        (Join-Path $env:LOCALAPPDATA 'D3DSCache')
        (Join-Path $env:LOCALAPPDATA 'Microsoft\Windows\INetCache')
        (Join-Path $env:APPDATA 'Code\Cache')
        (Join-Path $env:LOCALAPPDATA 'Steam\htmlcache')
        (Join-Path $env:LOCALAPPDATA 'CrashDumps')
    )
}

# ------------------------------------------------------------
# CARREGAMENTO DA CONFIGURAÇÃO
# ------------------------------------------------------------

function Import-Targets {
    $targets = New-Object System.Collections.Generic.List[object]
    $errors = New-Object System.Collections.Generic.List[string]

    if (-not (Test-Path -LiteralPath $ConfigFile -PathType Leaf)) {
        $errors.Add("Arquivo de configuração não encontrado: $ConfigFile")

        return [pscustomobject]@{
            Targets = @()
            Errors = $errors.ToArray()
            Valid = $false
        }
    }

    try {
        $lines = @(Get-Content -LiteralPath $ConfigFile -Encoding UTF8)
    }
    catch {
        $errors.Add("Não foi possível ler folders.txt: $($_.Exception.Message)")

        return [pscustomobject]@{
            Targets = @()
            Errors = $errors.ToArray()
            Valid = $false
        }
    }

    $allowedRoots = @(Get-AllowedRoots)
    $namesSeen = @{}
    $pathsSeen = @{}

    for ($i = 0; $i -lt $lines.Count; $i++) {
        $lineNumber = $i + 1
        $line = $lines[$i].Trim()

        if ([string]::IsNullOrWhiteSpace($line)) {
            continue
        }

        if ($line.StartsWith('#')) {
            continue
        }

        $parts = $line.Split('|')

        if ($parts.Count -ne 4) {
            $errors.Add("Linha ${lineNumber}: são necessários exatamente quatro campos.")
            continue
        }

        $name = $parts[0].Trim()
        $rawPath = $parts[1].Trim()
        $rawProcesses = $parts[2].Trim()
        $rawAdvanced = $parts[3].Trim().ToLowerInvariant()

        if ([string]::IsNullOrWhiteSpace($name)) {
            $errors.Add("Linha ${lineNumber}: nome vazio.")
            continue
        }

        if ([string]::IsNullOrWhiteSpace($rawPath)) {
            $errors.Add("Linha ${lineNumber}: caminho vazio.")
            continue
        }

        if ($rawAdvanced -notin @('true', 'false')) {
            $errors.Add("Linha ${lineNumber}: o campo Avancado deve ser true ou false.")
            continue
        }

        if ($rawPath -match '[*?]') {
            $errors.Add("Linha ${lineNumber}: curingas não são permitidos no caminho.")
            continue
        }

        if ($rawPath -match '(^|[\\/])\.\.([\\/]|$)') {
            $errors.Add("Linha ${lineNumber}: caminhos com segmentos '..' não são permitidos.")
            continue
        }

        $expandedPath = [Environment]::ExpandEnvironmentVariables($rawPath)

        if ($expandedPath -match '%[^%]+%') {
            $errors.Add("Linha ${lineNumber}: existe uma variável de ambiente não reconhecida.")
            continue
        }

        if ($expandedPath -match '^\\\\') {
            $errors.Add("Linha ${lineNumber}: caminhos de rede UNC não são permitidos.")
            continue
        }

        if (-not [IO.Path]::IsPathRooted($expandedPath)) {
            $errors.Add("Linha ${lineNumber}: o caminho precisa ser absoluto.")
            continue
        }

        try {
            $fullPath = [IO.Path]::GetFullPath($expandedPath).TrimEnd('\')
        }
        catch {
            $errors.Add("Linha ${lineNumber}: caminho inválido.")
            continue
        }

        if ($fullPath -match '^[A-Za-z]:$') {
            $errors.Add("Linha ${lineNumber}: a raiz de uma unidade não pode ser alvo.")
            continue
        }

        $insideAllowedRoot = $false

        foreach ($allowedRoot in $allowedRoots) {
            if (Test-IsInsideRoot -Path $fullPath -Base $allowedRoot) {
                $insideAllowedRoot = $true
                break
            }
        }

        if (-not $insideAllowedRoot) {
            $errors.Add("Linha ${lineNumber}: caminho fora das pastas de cache e temporárias autorizadas.")
            continue
        }

        if ($expandedPath -notmatch '^[A-Za-z]:[\\/]' -or $expandedPath.Substring(2) -match '[:*?]' -or $expandedPath -match '[\\/][^\\/]*[. ]([\\/]|$)') {
            $errors.Add("Linha ${lineNumber}: caminho ambíguo ou inválido.")
            continue
        }
        $overlap = $false
        foreach ($existing in $targets) {
            if ((Test-IsInsideRoot -Path $fullPath -Base $existing.Path) -or (Test-IsInsideRoot -Path $existing.Path -Base $fullPath)) { $overlap = $true; break }
        }
        if ($overlap) {
            $errors.Add("Linha ${lineNumber}: caminho sobreposto a outro alvo.")
            continue
        }
        $nameKey = $name.ToLowerInvariant()
        $pathKey = $fullPath.ToLowerInvariant()

        if ($namesSeen.ContainsKey($nameKey)) {
            $errors.Add("Linha ${lineNumber}: nome duplicado '$name'.")
            continue
        }

        if ($pathsSeen.ContainsKey($pathKey)) {
            $errors.Add("Linha ${lineNumber}: caminho duplicado '$fullPath'.")
            continue
        }

        $processes = @()

        if (-not [string]::IsNullOrWhiteSpace($rawProcesses)) {
            $processes = @(
                $rawProcesses.Split(';') |
                    ForEach-Object { $_.Trim() } |
                    Where-Object { -not [string]::IsNullOrWhiteSpace($_) }
            )

            if ($processes.Count -eq 0) {
                $errors.Add("Linha ${lineNumber}: lista de processos inválida.")
                continue
            }

            $invalidProcess = $false

            foreach ($processName in $processes) {
                if ($processName -notmatch '^[a-zA-Z0-9_.-]+$') {
                    $invalidProcess = $true
                    break
                }
            }

            if ($invalidProcess) {
                $errors.Add("Linha ${lineNumber}: nome de processo inválido.")
                continue
            }
        }

        $namesSeen[$nameKey] = $true
        $pathsSeen[$pathKey] = $true

        $targets.Add([pscustomobject]@{
            Name = $name
            Path = $fullPath
            Processes = $processes
            Advanced = ($rawAdvanced -eq 'true')
        })
    }

    if ($targets.Count -eq 0) {
        $errors.Add('Nenhum alvo válido foi encontrado no arquivo de configuração.')
    }

    return [pscustomobject]@{
        Targets = $targets.ToArray()
        Errors = $errors.ToArray()
        Valid = ($errors.Count -eq 0)
    }
}

# ------------------------------------------------------------
# INVENTÁRIO SEGURO
# ------------------------------------------------------------

function Get-SafeInventory {
    param([string]$Path)

    $files = New-Object System.Collections.Generic.List[object]
    $errors = New-Object System.Collections.Generic.List[string]
    $stack = New-Object System.Collections.Stack
    [int]$links = 0

    $stack.Push($Path)

    while ($stack.Count -gt 0) {
        $current = [string]$stack.Pop()
        Write-Progress -Id 1 -ParentId 0 -Activity 'Inventariando arquivos' -Status "$($files.Count) arquivos encontrados" -CurrentOperation $current -PercentComplete -1

        if (-not (Test-PathChainSafe -Path $current)) {
            $errors.Add(('{0}: caminho ou diretório ancestral não pôde ser validado com segurança.' -f $current))
            continue
        }

        try {
            $children = @(Get-ChildItem -LiteralPath $current -Force -ErrorAction Stop)
        }
        catch {
            $errors.Add(('{0}: {1}' -f $current, $_.Exception.Message))
            continue
        }

        foreach ($item in $children) {
            try {
                if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
                    $links++
                    Write-Log "Ponto de nova análise ignorado: $($item.FullName)" 'WARN'
                    continue
                }

                if ($item.PSIsContainer) {
                    $stack.Push($item.FullName)
                }
                else {
                    $files.Add([pscustomobject]@{
                        Path = $item.FullName
                        Length = [long]$item.Length
                    })
                }
            }
            catch {
                $errors.Add(('{0}: {1}' -f $item.FullName, $_.Exception.Message))
            }
        }
    }

    Write-Progress -Id 1 -Activity "Inventariando arquivos" -Completed
    [long]$bytes = 0

    foreach ($file in $files) {
        $bytes += $file.Length
    }

    return [pscustomobject]@{
        Files = $files.ToArray()
        Errors = $errors.ToArray()
        Bytes = $bytes
        SkippedLinks = $links
    }
}

# ------------------------------------------------------------
# EXCLUSÃO SEGURA
# ------------------------------------------------------------

function Remove-SafeInventory {
    param(
        $Inventory,
        [string]$TargetPath,
        [string]$TargetName,
        [string[]]$Processes
    )

    [int]$deletedFiles = 0
    [int]$failedFiles = 0
    [long]$deletedBytes = 0
    [int]$processed = 0

    $total = [Math]::Max(1, $Inventory.Files.Count)

    foreach ($file in $Inventory.Files) {
        $processed++

        Write-Progress `
            -Activity "CleanUp $Version - Limpando $TargetName" `
            -Status "$processed de $($Inventory.Files.Count) arquivos" `
            -PercentComplete ([int](($processed / $total) * 100))

        try {
            if (Test-ProcessRunning -Names $Processes) {
                throw "Programa associado aberto."
            }
            if (-not (Test-IsInsideRoot -Path $file.Path -Base $TargetPath)) {
                throw 'Arquivo fora da pasta autorizada.'
            }

            if (-not (Test-PathChainSafe -Path $file.Path)) {
                throw 'O arquivo ou algum diretório ancestral não passou na validação de segurança.'
            }

            $current = Get-Item -LiteralPath $file.Path -Force -ErrorAction Stop

            if ($current.PSIsContainer) {
                throw 'O item não é mais um arquivo.'
            }

            if (($current.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
                throw 'O item é um ponto de nova análise.'
            }

            $length = [long]$current.Length

            Remove-Item -LiteralPath $file.Path -Force -ErrorAction Stop

            if (-not (Test-Path -LiteralPath $file.Path)) {
                $deletedFiles++
                $deletedBytes += $length

                Write-Log "Arquivo excluído: $($file.Path) | $(Format-LogSize $length)"
            }
            else {
                $failedFiles++
                Write-Log "Arquivo ainda existe após a tentativa: $($file.Path)" 'WARN'
            }
        }
        catch {
            $failedFiles++
            Write-Log "Falha ao excluir $($file.Path): $($_.Exception.Message)" 'ERROR'
        }
    }

    Write-Progress -Activity "CleanUp $Version - Limpando $TargetName" -Completed

    return [pscustomobject]@{
        DeletedFiles = $deletedFiles
        FailedFiles = $failedFiles
        DeletedBytes = $deletedBytes
    }
}

# ------------------------------------------------------------
# MENU PRINCIPAL
# ------------------------------------------------------------

Clear-Host

Write-Separator
Write-Host "             CleanUp $Version" -ForegroundColor Cyan
Write-Separator
Write-Host "1. Simulação (não exclui nada)"
Write-Host "2. Limpeza normal"
Write-Host "3. Limpeza avançada (inclui CrashDumps)"
Write-Host "0. Sair"
Write-Host ""

$choice = Read-Host 'Escolha uma opção'

if ($choice -notin @('1', '2', '3', '0')) {
    Write-Host 'Opção inválida.' -ForegroundColor Yellow
    exit
}

if ($choice -eq '0') {
    exit
}

$mode = if ($choice -eq '1') {
    'SIMULACAO'
}
elseif ($choice -eq '2') {
    'NORMAL'
}
else {
    'AVANCADA'
}

[int]$grandFiles = 0
[int]$grandErrors = 0
[int]$ignored = 0
[int]$missing = 0
[int]$grandLinks = 0
[long]$grandBytes = 0
[int]$targetIndex = 0
[int]$deletedFilesTotal = 0
[int]$failedTotal = 0
[long]$deletedBytesTotal = 0

try {
    Initialize-RunLogs
}
catch {
    Write-Host "Não foi possível criar os logs. Operação cancelada: $($_.Exception.Message)" -ForegroundColor Red
    Read-Host 'Pressione Enter para sair' | Out-Null
    exit 1
}

try {
    $config = Import-Targets

    # Bloqueia a execução se houver erros na configuração.
    if (-not $config.Valid) {
        Write-Host ""
        Write-Host "ERRO NA CONFIGURAÇÃO - limpeza bloqueada." -ForegroundColor Red

        foreach ($errorMessage in $config.Errors) {
            Write-Host "[CONFIG ERROR] $errorMessage" -ForegroundColor Yellow
            Write-Log $errorMessage 'ERROR'
        }
        $grandErrors = $config.Errors.Count
        Write-History -Status 'Configuração inválida - operação bloqueada' -Failures $grandErrors
        Write-Host "Verifique o arquivo: $ConfigFile"
        Read-Host 'Pressione Enter para sair' | Out-Null
        exit 1
    }

    $Targets = @($config.Targets)

    $selected = @(
        $Targets | Where-Object {
            (-not $_.Advanced) -or ($choice -eq '3')
        }
    )

    Write-Host ""
    Write-Host "Modo: $mode" -ForegroundColor Cyan

    Write-Log "Início | Versão $Version | Modo $mode"
    Write-Log "Alvos carregados da configuração: $($Targets.Count)"

    $results = New-Object System.Collections.Generic.List[object]


    foreach ($target in $selected) {
        $targetIndex++

        Write-Progress `
            -Activity "CleanUp $Version - Analisando pastas" `
            -Status "$targetIndex de $($selected.Count): $($target.Name)" `
            -PercentComplete ([int]((($targetIndex - 1) / $selected.Count) * 100))

        if (-not (Test-Path -LiteralPath $target.Path -PathType Container)) {
            Write-Host "[AUSENTE] $($target.Name)" -ForegroundColor DarkGray
            $missing++
            Write-Log "Pasta inexistente: $($target.Name) | $($target.Path)" 'WARN'
            continue
        }

        if (-not (Test-PathChainSafe -Path $target.Path)) {
            $ignored++

            Write-Host "[IGNORADA - caminho inseguro ou não verificável] $($target.Name)" -ForegroundColor Yellow
            Write-Log "Raiz ou diretório ancestral inseguro/não verificável: $($target.Path)" 'WARN'

            continue
        }

        if (Test-ProcessRunning -Names $target.Processes) {
            $ignored++

            Write-Host "[IGNORADA - programa aberto] $($target.Name)" -ForegroundColor Yellow
            Write-Log "Ignorada - programa aberto: $($target.Name) | Processos associados: $($target.Processes -join ', ') | $($target.Path)" 'WARN'

            $results.Add([pscustomobject]@{
                Name = $target.Name
                Files = 0
                Bytes = 0
                Deleted = 0
                DeletedBytes = 0
                Errors = 0
                Status = 'Programa aberto'
            })

            continue
        }

        Write-Host "[ANALISANDO] $($target.Name)..." -ForegroundColor Gray

        $inventory = Get-SafeInventory -Path $target.Path

        $fileCount = $inventory.Files.Count
        $bytes = [long]$inventory.Bytes

        $grandFiles += $fileCount
        $grandBytes += $bytes
        $grandErrors += $inventory.Errors.Count
        $grandLinks += $inventory.SkippedLinks
        Write-Log "Alvo: $($target.Name) | $($target.Path) | Arquivos: $fileCount | Tamanho: $(Format-LogSize $bytes) | Links ignorados: $($inventory.SkippedLinks) | Falhas de análise: $($inventory.Errors.Count)"

        foreach ($err in $inventory.Errors) {
            Write-Log "Falha de análise: $err" 'ERROR'
        }

        if ($choice -eq '1') {
            Write-Host (
                "[SIMULAÇÃO] {0} | {1} arquivos | {2}" -f
                $target.Name,
                $fileCount,
                (Format-Size $bytes)
            ) -ForegroundColor Cyan

            Write-Log "SIMULAÇÃO: $($target.Name) | Nenhuma exclusão."

            $results.Add([pscustomobject]@{
                Name = $target.Name
                Files = $fileCount
                Bytes = $bytes
                Deleted = 0
                DeletedBytes = 0
                Errors = $inventory.Errors.Count
                Status = 'Simulação'
            })
        }
        else {
            Write-Host (
                "[PRONTO] {0} | {1} arquivos | {2}" -f
                $target.Name,
                $fileCount,
                (Format-Size $bytes)
            ) -ForegroundColor Cyan

            $results.Add([pscustomobject]@{
                Name = $target.Name
                Files = $fileCount
                Bytes = $bytes
                Deleted = 0
                DeletedBytes = 0
                Errors = $inventory.Errors.Count
                Status = 'Aguardando confirmação'
                Inventory = $inventory
                Path = $target.Path
                Processes = $target.Processes
            })
        }
    }

    Write-Progress -Activity "CleanUp $Version - Analisando pastas" -Completed

    # ------------------------------------------------------------
    # RESULTADO DA SIMULAÇÃO
    # ------------------------------------------------------------

    if ($choice -eq '1') {
        Write-Host ""
        Write-Host "SIMULAÇÃO CONCLUÍDA - nenhum arquivo foi excluído." -ForegroundColor Green

        Write-Host "Arquivos encontrados: $grandFiles"
        Write-Host "Tamanho analisado: $(Format-Size $grandBytes)"
        Write-Host "Pastas ignoradas: $ignored | Falhas de análise: $grandErrors"

        $status = if ($grandErrors -gt 0) { "Simulação concluída com falhas" } else { "Simulação concluída" }
        Write-History -Status $status -Failures $grandErrors

        Read-Host 'Pressione Enter para sair' | Out-Null
        exit
    }

    # ------------------------------------------------------------
    # CONFIRMAÇÃO DA LIMPEZA
    # ------------------------------------------------------------

    Write-Host ""
    Write-Host "ATENÇÃO: a próxima etapa excluirá arquivos das pastas listadas." -ForegroundColor Yellow
    Write-Host "Arquivos em uso ou inacessíveis serão mantidos quando a exclusão falhar."
    Write-Host "Digite SIM para confirmar; qualquer outra resposta cancela."

    $confirmation = Read-Host 'Confirmação'

    if ($confirmation -cne 'SIM') {
        Write-Host "Limpeza cancelada. Nenhum arquivo foi excluído nesta execução." -ForegroundColor Yellow
        Write-Log 'Limpeza cancelada pelo usuário.' 'WARN'
        Write-History -Status 'Cancelada' -Failures $grandErrors

        Read-Host 'Pressione Enter para sair' | Out-Null
        exit
    }

    # ------------------------------------------------------------
    # EXECUÇÃO DA LIMPEZA
    # ------------------------------------------------------------

    $failedTotal = $grandErrors

    foreach ($result in $results) {
        if ($null -eq $result.PSObject.Properties['Inventory']) {
            continue
        }

        Write-Host ""
        Write-Host "Limpando: $($result.Name)" -ForegroundColor Cyan

        $outcome = Remove-SafeInventory `
            -Inventory $result.Inventory `
            -TargetPath $result.Path `
            -TargetName $result.Name `
            -Processes $result.Processes

        $result.Deleted = $outcome.DeletedFiles
        $result.DeletedBytes = $outcome.DeletedBytes
        $result.Errors += $outcome.FailedFiles

        if ($outcome.FailedFiles -gt 0) {
            $result.Status = 'Concluído com falhas'
        }
        else {
            $result.Status = 'Concluído'
        }

        $deletedFilesTotal += $outcome.DeletedFiles
        $deletedBytesTotal += $outcome.DeletedBytes
        $failedTotal += $outcome.FailedFiles
        Write-Log "Resultado: $($result.Name) | Excluídos: $($outcome.DeletedFiles) | Espaço: $(Format-LogSize $outcome.DeletedBytes) | Falhas: $($result.Errors) | Status: $($result.Status)"

        Write-Host (
            "  Excluídos: {0} | Falhas: {1} | Liberado estimado: {2}" -f
            $outcome.DeletedFiles,
            $outcome.FailedFiles,
            (Format-Size $outcome.DeletedBytes)
        )
    }

    # ------------------------------------------------------------
    # RELATÓRIO FINAL
    # ------------------------------------------------------------

    Write-Host ""
    Write-Separator
    Write-Host "============= RESUMO =============" -ForegroundColor Cyan
    Write-Host "Modo: $mode"
    Write-Host "Arquivos encontrados na análise: $grandFiles"
    Write-Host "Arquivos excluídos: $deletedFilesTotal" -ForegroundColor Green
    Write-Host "Espaço liberado estimado: $(Format-Size $deletedBytesTotal)" -ForegroundColor Green
    Write-Host "Pastas ignoradas: $ignored"
    Write-Host "Falhas: $failedTotal"
    $status = if ($failedTotal -gt 0) { "Limpeza concluída com falhas" } else { "Limpeza concluída" }
    Write-History -Status $status -Deleted $deletedFilesTotal -Bytes $deletedBytesTotal -Failures $failedTotal

    Read-Host 'Pressione Enter para sair' | Out-Null

}
catch {
    Write-Progress -Id 1 -Activity 'Inventariando arquivos' -Completed
    Write-Progress -Id 0 -Activity "CleanUp $Version" -Completed
    Write-Host "Operação interrompida: $($_.Exception.Message)" -ForegroundColor Red
    try {
        Write-Log "Operação interrompida: $($_.Exception.Message)" 'ERROR'
        Write-History -Status 'Interrompida - totais parciais' -Deleted $deletedFilesTotal -Bytes $deletedBytesTotal -Failures ([Math]::Max($grandErrors, $failedTotal) + 1) -Incomplete
    }
    catch {
        Write-Host 'Não foi possível completar os registros.' -ForegroundColor Red
    }
    Read-Host 'Pressione Enter para sair' | Out-Null
    exit 1
}
