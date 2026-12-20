param([switch]$Release, [switch]$Test)
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
$rev = 'cdc67e0829da33f9b9a7b78a94d815e9fd00479d'
if (!(Test-Path .deps/rune/Cargo.toml)) {
    New-Item -ItemType Directory -Force .deps/rune | Out-Null
    git -C .deps/rune init
    git -C .deps/rune fetch --depth 1 https://github.com/anomalyco/rune.git $rev
    if ($LASTEXITCODE) {throw 'Cannot download Rune'}
    git -C .deps/rune checkout --detach $rev
}
if ((git -C .deps/rune rev-parse HEAD) -ne $rev) {throw "Expected Rune at $rev"}
if (Test-Path .deps/cargo/bin/cargo.exe) {
    $env:CARGO_HOME = "$PSScriptRoot\.deps\cargo"
    $env:RUSTUP_HOME = "$PSScriptRoot\.deps\rustup"
    $env:PATH = "$env:CARGO_HOME\bin;$env:PATH"
}
if ($Test) { cargo test --locked -j 8; if ($LASTEXITCODE) {throw 'Tests failed'} }
if ($Release) { cargo build --locked --release -j 8 } else { cargo build --locked -j 8 }
if ($LASTEXITCODE) {throw 'Build failed'}
