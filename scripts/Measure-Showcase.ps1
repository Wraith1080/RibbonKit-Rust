# Use a fresh process for each workload. Keep the window visible and untouched.
[CmdletBinding()]
param(
    [ValidateSet("debug","release")][string[]]$Profile = @("debug","release"),
    [ValidateSet("idle","foundation","motion","scroll","resize")][string[]]$Workload = @("idle","motion","scroll","resize"),
    [ValidateNotNullOrEmpty()][string]$ExpectedAdapter,
    [ValidateRange(1,20)][int]$Repeat = 1,
    [string]$PresentMon,
    [switch]$Nvidia,
    [switch]$M2Preview,
    [ValidatePattern('^[a-zA-Z0-9][a-zA-Z0-9_-]*$')][string]$RunName
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$folder = Join-Path $root "artifacts\measurements"
New-Item -ItemType Directory -Force -Path $folder | Out-Null
if ($RunName) {
    # A named comparison must never replace a previous baseline.
    $folder = Join-Path $folder $RunName
    New-Item -ItemType Directory -Path $folder | Out-Null
}
if ($PresentMon) { $PresentMon = (Resolve-Path -LiteralPath $PresentMon).Path }
if ($Nvidia) { $smi = (Get-Command nvidia-smi.exe).Source }
Add-Type -AssemblyName System.Windows.Forms

function Read-ShowcaseLine([Diagnostics.Process]$Process) {
    $read = $Process.StandardOutput.ReadLineAsync()
    if (!$read.Wait(30000) -or $null -eq $read.Result) {
        throw "Missing probe output from process $($Process.Id)."
    }
    return $read.Result
}

function Get-ShowcaseMemory([Diagnostics.Process]$Process) {
    return "working_set_MiB=$([Math]::Round($Process.WorkingSet64/1MB,1)) private_MiB=$([Math]::Round($Process.PrivateMemorySize64/1MB,1))"
}

$cases = foreach ($trial in 1..$Repeat) {
    foreach ($work in $Workload) { [pscustomobject]@{ Mode = $work; Trial = $trial } }
}
foreach ($build in $Profile) {
    $exe = Join-Path $root "target\$build\ribbonkit-showcase.exe"
    if (!(Test-Path -LiteralPath $exe)) { throw "Build $build first." }
    foreach ($case in $cases) {
        $mode = $case.Mode.ToLowerInvariant()
        $arguments = "--probe=$mode"
        if ($M2Preview) { $arguments += ' --m2-preview' }
        $start = [Diagnostics.ProcessStartInfo]::new($exe,$arguments)
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.RedirectStandardOutput = $true
        $start.StandardOutputEncoding = [Text.Encoding]::UTF8
        $app = [Diagnostics.Process]::Start($start)
        $trace = $null
        $gpu = $null
        $lines = [Collections.Generic.List[string]]::new()
        try {
            $device = $null
            $lines.Add("power=$([Windows.Forms.SystemInformation]::PowerStatus.PowerLineStatus) trial=$($case.Trial)")
            do {
                $line = Read-ShowcaseLine $app
                $lines.Add($line)
                if ($line -match '^gpu_device=(.+)$') { $device = $Matches[1] }
            } until ($line -like "probe_start=*")
            if ($line -ne "probe_start=$mode" -or !$device -or $lines -notcontains "gpu_software=false") {
                throw "Cannot verify a hardware adapter for $build-$mode. Rebuild $exe and check the driver."
            }
            if (!$ExpectedAdapter) { $ExpectedAdapter = $device }
            if ($device -ne $ExpectedAdapter) {
                throw "Expected '$ExpectedAdapter', but $exe reported '$device'. Check the app's GPU preference in Windows Graphics settings."
            }
            if ($Nvidia -and $device -notmatch 'NVIDIA') {
                throw "Cannot use -Nvidia for '$device'. Omit the switch to avoid polling a different GPU."
            }
            $tag = $device -replace '[^a-zA-Z0-9_-]+','-'
            $stem = Join-Path $folder "$build-$mode-$tag-$($case.Trial)"
            if ($M2Preview) {
                $stem += '-m2-preview'
                $lines.Add('m2_preview=true')
            }
            $app.Refresh()
            $lines.Add("start $(Get-ShowcaseMemory $app)")
            $cpu = $app.TotalProcessorTime
            $watch = [Diagnostics.Stopwatch]::StartNew()
            if ($PresentMon) {
                # Private session, never stop another recording or request elevation.
                $csv = "$stem-present.csv"
                $argsPM = "--process_id $($app.Id) --session_name RibbonKit$($app.Id) --timed 4 --terminate_after_timed --no_console_stats --output_file ""$csv"""
                $trace = Start-Process -FilePath $PresentMon -ArgumentList $argsPM -WindowStyle Hidden -PassThru -RedirectStandardError "$stem-present.log"
            }
            if ($Nvidia) {
                # Whole device, including unrelated processes. Sampling can alter power state.
                $gpu = Start-Process -FilePath $smi -ArgumentList "--query-gpu=timestamp,name,utilization.gpu,memory.used --format=csv,nounits -lms 500" -WindowStyle Hidden -PassThru -RedirectStandardOutput "$stem-gpu.csv" -RedirectStandardError "$stem-gpu.log"
            }
            Start-Sleep -Milliseconds ([Math]::Max(0,5000 - [int]$watch.ElapsedMilliseconds))
            $app.Refresh()
            if ($app.HasExited) { throw "Window closed early during $build-$mode" }
            $seconds = $watch.Elapsed.TotalSeconds
            $cpuPct = ($app.TotalProcessorTime - $cpu).TotalSeconds / $seconds / [Environment]::ProcessorCount * 100
            $lines.Add("sample_s=$([Math]::Round($seconds,3)) cpu_pct=$([Math]::Round($cpuPct,3)) $(Get-ShowcaseMemory $app)")
            if ($mode -eq "resize") {
                do {
                    $line = Read-ShowcaseLine $app
                    $lines.Add($line)
                } until ($line -eq "resize_recovery_start=true")
                Start-Sleep -Seconds 5
                $app.Refresh()
                if ($app.HasExited) { throw "Window closed early during resize recovery" }
                $lines.Add("recovery_s=5 $(Get-ShowcaseMemory $app)")
            }
            if (!$app.WaitForExit(15000) -or $app.ExitCode -ne 0) { throw "$build-$mode failed to exit normally" }
            $tail = $app.StandardOutput.ReadToEnd().Trim()
            if ($tail) { $lines.Add($tail) }
            if ($trace) {
                $done = $trace.WaitForExit(5000)
                if (!$done -or $trace.ExitCode -ne 0 -or !(Test-Path -LiteralPath $csv) -or
                        (Get-Item -LiteralPath $csv).LastWriteTime -lt $trace.StartTime -or
                        (Get-Item -LiteralPath $csv).Length -eq 0) {
                    Write-Warning "No fresh PresentMon data for $build-$mode. Exit $($trace.ExitCode). See $stem-present.log."
                }
            }
            $lines | Set-Content -LiteralPath "$stem.log" -Encoding utf8
            Write-Output "$build-$mode ($($case.Trial)/$Repeat)"
            $lines
        } finally {
            if (!$app.HasExited) { $app.Kill(); $app.WaitForExit() }
            if ($gpu -and !$gpu.HasExited) { $gpu.Kill(); $gpu.WaitForExit() }
            $app.Dispose()
            if ($gpu) { $gpu.Dispose() }
            if ($trace) { $trace.Dispose() }
        }
    }
}
