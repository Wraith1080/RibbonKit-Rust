# Default to a preview. Never recurse through a link or into a registry cache.
[CmdletBinding(SupportsShouldProcess)]
param(
    [ValidateRange(0,3650)][int]$OlderThanDays = 14,
    [ValidateSet("debug","release")][string]$BuildProfile,
    [switch]$Apply
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Split-Path -Parent $PSScriptRoot)).Path
if (!(Test-Path -LiteralPath "$root\apps\showcase\Cargo.toml")) { throw "Unexpected workspace." }
$cutoff = [DateTime]::UtcNow.AddDays(-$OlderThanDays)

function Get-RibbonKitOutputFolder([string]$Parent, [string]$Leaf) {
    $directory = Join-Path $Parent $Leaf
    if (!(Test-Path -LiteralPath $directory -PathType Container)) { return }
    $item = Get-Item -LiteralPath $directory -Force
    if ($item.FullName -ne [IO.Path]::GetFullPath($directory) -or
        $item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
        throw "Refusing redirected output directory $directory"
    }
    return $item.FullName
}

function Clear-RibbonKitOutput([IO.FileSystemInfo]$Item) {
    $path = $Item.FullName
    if (!$path.StartsWith("$root\",[StringComparison]::OrdinalIgnoreCase) -or
        $Item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
        throw "Refusing unsafe output path $path"
    }
    if (!$Apply) { Write-Output "Would remove $path"; return }
    if ($PSCmdlet.ShouldProcess($path,"Remove generated output")) {
        Remove-Item -LiteralPath $path -Recurse -Force
    }
}

$artifacts = Get-RibbonKitOutputFolder $root "artifacts"
if ($artifacts) {
    foreach ($leaf in @("measurements","dpi","logs","recordings")) {
        $folder = Get-RibbonKitOutputFolder $artifacts $leaf
        if (!$folder) { continue }
        Get-ChildItem -LiteralPath $folder -File | Where-Object {
            $_.LastWriteTimeUtc -lt $cutoff -and $_.Extension -in ".png",".csv",".log",".mp4",".webm",".etl"
        } | ForEach-Object { Clear-RibbonKitOutput $_ }
    }
}
if ($BuildProfile) {
    $target = Get-RibbonKitOutputFolder $root "target"
    if (!$target) { return }
    $folder = Get-RibbonKitOutputFolder $target $BuildProfile
    if (!$folder) { return }
    if ($folder -notin @("$root\target\debug","$root\target\release")) {
        throw "Refusing unexpected profile path $folder"
    }
    if (Get-ChildItem -LiteralPath $folder -Force -Recurse -Attributes ReparsePoint | Select-Object -First 1) {
        throw "Refusing to remove a build tree containing links."
    }
    Clear-RibbonKitOutput (Get-Item -LiteralPath $folder)
}
