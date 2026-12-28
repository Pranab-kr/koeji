# Run on a disposable Windows runner. Refuse to touch an existing installation.
$ErrorActionPreference = 'Stop'
$registry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{7C3D9E4A-2B18-4F6C-9A5E-8D4B1F2E6C30}_is1'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Koeji.lnk'
$profileDir = Join-Path $env:LOCALAPPDATA 'Koeji'
if ((Test-Path $registry) -or (Test-Path $shortcut) -or (Test-Path $profileDir) -or (Get-Process koeji -ErrorAction SilentlyContinue)) {
    throw 'Use a clean Windows account to test the installer.'
}

$metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$version = ($metadata.packages | Where-Object name -eq 'koeji').version
$base = "dist\koeji-$version-windows-x86_64"
$setup = (Get-Item -LiteralPath "$base-setup.exe").FullName
Add-Type -Namespace Win32 -Name PathUtil -MemberDefinition @'
[DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern int GetLongPathName(string shortPath, System.Text.StringBuilder longPath, int bufferSize);
'@

function Get-LongPath([string]$Path) {
    $buf = New-Object System.Text.StringBuilder 32768
    $len = [Win32.PathUtil]::GetLongPathName($Path, $buf, $buf.Capacity)
    if ($len -le 0 -or $len -ge $buf.Capacity) {
        throw "GetLongPathName failed for '$Path' (Win32 error $([Runtime.InteropServices.Marshal]::GetLastWin32Error()))"
    }
    return $buf.ToString()
}

$temp = Get-LongPath $env:TEMP
$root = Join-Path $temp ("Koeji verification " + [guid]::NewGuid())
$install = Join-Path $root 'Installed app'
$portable = Join-Path $root 'Portable'
$uninstall = Join-Path $install 'unins000.exe'
$marker = Join-Path $profileDir ("test-" + [guid]::NewGuid())
$profileModel = Join-Path $profileDir 'local\model.bin'
$flags = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-'

function Invoke-SetupCheck([string]$File, [string]$Options, [string]$Phase) {
    $log = Join-Path $root "$Phase.log"
    $process = Start-Process -FilePath $File -ArgumentList "$flags $Options /LOG=`"$log`"" -Wait -PassThru
    if ($process.ExitCode) {
        Get-Content $log -ErrorAction SilentlyContinue | Write-Host
        throw "$Phase failed with exit code $($process.ExitCode)"
    }
}

try {
    Expand-Archive -LiteralPath "$base.zip" -DestinationPath $portable
    New-Item -ItemType Directory -Path (Split-Path $profileModel) -Force | Out-Null
    Set-Content -LiteralPath $marker -Value 'keep'
    Set-Content -LiteralPath $profileModel -Value 'weights'
    foreach ($phase in 'install', 'upgrade') {
        # Only the first install specifies a path. Upgrade must remember it.
        $options = if ($phase -eq 'install') { "/DIR=`"$install`"" } else { '' }
        Invoke-SetupCheck $setup $options $phase
        if ((Get-ItemProperty $registry).DisplayVersion -ne $version) { throw 'Wrong installed version' }
        if (!(Test-Path -LiteralPath $shortcut)) { throw "Missing Start menu shortcut: $shortcut" }
        $link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
        $expectedTarget = Get-LongPath "$install\koeji.exe"
        $actualTarget = if ($link.TargetPath -and (Test-Path -LiteralPath $link.TargetPath)) {
            Get-LongPath $link.TargetPath
        } else {
            $link.TargetPath
        }
        if ($actualTarget -ne $expectedTarget) {
            throw "Invalid Start menu shortcut: got '$actualTarget', expected '$expectedTarget'"
        }
        if (Get-Process koeji -ErrorAction SilentlyContinue) { throw 'Silent setup launched the GUI' }
        foreach ($file in Get-ChildItem -LiteralPath $portable -Recurse -File) {
            $relative = $file.FullName.Substring($portable.Length + 1)
            $copy = Join-Path $install $relative
            if ((Get-FileHash -LiteralPath $copy).Hash -ne (Get-FileHash -LiteralPath $file.FullName).Hash) {
                throw "Installed payload differs from the ZIP at $relative"
            }
        }
        $actual = & "$install\koeji.exe" --version | Out-String
        if ($LASTEXITCODE -or $actual.Trim() -ne "Koeji $version") { throw "Version check failed: $actual" }
        if ((Get-Content -LiteralPath $marker) -ne 'keep' -or (Get-Content -LiteralPath $profileModel) -ne 'weights') {
            throw "$phase changed user data"
        }
    }
    $portableLocal = Join-Path $install 'local\portable.bin'
    New-Item -ItemType Directory -Path (Split-Path $portableLocal) -Force | Out-Null
    Set-Content -LiteralPath $portableLocal -Value 'local'
    Invoke-SetupCheck $uninstall '' 'uninstall'
    if ((Test-Path $registry) -or (Test-Path $shortcut) -or (Test-Path "$install\koeji.exe") -or (Test-Path "$install\local")) {
        throw 'Uninstall left the app registered or installed'
    }
    if (Test-Path -LiteralPath $profileDir) { throw 'Uninstall left user data behind' }
    $deadline = (Get-Date).AddSeconds(5)
    while ((Test-Path -LiteralPath $install) -and (Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 100
    }
    if (Test-Path -LiteralPath $install) { throw 'Uninstall left the install directory behind' }
} finally {
    Remove-Item -LiteralPath $profileDir -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue
}
