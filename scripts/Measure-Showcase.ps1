# Use a fresh process for each workload. Keep the window visible and untouched.
[CmdletBinding()]
param(
    [ValidateSet("debug","release")][string[]]$Profile = @("debug","release"),
    [ValidateSet("idle","motion","scroll","resize")][string[]]$Workload = @("idle","motion","scroll","resize"),
    [string]$PresentMon,
    [switch]$Nvidia
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$folder = Join-Path $root "artifacts\measurements"
New-Item -ItemType Directory -Force -Path $folder | Out-Null
if ($PresentMon) { $PresentMon = (Resolve-Path -LiteralPath $PresentMon).Path }
if ($Nvidia) { $smi = (Get-Command nvidia-smi.exe).Source }

foreach ($build in $Profile) {
    $exe = Join-Path $root "target\$build\showcase.exe"
    if (!(Test-Path -LiteralPath $exe)) { throw "Build $build first." }
    foreach ($mode in $Workload) {
        $stem = Join-Path $folder "$build-$mode"
        $start = [Diagnostics.ProcessStartInfo]::new($exe,"--probe=$mode")
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.RedirectStandardOutput = $true
        $app = [Diagnostics.Process]::Start($start)
        $trace = $null
        $gpu = $null
        $lines = [Collections.Generic.List[string]]::new()
        try {
            do {
                $read = $app.StandardOutput.ReadLineAsync()
                if (!$read.Wait(30000) -or $null -eq $read.Result) { throw "No start marker for $build-$mode" }
                $lines.Add($read.Result)
            } until ($read.Result -like "probe_start=*")
            $app.Refresh()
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
            $lines.Add("sample_s=$([Math]::Round($seconds,3)) cpu_pct=$([Math]::Round($cpuPct,3)) working_set_MiB=$([Math]::Round($app.WorkingSet64/1MB,1)) private_MiB=$([Math]::Round($app.PrivateMemorySize64/1MB,1))")
            if (!$app.WaitForExit(15000) -or $app.ExitCode -ne 0) { throw "$build-$mode failed to exit normally" }
            $lines.Add($app.StandardOutput.ReadToEnd().Trim())
            if ($trace) {
                $done = $trace.WaitForExit(5000)
                if (!$done -or $trace.ExitCode -ne 0 -or !(Test-Path -LiteralPath $csv) -or
                        (Get-Item -LiteralPath $csv).LastWriteTime -lt $trace.StartTime -or
                        (Get-Item -LiteralPath $csv).Length -eq 0) {
                    Write-Warning "No fresh PresentMon data for $build-$mode. Exit $($trace.ExitCode). See $stem-present.log."
                }
            }
            $lines | Set-Content -LiteralPath "$stem.log" -Encoding utf8
            Write-Output "$build-$mode"
            $lines
        } finally {
            if ($gpu -and !$gpu.HasExited) { $gpu.Kill(); $gpu.WaitForExit() }
            $app.Dispose()
            if ($gpu) { $gpu.Dispose() }
            if ($trace) { $trace.Dispose() }
        }
    }
}
