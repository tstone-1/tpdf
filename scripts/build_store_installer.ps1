# Rebundle the two Windows release binaries with the full WebView2 runtime.
# Run from the repo root after the regular x64 NSIS build. -Sign is used by
# the tag workflow, with the same signing client as the regular installer.
param([switch]$Sign)

$ErrorActionPreference = 'Stop'
$source = (Resolve-Path 'src-tauri/target/release').Path
$version = (Get-Content package.json -Raw | ConvertFrom-Json).version
$destination = Join-Path $source 'bundle/store'
$asset = "tpdf_${version}_store-x64-setup.exe"
$temp = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid()))
$oldTarget = $env:CARGO_TARGET_DIR
$oldReuse = $env:TPDF_REUSE_SIGNED_FILES
try {
    $env:CARGO_TARGET_DIR = $temp.FullName
    $release = New-Item -ItemType Directory -Path (Join-Path $temp 'release')
    Copy-Item "$source/tpdf.exe","$source/tpdf-cli.exe" $release
    $configs = @('--config', 'src-tauri/tauri.explorer.conf.json',
                 '--config', 'src-tauri/tauri.microsoftstore.conf.json')
    if ($Sign) {
        # Tauri asks the signer about binaries and resources again when rebundling.
        $env:TPDF_REUSE_SIGNED_FILES = '1'
        # Our installer hooks use this extra NSIS plugin. Tauri signs its own
        # plugins; nsExec from the stock NSIS distribution is unsigned.
        # The folder is the bundler's NSIS_CACHE_DIRECTORY, named after the NSIS
        # version since Tauri 2.13 (`NSIS` before); a missing folder means the
        # bundler moved to another NSIS, so read its source and check nsExec again.
        $nsis = 'NSIS-3.13'
        $cached = Join-Path $env:LOCALAPPDATA "tauri/$nsis"
        if (!(Test-Path $cached)) { throw "No NSIS toolset at $cached" }
        $tools = New-Item -ItemType Directory -Path (Join-Path $temp '.tauri')
        Copy-Item $cached $tools -Recurse
        $plugin = Join-Path $tools "$nsis/Plugins/x86-unicode/nsExec.dll"
        if ((Get-AuthenticodeSignature $plugin).Status -eq 'NotSigned') {
            if ((Get-FileHash $plugin).Hash -ne '1DEE37F6ABB2DEC9E767BD022D29386B6B295BBD55BF316D2649B8D298F89E9D') {
                throw 'Unrecognized unsigned NSIS nsExec plugin'
            }
            & sign-windows.cmd $plugin
            if ($LASTEXITCODE) { throw 'Signing the NSIS plugin failed' }
        }
        $configs += @('--config', 'src-tauri/tauri.signing.conf.json')
    }
    & npm.cmd run tauri -- bundle --ci --bundles nsis --no-binary-patching @configs
    if ($LASTEXITCODE) { throw 'Store bundle failed' }
    $setup = Join-Path $release "bundle/nsis/tpdf_${version}_x64-setup.exe"
    $payload = Join-Path $temp 'payload'
    & 7z x -y "-o$payload" $setup | Out-Null
    if ($LASTEXITCODE) { throw 'Cannot extract the Store installer' }
    $runtime = @(Get-ChildItem $payload -File -Recurse -Filter 'MicrosoftEdgeWebView2RuntimeInstaller.exe')
    $nsi = Get-Content (Join-Path $release 'nsis/x64/installer.nsi') -Raw
    if ($runtime.Count -ne 1 -or $nsi -notmatch '(?m)^!define WEBVIEW2INSTALLERPATH "([^"\r\n]+\\MicrosoftEdgeWebView2RuntimeInstallerX64\.exe)"\r?$') {
        throw 'Expected the Microsoft standalone WebView2 installer inside setup'
    }
    if ((Get-FileHash $runtime[0].FullName).Hash -ne (Get-FileHash $Matches[1]).Hash) {
        throw 'The embedded runtime differs from the x64 offline runtime'
    }
    # Microsoft also attaches an internal EdgeBuild signature. Windows must
    # trust the Microsoft publisher signature used for public distribution.
    $signature = Get-AuthenticodeSignature $runtime[0].FullName
    if ($signature.Status -ne 'Valid' -or !$signature.TimeStamperCertificate -or
        $signature.SignerCertificate.Subject -notlike 'CN=Microsoft Corporation,*') {
        throw 'Invalid WebView2 publisher signature'
    }
    if ($Sign) {
        $files = Get-ChildItem $payload -File -Recurse -Include '*.dll','*.exe'
        foreach ($file in $files) {
            if ((Get-AuthenticodeSignature $file.FullName).Status -ne 'Valid') {
                throw "Invalid Authenticode signature on $($file.Name)"
            }
        }
        & "$PSScriptRoot/verify_signature.ps1" -Signer 'Open Source Developer Timo Stein' -Path $setup
        if ($LASTEXITCODE) { throw 'Invalid Store installer signature' }
    }
    New-Item -ItemType Directory -Force $destination | Out-Null
    Copy-Item $setup (Join-Path $destination $asset) -Force
    Write-Output "[OK] $asset"
} finally {
    $env:CARGO_TARGET_DIR = $oldTarget
    $env:TPDF_REUSE_SIGNED_FILES = $oldReuse
    Remove-Item -LiteralPath $temp.FullName -Recurse -Force
}
