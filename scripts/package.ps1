# Turns target/release into the files of a release, in dist/.
#   pwsh scripts/package.ps1 [-Sign]
# With -Sign every program is signed (see sign.ps1), including the uninstaller,
# and the script fails if one is not.
param([switch]$Sign)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$programs = 'target\release\BSRenameStudio.exe', 'target\release\srs.exe'
if ($Sign) { & "$PSScriptRoot\sign.ps1" @programs }

$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
if (-not (Test-Path $iscc)) { choco install innosetup --version 6.4.3 -y --no-progress }
$options = @('/Qp', "/DAppVersion=$version")
if ($Sign) { $options += '/DSign', "/Ssrs=pwsh -NoProfile -File `$q$PSScriptRoot\sign.ps1`$q `$f" }
& $iscc @options installer\BSRenameStudio.iss
if ($LASTEXITCODE -ne 0) { throw 'ISCC failed' }

New-Item -ItemType Directory dist -Force | Out-Null
Copy-Item target\release\BSRenameStudio.exe "dist\BSRenameStudio-$version-portable.exe"
Copy-Item target\release\srs.exe "dist\srs-$version.exe"
Copy-Item "target\installer\BSRenameStudio-$version-setup.exe" dist
# v0.1.0 updates itself only from files with the name the app had then (UPD-8).
foreach ($kind in 'setup', 'portable') { Copy-Item "dist\BSRenameStudio-$version-$kind.exe" "dist\SmartRenameStudio-$version-$kind.exe" }
Copy-Item target\release\THIRD-PARTY-LICENSES.txt dist
if ($Sign) {
    foreach ($f in Get-ChildItem dist\*.exe) {
        $s = Get-AuthenticodeSignature $f
        if ($s.Status -ne 'Valid' -or -not $s.TimeStamperCertificate) { throw "$($f.Name) is not signed: $($s.Status)" }
    }
}
Get-ChildItem dist -Exclude SHA256SUMS.txt | ForEach-Object { "$((Get-FileHash $_ -Algorithm SHA256).Hash.ToLower())  $($_.Name)" } | Tee-Object -Variable sums
$sums | Set-Content dist\SHA256SUMS.txt
