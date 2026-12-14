# PowerShell session only. Reuse an existing checkout-local cache when present.
$root = Split-Path -Parent $PSScriptRoot
if (!(Get-Command cargo -ErrorAction SilentlyContinue) -and (Test-Path "$HOME\.cargo\bin\cargo.exe")) {
    $env:Path = "$HOME\.cargo\bin;$env:Path"
}
if (!$env:CARGO_HOME -and (Test-Path -LiteralPath "$root\target\cargo-home\registry")) {
    $env:CARGO_HOME = Join-Path $root "target\cargo-home"
}
if (!(Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "Rust and Cargo are required. Install stable Rust with the MSVC target on Windows."
}
