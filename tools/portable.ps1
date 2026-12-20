#requires -Version 7.2
# Run after build.ps1 -Release. Never use the player's PoB directory as input.
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Split-Path $PSScriptRoot)
$bin = Get-Item -LiteralPath 'target/release/poe2-compass.exe'
$version = (Get-Content Cargo.toml | Select-String '^version = "([^"]+)"$').Matches[0].Groups[1].Value
$cache = New-Item -ItemType Directory -Force 'scratch'
$stage = New-Item -ItemType Directory (Join-Path $cache ("package-" + [guid]::NewGuid().ToString("N")))
$root = New-Item -ItemType Directory (Join-Path $stage 'Compass')
$runtime = New-Item -ItemType Directory (Join-Path $root 'Runtime')
$licenses = New-Item -ItemType Directory (Join-Path $root 'Licenses')
$pob = Join-Path $root '.deps/PoB2'
$zip = Join-Path $stage "Compass-$version-windows-x64.zip"

function Get-ReleaseDependency([string]$Name, [string]$Url) {
    $file = Join-Path $cache $Name
    if (!(Test-Path -LiteralPath $file)) {
        curl.exe --proto '=https' --proto-redir '=https' -fsSL --retry 2 -o "$file.part" $Url
        if ($LASTEXITCODE) {throw "Download failed for $Name"}
        Move-Item -LiteralPath "$file.part" -Destination $file
    }
    return $file
}

$clean = Get-ReleaseDependency 'PoB-0.27.0-clean.zip' 'https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/releases/download/v0.27.0/PathOfBuildingCommunity-PoE2-Portable.zip'
if ((Get-FileHash $clean).Hash -ne '20501609561a46fe8b5077e1722a1a727e82b9bdf3b4b92497a7804c8b3454d0') {
    throw 'PoB 2 v0.27.0 archive checksum mismatch'
}
[IO.Compression.ZipFile]::ExtractToDirectory($clean, $pob)
& "$PSScriptRoot/install-export.ps1" -PoBRoot $pob
if (!(Select-String -Quiet -LiteralPath "$pob/Modules/Main.lua" -SimpleMatch 'COMPASS_POB_EXPORT')) {throw 'Export hook missing'}
Copy-Item -LiteralPath $bin -Destination "$root/Compass.exe"
foreach ($dll in 'vcruntime140.dll','vcruntime140_1.dll') {
    Copy-Item -LiteralPath "$pob/$dll" -Destination $root
}
$web = Get-ReleaseDependency 'MicrosoftEdgeWebView2RuntimeInstallerX64.exe' 'https://go.microsoft.com/fwlink/p/?LinkId=2124701'
$signature = Get-AuthenticodeSignature -LiteralPath $web
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch '^CN=Microsoft Corporation,') {
    throw 'Unexpected WebView2 installer signature'
}
Copy-Item -LiteralPath $web -Destination $runtime

Copy-Item -LiteralPath "$PSScriptRoot/START.txt" -Destination $root
Copy-Item -LiteralPath README.md -Destination $root
Copy-Item docs -Recurse -Destination $root
Copy-Item -LiteralPath '.deps/rune/LICENSE' -Destination "$licenses/Rune.txt"
Copy-Item '.deps/rune/crates/rune-text-fonts/assets/*-LICENSE.txt' -Destination $licenses
Copy-Item -LiteralPath 'tools/pob-headless/EE-LICENSE.txt' -Destination $licenses
Copy-Item -LiteralPath 'tools/pob-headless/LICENSE.md' -Destination "$licenses/PoB-headless.md"
foreach ($entry in @(
    @('webview2-rs','wravery/webview2-rs','edc2caf886175ccaebe86078c9cfe1ae2a187328'),
    @('bcdec_rs','ScanMountGoat/image_dds','5e1ef829f8c44980e21bdcda2e1ffb574b81b57b')
)) {
    $license = Get-ReleaseDependency "$($entry[0])-LICENSE.txt" "https://raw.githubusercontent.com/$($entry[1])/$($entry[2])/LICENSE"
    if (!(Select-String -Quiet -LiteralPath $license -SimpleMatch 'MIT License')) {throw 'Missing MIT notice'}
    Copy-Item -LiteralPath $license -Destination $licenses
}
$metadata = cargo metadata --format-version 1 --locked --offline --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
if ($LASTEXITCODE) {throw 'Cannot enumerate Rust dependencies'}
foreach ($pkg in ($metadata.packages | Where-Object source)) {
    $name = "$($pkg.name)-$($pkg.version)"
    "$name  $($pkg.license)  $($pkg.repository)" | Add-Content "$licenses/Rust.txt"
    Get-ChildItem (Split-Path $pkg.manifest_path) -File | Where-Object Name -Match '^(license|copying|notice)' | ForEach-Object {
        Copy-Item -LiteralPath $_.FullName -Destination "$licenses/$name-$($_.Name)"
    }
}

# Stop if the clean staging tree contains user state, caches or saved characters.
$leaks = Get-ChildItem -LiteralPath $root -Force -Recurse | Where-Object {
    $_.Name -match '^(Settings\.xml|poe_api_response\.json|imgui\.ini|compass-\d+-\d+|WebView|Builds|\.git|.*\.(log|pdb|dmp|build))$' -or
    ($_.Attributes -band [IO.FileAttributes]::ReparsePoint)
}
if ($leaks) {throw 'Unexpected file in package'}
[IO.Compression.ZipFile]::CreateFromDirectory($root, $zip, [IO.Compression.CompressionLevel]::Fastest, $true)
$hash = (Get-FileHash $zip).Hash.ToLowerInvariant()
"$hash  $(Split-Path $zip -Leaf)" | Set-Content -Encoding ascii "$zip.sha256"
Write-Output $zip
Write-Output $hash
