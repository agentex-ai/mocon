param(
    [string]$MakeNsis = 'makensis.exe',
    [string]$Target,
    [ValidatePattern('^[0-9a-fA-F]{40}$')][string]$CertificateThumbprint,
    [string]$SignTool = 'signtool.exe',
    [string]$Strip = 'strip.exe',
    [string]$Upx = 'upx.exe',
    [switch]$SkipUpx
)

$ErrorActionPreference = 'Stop'
$compilerCmd = Get-Command -Name $MakeNsis -CommandType Application -ErrorAction SilentlyContinue
$compiler = if ($compilerCmd) {
    $compilerCmd.Source
} else {
    Get-ChildItem (Join-Path $PSScriptRoot '../../.local/nsis') -Filter makensis.exe -ErrorAction SilentlyContinue |
        Select-Object -First 1 -ExpandProperty FullName
}
if (-not $compiler) { throw "makensis.exe not found. Install NSIS or place MFCer/NSIS-v3.10 under .local/nsis (or pass -MakeNsis <path>)." }
if (-not $Target) {
    $Target = (rustc -vV | Select-String '^host: (.+)$').Matches[0].Groups[1].Value
}
if ($Target -notin 'x86_64-pc-windows-gnu', 'x86_64-pc-windows-msvc') {
    throw 'Select an x64 Windows Rust target with -Target.'
}

$nsisSigning = @()
if ($CertificateThumbprint) {
    $signer = (Get-Command -Name $SignTool -CommandType Application).Source
    $signArguments = @('sign', '/sha1', $CertificateThumbprint, '/fd', 'SHA256', '/tr', 'http://timestamp.digicert.com', '/td', 'SHA256')
    $verifyArguments = @('verify', '/pa', '/all', '/tw', '/sha1', $CertificateThumbprint)
    $nsisSigning = @("/DSIGN_TOOL=$signer", "/DSIGN_ARGS=$($signArguments -join ' ')", "/DVERIFY_SIGN_ARGS=$($verifyArguments -join ' ')")
}

function Invoke-ReleaseSigning([string]$FilePath) {
    & $signer @signArguments $FilePath
    if ($LASTEXITCODE -ne 0) { throw "SignTool could not sign $FilePath." }
    & $signer @verifyArguments $FilePath
    if ($LASTEXITCODE -ne 0) { throw "SignTool could not verify $FilePath." }
}

