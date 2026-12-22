param(
    [Parameter(Mandatory = $true)][string]$Installer,
    [switch]$Signed
)

$ErrorActionPreference = 'Stop'
$setup = Get-Item -LiteralPath $Installer
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Mocon'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Mocon.lnk'
if ((Test-Path -LiteralPath $key) -or (Test-Path -LiteralPath $shortcut)) {
    throw 'Run this check in a Windows account without Mocon installed.'
}

$directory = Join-Path ([IO.Path]::GetTempPath()) "Mocon check $([guid]::NewGuid())"
$app = Join-Path $directory 'mocon.exe'
$uninstaller = Join-Path $directory 'Uninstall-Mocon.exe'
$marker = Join-Path $directory 'keep.txt'
$savedMoconHome = $env:MOCON_HOME

function Run-Checked($Path, $Arguments) {
    $process = Start-Process -FilePath $Path -ArgumentList $Arguments -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "$Path exited with $($process.ExitCode)." }
}

function Get-VerifiedSigner($Path) {
    $signature = Get-AuthenticodeSignature -LiteralPath $Path
    if ($signature.Status -ne 'Valid' -or -not $signature.TimeStamperCertificate) {
        throw "Invalid or missing timestamped Authenticode signature on $Path."
    }
    $signature.SignerCertificate.Thumbprint
}

if ($Signed) { $setupSigner = Get-VerifiedSigner $setup.FullName }

try {
    Run-Checked $setup.FullName "/S /D=$directory"
    $entry = Get-ItemProperty -LiteralPath $key
    if ($entry.InstallLocation -ne $directory -or $entry.Publisher -ne 'orca-zhang') {
        throw 'Unexpected install location or publisher.'
    }
    if ($entry.UninstallString -ne ('"' + $uninstaller + '"')) { throw 'Invalid uninstall command.' }
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
    if ($link.TargetPath -ne $app) { throw 'Start menu shortcut has the wrong target.' }
    Get-Item -LiteralPath @($app, (Join-Path $directory 'WebView2Loader.dll'), $uninstaller) | Out-Null
    if ($Signed) {
        foreach ($path in $app, $uninstaller) {
            if ((Get-VerifiedSigner $path) -ne $setupSigner) { throw "Unexpected signer for $path." }
        }
    }
    $license = Get-FileHash -LiteralPath (Join-Path $directory 'LICENSE.txt')
    $original = Get-FileHash -LiteralPath (Join-Path $PSScriptRoot '../../LICENSE')
    if ($license.Hash -ne $original.Hash) { throw 'Installed MIT license does not match the source.' }
    $eula = Join-Path $directory 'EULA.txt'
    if ((Get-FileHash -LiteralPath $eula).Hash -ne (Get-FileHash -LiteralPath (Join-Path $PSScriptRoot 'EULA.txt')).Hash -or
        (Get-Content -Raw -Encoding UTF8 -LiteralPath $eula) -notmatch 'orca-zhang') {
        throw 'Installed EULA does not match the source or publisher.'
    }
    $env:MOCON_HOME = Join-Path $directory 'data'
    $launch = Start-Process -FilePath $app -ArgumentList '--plugins help' -WindowStyle Hidden -PassThru
    if (-not $launch.WaitForExit(15000)) {
        $launch.Kill()
        $launch.WaitForExit()
        throw 'Installed Mocon did not complete the CLI startup check.'
    }
    if ($launch.ExitCode -ne 0) { throw "Installed Mocon exited with $($launch.ExitCode)." }

    Set-Content -LiteralPath $marker -Value 'keep'
    Run-Checked $setup.FullName '/S'
    if ((Get-ItemProperty -LiteralPath $key).InstallLocation -ne $directory) {
        throw 'Reinstall did not reuse the existing location.'
    }
    Run-Checked $uninstaller '/S'
    if ((Test-Path -LiteralPath $key) -or (Test-Path -LiteralPath $shortcut) -or
        (Get-ChildItem -LiteralPath $directory -Force | Select-Object -ExpandProperty Name) -cne 'keep.txt') {
        throw 'Uninstall did not remove the installed items or preserve the existing file.'
    }
    Write-Host 'Mocon install, launch, reinstall, and uninstall passed.'
} finally {
    $env:MOCON_HOME = $savedMoconHome
    if (Test-Path -LiteralPath $uninstaller) { Run-Checked $uninstaller '/S' }
    if (Test-Path -LiteralPath $marker) { Remove-Item -LiteralPath $marker }
    if ((Test-Path -LiteralPath $directory) -and -not (Get-ChildItem -LiteralPath $directory -Force)) {
        Remove-Item -LiteralPath $directory
    }
}
