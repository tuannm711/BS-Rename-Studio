# Signs files with the certificate in SIGN_PFX_BASE64 / SIGN_PFX_PASSWORD (GitHub
# secrets), with a timestamp so the signature outlives the certificate, and checks
# the result. To use a cloud signing service, replace the signtool call.
#   pwsh scripts/sign.ps1 <file>...
param([Parameter(Mandatory, ValueFromRemainingArguments)][string[]]$Files)
$ErrorActionPreference = 'Stop'
if (-not $env:SIGN_PFX_BASE64) { throw 'SIGN_PFX_BASE64 is not set' }
$tool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\signtool.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $tool) { throw 'signtool.exe not found (Windows SDK)' }
$server = if ($env:SIGN_TIMESTAMP_URL) { $env:SIGN_TIMESTAMP_URL } else { 'http://timestamp.digicert.com' }
$pfx = Join-Path ([IO.Path]::GetTempPath()) "$([guid]::NewGuid()).pfx"
try {
    [IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($env:SIGN_PFX_BASE64))
    foreach ($f in $Files) {
        for ($try = 1; ; $try++) {
            & $tool.FullName sign /q /f $pfx /p "$env:SIGN_PFX_PASSWORD" /fd sha256 /tr $server /td sha256 /d 'Smart Rename Studio' $f
            if ($LASTEXITCODE -eq 0) { break }
            if ($try -eq 4) { throw "could not sign $f" }
            Start-Sleep (5 * $try)   # timestamp servers are sometimes busy
        }
    }
} finally {
    Remove-Item $pfx -ErrorAction SilentlyContinue
}
foreach ($f in $Files) {
    $s = Get-AuthenticodeSignature $f
    if ($s.Status -ne 'Valid' -or -not $s.TimeStamperCertificate) { throw "$f is not properly signed: $($s.Status) $($s.StatusMessage)" }
    Write-Host "signed: $f"
}
