#Requires -Version 7.0
<# .SYNOPSIS 【Windows安装】【安装回归】验证静默安装、所有包内文件、独立启动、命令行入口和启动项所属关系。 #>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Installer,
    [Parameter(Mandatory)][string]$PackageDirectory
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'windows-smoke.ps1')
. (Join-Path $PSScriptRoot 'windows-registry-entry.ps1')
. (Join-Path $PSScriptRoot 'windows-setup-uninstaller.ps1')
$root = Split-Path $PSScriptRoot -Parent
$evidence = Join-Path $root 'target/windows-evidence/setup'
$testId = [guid]::NewGuid().ToString('N')
$temporary = Join-Path $root "target/setup-smoke-$testId"
$installed = Join-Path $temporary 'install with spaces'
$runSubKey = 'Software\Microsoft\Windows\CurrentVersion\Run'
$runKey = "HKCU:\$runSubKey"
$environmentSubKey = 'Environment'
$environmentKey = "HKCU:\$environmentSubKey"
$original = Get-WindowsRegistryEntry -SubKey $runSubKey -Name MarkShot
$originalPath = Get-WindowsRegistryEntry -SubKey $environmentSubKey -Name 'Path'
New-Item -ItemType Directory -Force $evidence, $temporary | Out-Null

function Get-NormalizedPathEntries {
    <# .SYNOPSIS 【Windows安装】【PATH比较】按 Value 返回去空项、去引号并小写的 Path 项集合，用于比较增删结果。 #>
    param([AllowNull()][string]$Value)
    if ([string]::IsNullOrEmpty($Value)) { return @() }
    return @(
        $Value -split ';' |
            ForEach-Object { $_.Trim().Trim('"').TrimEnd('\').ToLowerInvariant() } |
            Where-Object { $_ -ne '' } |
            Sort-Object -Unique
    )
}

function Get-InstalledPathEntry {
    <# .SYNOPSIS 【Windows安装】【安装目录】返回隔离安装目录在 Path 比较中使用的规范化文本。 #>
    return $installed.Trim().Trim('"').TrimEnd('\').ToLowerInvariant()
}

function Assert-UserPathHasInstall {
    <# .SYNOPSIS 【Windows安装】【PATH写入】验证安装后当前用户 Path 恰好追加一次安装目录且保留原有项，返回原始 Path 文本。 #>
    $current = Get-WindowsRegistryEntry -SubKey $environmentSubKey -Name 'Path'
    if ($null -eq $current) { throw 'Setup did not write the user PATH.' }
    $entries = @(Get-NormalizedPathEntries $current.Value)
    $occurrences = @(($current.Value -split ';') | Where-Object { $_.Trim().Trim('"').TrimEnd('\').ToLowerInvariant() -eq (Get-InstalledPathEntry) })
    if ($occurrences.Count -ne 1) { throw "Setup must add the install directory to the user PATH once: $($current.Value)" }
    if ($entries.Count -ne ($originalPathEntries.Count + 1)) { throw "Setup changed the user PATH unexpectedly: $($current.Value)" }
    foreach ($entry in $originalPathEntries) {
        if ($entries -notcontains $entry) { throw "Setup removed a user PATH entry: $entry" }
    }
    return $current.Value
}

function Assert-UserPathRestored {
    <# .SYNOPSIS 【Windows安装】【PATH清理】验证当前用户 Path 与安装前项集合一致，卸载不留下本安装目录也不误删其他项。 #>
    $current = Get-WindowsRegistryEntry -SubKey $environmentSubKey -Name 'Path'
    $currentValue = if ($null -eq $current) { '' } else { $current.Value }
    $entries = @(Get-NormalizedPathEntries $currentValue)
    if (($entries -join ';') -ne ($originalPathEntries -join ';')) {
        throw "Uninstall did not restore the user PATH: $currentValue"
    }
}

function Invoke-InstalledCommand {
    <# .SYNOPSIS 【Windows安装】【命令入口】按 PathValue 解析 mark-shot 命令并运行 --version，返回标准输出。 #>
    param([string]$PathValue)
    $previous = $env:Path
    try {
        $env:Path = "$([Environment]::SystemDirectory);$PathValue"
        $command = Get-Command mark-shot -CommandType Application -ErrorAction SilentlyContinue
        if ($null -eq $command -or $command.Source -ine (Join-Path $installed 'mark-shot.exe')) {
            throw "mark-shot was not resolved from the installed PATH: $PathValue"
        }
        $start = [Diagnostics.ProcessStartInfo]::new()
        $start.FileName = 'mark-shot'
        $start.ArgumentList.Add('--version')
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.RedirectStandardOutput = $true
        $start.RedirectStandardError = $true
        $process = [Diagnostics.Process]::Start($start)
        try {
            $stdout = $process.StandardOutput.ReadToEndAsync()
            $stderr = $process.StandardError.ReadToEndAsync()
            if (-not $process.WaitForExit(60000)) {
                $process.Kill($true)
                throw 'Installed mark-shot command timed out.'
            }
            $output = $stdout.GetAwaiter().GetResult()
            $errors = $stderr.GetAwaiter().GetResult()
            if ($process.ExitCode -ne 0 -or $output -notmatch '^mark-shot \d') {
                throw "Installed mark-shot --version failed ($($process.ExitCode)): $output $errors"
            }
            return $output.Trim()
        }
        finally { $process.Dispose() }
    }
    finally { $env:Path = $previous }
}

function Invoke-SetupProcess {
    <# .SYNOPSIS 【Windows安装】【进程验证】按 File 和 Arguments 执行安装器或卸载器，返回空值，超时或非零退出报错。 #>
    param([string]$File, [string[]]$Arguments)
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $File
    $start.UseShellExecute = $false
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    $process = [Diagnostics.Process]::Start($start)
    try {
        if (-not $process.WaitForExit(120000)) {
            $process.Kill($true)
            throw "Installer process timed out: $File"
        }
        if ($process.ExitCode -ne 0) { throw "Installer process failed ($($process.ExitCode)): $File" }
    }
    finally { $process.Dispose() }
}

$originalPathEntries = @(Get-NormalizedPathEntries $(if ($null -eq $originalPath) { '' } else { $originalPath.Value }))

try {
    # 1. 【Windows安装】【静默验证】静默安装不启动托盘，不依赖开发工具所在的路径
    $arguments = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-', '/NOICONS', "/MarkShotPackageTest=$testId", "/DIR=$installed", "/LOG=$evidence/install.log")
    Invoke-SetupProcess -File $Installer -Arguments $arguments
    foreach ($line in (Get-Content (Join-Path $PackageDirectory 'SHA256SUMS'))) {
        if ($line -notmatch '^([0-9a-f]{64})  (.+)$') { throw "Invalid package checksum: $line" }
        $expected = $Matches[1]
        $file = Join-Path $installed $Matches[2]
        if ((Get-FileHash $file -Algorithm SHA256).Hash -ne $expected) { throw "Installed file mismatch: $file" }
    }
    Invoke-WindowsHelp -PackageDirectory $installed -OutputPath (Join-Path $evidence 'installed-help.txt')
    # 1. 【Windows安装】【命令入口】安装后当前用户 Path 可直接解析 mark-shot 并运行 --version
    $pathAfterInstall = Assert-UserPathHasInstall
    (Invoke-InstalledCommand -PathValue $pathAfterInstall) | Set-Content -LiteralPath (Join-Path $evidence 'installed-command.txt') -Encoding utf8NoBOM
    $uninstaller = Get-WindowsSetupUninstaller -InstallDirectory $installed
    # 2. 【Windows安装】【所属清理】卸载必须删除本目录启动值、移除本目录 Path 项，保留设置与其他安装位置的启动项
    if (-not (Test-Path $runKey)) { New-Item -Path $runKey | Out-Null }
    New-ItemProperty -Path $runKey -Name MarkShot -Value "`"$installed\mark-shot.exe`" --background" -PropertyType String -Force | Out-Null
    Invoke-SetupProcess -File $uninstaller -Arguments @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=$evidence/uninstall.log")
    if (Test-Path (Join-Path $installed 'mark-shot.exe')) { throw 'Uninstall left the application executable behind.' }
    if ($null -ne (Get-WindowsRegistryEntry -SubKey $runSubKey -Name MarkShot)) { throw 'Uninstall left its login startup entry behind.' }
    Assert-UserPathRestored
    Invoke-SetupProcess -File $Installer -Arguments $arguments
    $uninstaller = Get-WindowsSetupUninstaller -InstallDirectory $installed
    $other = '"C:\Other Location\mark-shot.exe" --background'
    New-ItemProperty -Path $runKey -Name MarkShot -Value $other -PropertyType String -Force | Out-Null
    Invoke-SetupProcess -File $uninstaller -Arguments @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=$evidence/uninstall-other.log")
    $remaining = Get-WindowsRegistryEntry -SubKey $runSubKey -Name MarkShot
    if ($null -eq $remaining -or $remaining.Value -ne $other) { throw 'Uninstall removed another installation startup entry.' }
    Assert-UserPathRestored
}
finally {
    # 3. 【Windows安装】【测试恢复】恢复测试前用户注册，删除本次隔离安装目录
    if ($null -eq $original) {
        if ($null -ne (Get-WindowsRegistryEntry -SubKey $runSubKey -Name MarkShot)) {
            Remove-ItemProperty -Path $runKey -Name MarkShot
        }
    } else {
        New-ItemProperty -Path $runKey -Name MarkShot -Value $original.Value -PropertyType $original.Kind -Force | Out-Null
    }
    # 4. 【Windows安装】【PATH恢复】恢复测试前的当前用户 Path 值及注册表类型
    if ($null -eq $originalPath) {
        if ($null -ne (Get-WindowsRegistryEntry -SubKey $environmentSubKey -Name 'Path')) {
            Remove-ItemProperty -Path $environmentKey -Name 'Path'
        }
    } else {
        New-ItemProperty -Path $environmentKey -Name 'Path' -Value $originalPath.Value -PropertyType $originalPath.Kind -Force | Out-Null
    }
    # 5. 【Windows安装】【目录清理】卸载器退出后临时副本仍可能延迟删除自身，短暂重试避免竞态误报
    foreach ($attempt in 1..40) {
        if (-not (Test-Path -LiteralPath $temporary)) { break }
        try {
            Remove-Item -LiteralPath $temporary -Recurse -Force -ErrorAction Stop
            break
        }
        catch {
            if ($attempt -eq 40) { throw }
            Start-Sleep -Milliseconds 250
        }
    }
}
