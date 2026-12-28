# Build from the workspace root with the Vulkan SDK installed.
[CmdletBinding()]
param(
    [switch]$SkipInstaller
)

$ErrorActionPreference = 'Stop'
if (-not $env:CMAKE_GENERATOR) { $env:CMAKE_GENERATOR = 'Ninja' }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
cargo build --locked --workspace --release
if ($LASTEXITCODE) { exit $LASTEXITCODE }

# Windows resolves vulkan-1.dll before main. Keep the ordinary worker names
# usable even when the machine has no Vulkan loader installed.
$bin = Join-Path $target 'release' -Resolve
foreach ($worker in 'koeji-speech', 'koeji-rewrite') {
    Copy-Item "$bin\$worker.exe" "$bin\$worker-vulkan.exe" -Force
}
cargo build --locked --release --no-default-features -p koeji-speech -p koeji-rewrite
if ($LASTEXITCODE) { exit $LASTEXITCODE }

$zip = & "$bin\xtask.exe" package windows
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$zip = Get-Item -LiteralPath $zip
Write-Output $zip.FullName
if ($SkipInstaller) { return }

# Use exactly the archive that xtask validated, even on a reused CI runner.
if ($zip.BaseName -notmatch '^koeji-([0-9]+\.[0-9]+\.[0-9]+)(-[a-zA-Z0-9.-]+)?-windows-x86_64$') {
    throw "Unexpected release name: $($zip.Name)"
}
$numeric = "$($Matches[1]).0"
$version = "$($Matches[1])$($Matches[2])"
$compiler = (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
if (-not $compiler) { $compiler = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" }
if (-not (Test-Path -LiteralPath $compiler)) {
    throw 'Install Inno Setup 6.3 or newer, add ISCC.exe to PATH, or use -SkipInstaller for ZIP only.'
}
$stage = Join-Path ([IO.Path]::GetTempPath()) ("koeji-" + [guid]::NewGuid())
try {
    Expand-Archive -LiteralPath $zip.FullName -DestinationPath $stage
    $base = $zip.BaseName + '-setup'
    & $compiler "/DPayload=$stage" "/DAppVersion=$version" "/DNumericVersion=$numeric" `
        "/O$($zip.DirectoryName)" "/F$base" "$PSScriptRoot\koeji.iss"
    if ($LASTEXITCODE) { throw "ISCC failed with exit code $LASTEXITCODE" }
    Write-Output (Get-Item -LiteralPath (Join-Path $zip.DirectoryName "$base.exe")).FullName
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
}
