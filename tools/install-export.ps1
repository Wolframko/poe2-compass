param([switch]$Uninstall, [string]$PoBRoot = (Join-Path $PSScriptRoot '..\.deps\PoB2'))
$ErrorActionPreference = 'Stop'
$root = Join-Path $PoBRoot 'Modules'
$path = Join-Path $root 'Main.lua'
$module = Join-Path $root 'CompassExport.lua'
$src = [IO.File]::ReadAllText($path)
$hook = 'if os.getenv("COMPASS_POB_EXPORT") then LoadModule("Modules/CompassExport") end'
$at = 'if not self.saveNewModCache then'
$original = $src.Replace($hook + [char]10 + [char]9, '')
$hash = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($original)))
if ($hash -ne '1D1CD5DCB767BD2FEF78DFDB908183A787EC80A98FE732B344FCCF2ECFC514AF') {
    throw 'Only the portable PoB2 0.27.0 Main.lua is supported. Local changes preserved.'
}
if ($Uninstall) {
    [IO.File]::WriteAllText($path,$original,[Text.UTF8Encoding]::new($false))
    if (Test-Path -LiteralPath $module) {Remove-Item -LiteralPath $module}
} else {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'CompassExport.lua') -Destination $module -Force
    $updated = $original.Replace($at,$hook + [char]10 + [char]9 + $at)
    [IO.File]::WriteAllText($path,$updated,[Text.UTF8Encoding]::new($false))
}