Push-Location (Join-Path $PSScriptRoot '../..')
$savedEncoding = [Console]::OutputEncoding
try {
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    $metadata = cargo metadata --locked --no-deps --format-version 1
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed.' }
    $workspace = $metadata | ConvertFrom-Json
    $version = ($workspace.packages | Where-Object name -eq 'mocon').version
    $fileVersion = ($version -split '[-+]', 2)[0] + '.0'

    $artifacts = cargo build --locked --profile dist --target $Target -p mocon --bin mocon --message-format=json-render-diagnostics |
        ForEach-Object {
            $message = $_ | ConvertFrom-Json
            if ($message.executable -or $message.out_dir) { $message }
            if ($message.message.rendered) { Write-Host -NoNewline $message.message.rendered }
        }
    if ($LASTEXITCODE -ne 0) { throw 'Mocon release build failed.' }

    $app = ($artifacts | Where-Object { $_.executable -and $_.target.name -eq 'mocon' }).executable
    $webview = $artifacts | Where-Object { $_.out_dir -and $_.package_id -match '#webview2-com-sys@' }
    if (-not $app -or -not $webview) { throw 'Cargo did not report the Mocon executable or WebView2 build directory.' }
    $loader = Join-Path $webview.out_dir 'x64/WebView2Loader.dll'

    $output = Join-Path $workspace.target_directory 'installer'
    New-Item -ItemType Directory -Path $output -Force | Out-Null
    $setup = Join-Path $output "Mocon-$version-windows-amd64-setup.exe"
    $buildId = [guid]::NewGuid()
    $stagedSetup = Join-Path $output "setup-$buildId.exe"
    $stagedApp = Join-Path $output "mocon-$buildId.exe"
    $stagedSkin = Join-Path $output "skin-$buildId.zip"
    $stagedEulaUi = Join-Path $output "eula-ui-$buildId.txt"
    try {
        Copy-Item -LiteralPath $app -Destination $stagedApp
        $stripCmd = Get-Command -Name $Strip -CommandType Application -ErrorAction SilentlyContinue
        if ($stripCmd) {
            & $stripCmd.Source --strip-all $stagedApp
            if ($LASTEXITCODE -ne 0) { throw "strip failed for $stagedApp." }
        }
        if (-not $SkipUpx) {
            $upxCmd = Get-Command -Name $Upx -CommandType Application -ErrorAction SilentlyContinue
            $upxPath = if ($upxCmd) {
                $upxCmd.Source
            } else {
                Get-ChildItem (Join-Path $PSScriptRoot '../../.local/upx') -Recurse -Filter upx.exe -ErrorAction SilentlyContinue |
                    Select-Object -First 1 -ExpandProperty FullName
            }
            if (-not $upxPath) { throw "UPX not found. Install upx or pass -Upx <path> (or -SkipUpx)." }
            & $upxPath -1 $stagedApp
            if ($LASTEXITCODE -ne 0) { throw "UPX failed for $stagedApp." }
        }
        if ($CertificateThumbprint) {
            Invoke-ReleaseSigning $stagedApp
        }
        $app = $stagedApp
        $skinDir = Join-Path $PSScriptRoot 'skin'
        Add-Type -AssemblyName System.IO.Compression
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $zip = [IO.Compression.ZipFile]::Open($stagedSkin, [IO.Compression.ZipArchiveMode]::Create)
        try {
            $skinRoot = (Resolve-Path $skinDir).Path
            foreach ($dir in Get-ChildItem -LiteralPath $skinRoot -Directory -Recurse) {
                $relDir = $dir.FullName.Substring($skinRoot.Length + 1).Replace('\', '/') + '/'
                $zip.CreateEntry($relDir) | Out-Null
            }
            foreach ($file in Get-ChildItem -LiteralPath $skinRoot -File -Recurse) {
                $relFile = $file.FullName.Substring($skinRoot.Length + 1).Replace('\', '/')
                [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $file.FullName, $relFile, [IO.Compression.CompressionLevel]::Optimal) | Out-Null
            }
        } finally {
            $zip.Dispose()
        }
        $nsisArgs = @('/WX', '/INPUTCHARSET', 'UTF8')
        $includeNew = Join-Path (Split-Path $compiler -Parent) 'Include-new'
        if (Test-Path -LiteralPath $includeNew) {
            $nsisArgs += "/DNSIS_INCLUDE_NEW=$includeNew"
        }
        $eulaSource = Join-Path $PSScriptRoot 'EULA.txt'
        $eulaText = [IO.File]::ReadAllText($eulaSource, [Text.UTF8Encoding]::new($true))
        [IO.File]::WriteAllText($stagedEulaUi, $eulaText, [Text.Encoding]::GetEncoding(936))
        & $compiler @nsisArgs "/DVERSION=$version" "/DFILE_VERSION=$fileVersion" "/DSETUP_EXE=$stagedSetup" "/DMOCON_EXE=$app" "/DWEBVIEW_LOADER=$loader" "/DSKIN_ZIP=$stagedSkin" "/DEULA_UI_TXT=$stagedEulaUi" @nsisSigning (Join-Path $PSScriptRoot 'mocon.nsi')
        if ($LASTEXITCODE -ne 0) { throw 'NSIS build failed.' }
        if ($CertificateThumbprint) { Invoke-ReleaseSigning $stagedSetup }
        if (Test-Path -LiteralPath $setup) {
            [IO.File]::Replace($stagedSetup, $setup, [NullString]::Value)
        } else {
            [IO.File]::Move($stagedSetup, $setup)
        }
    } finally {
        foreach ($path in $stagedApp, $stagedSetup, $stagedSkin, $stagedEulaUi) {
            if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path }
        }
    }
    Get-Item -LiteralPath $setup
} finally {
    [Console]::OutputEncoding = $savedEncoding
    Pop-Location
}
