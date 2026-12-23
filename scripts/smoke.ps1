# Runs the real release exe and the real installer, and checks the files on disk.
# Meant for CI (a throwaway Windows machine): it installs and uninstalls the app
# for the current user. Needs PowerShell 7.
#   pwsh scripts/smoke.ps1 -Setup <setup.exe> -OpenGL <folder with Mesa DLLs> -Shots <folder>
param(
    [Parameter(Mandatory)][string]$Setup,
    [string]$OpenGL,   # software OpenGL for machines without a GPU
    [Parameter(Mandatory)][string]$Shots
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$exe = Join-Path $root 'target\release\SmartRenameStudio.exe'
$work = Join-Path ([IO.Path]::GetTempPath()) "srs smoke $PID"   # with spaces on purpose
$demo = Join-Path $work 'demo'
$photos = Join-Path $demo 'Ảnh Huế'

function Assert($ok, $what) { if (-not $ok) { throw "FAILED: $what" }; Write-Host "ok: $what" }
function Names { (Get-ChildItem $photos -Recurse -File | ForEach-Object { [IO.Path]::GetRelativePath($photos, $_.FullName) } | Sort-Object) -join "`n" }

# Start $file (exe or associated document), let it play $steps, wait for it to close.
function Play($name, $file, $arguments, $steps) {
    $env:SRS_SHOT_DIR = Join-Path $Shots $name
    $env:SRS_SHOTS = $steps
    $before = @(Get-Process SmartRenameStudio -ErrorAction SilentlyContinue).Count
    Assert ($before -eq 0) "no other instance before '$name'"
    if ($arguments) { Start-Process $file -ArgumentList $arguments } else { Start-Process $file }
    $deadline = (Get-Date).AddSeconds(90)
    Start-Sleep 2
    while (Get-Process SmartRenameStudio -ErrorAction SilentlyContinue) {
        if ((Get-Date) -gt $deadline) { Get-Process SmartRenameStudio | Stop-Process -Force; throw "FAILED: '$name' did not finish" }
        Start-Sleep -Milliseconds 300
    }
    $want = $steps.Split(',').Count
    $got = @(Get-ChildItem $env:SRS_SHOT_DIR -Filter *.png -ErrorAction SilentlyContinue).Count
    Assert ($got -eq $want) "'$name' played $got of $want steps"
}

Write-Host '--- exe'
$text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exe))
Assert ($text -notmatch '(?i)vcruntime140|msvcp140') 'no Visual C++ redistributable needed'
$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
Assert ((Get-Item $exe).VersionInfo.ProductVersion -like "$version*") "version information is $version"
if ($OpenGL) { Copy-Item "$OpenGL\*.dll" (Split-Path $exe) }

Write-Host '--- rename, then undo from History in a second process'
New-Item -ItemType Directory $demo -Force | Out-Null
Push-Location $root
cargo run -q --release --locked -p srs-core --example make_demo -- $demo
Pop-Location
Assert ($LASTEXITCODE -eq 0) 'demo data'
$original = Names
$env:SRS_DATA_DIR = Join-Path $work 'data'
Play 'rename' $exe "`"$photos`"" 'quickdemo,savews,review,run,close,settings,en,vi'
Assert (@(Get-ChildItem $photos -Recurse -Filter 'Hue_*').Count -eq 10) 'folder argument opened and 10 photos renamed'
Assert (@(Get-ChildItem $photos -Recurse -Force -Filter '.srs-stage-*').Count -eq 0) 'no temporary names left'
Play 'undo' $exe $null 'history,histundo,confirm,close,history'
Assert ((Names) -ceq $original) 'undo restored every name'

Write-Host '--- install, open a .srsw through its association, uninstall'
$env:SRS_DATA_DIR = $null
$p = Start-Process $Setup -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER' -Wait -PassThru
Assert ($p.ExitCode -eq 0) 'silent install'
$app = Join-Path $env:LOCALAPPDATA 'Programs\Smart Rename Studio'
Assert (Test-Path "$app\SmartRenameStudio.exe") 'installed for the current user'
if ($OpenGL) { Copy-Item "$OpenGL\*.dll" $app }
Play 'workspace' (Join-Path $Shots 'rename\demo.srsw') $null 'review,run,close'
Assert (@(Get-ChildItem $photos -Recurse -Filter 'Hue_*').Count -eq 10) 'the workspace opened with its rules and renamed 10 photos'
$journal = Join-Path $env:APPDATA 'SmartRename\journal'
Assert (@(Get-ChildItem $journal -Filter *.jsonl).Count -eq 1) 'run journalled in %APPDATA%'
if ($OpenGL) { Get-ChildItem "$OpenGL\*.dll" | ForEach-Object { Remove-Item (Join-Path $app $_.Name) } }
Start-Process "$app\unins000.exe" -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait
for ($i = 0; $i -lt 50 -and (Test-Path $app); $i++) { Start-Sleep -Milliseconds 200 }
Assert (-not (Test-Path $app)) 'uninstall removed the program folder'
Assert (-not (Test-Path 'HKCU:\Software\Classes\SmartRenameStudio.Workspace')) 'uninstall removed the file association'
Assert (@(Get-ChildItem $journal -Filter *.jsonl).Count -eq 1) 'uninstall kept the user''s journals'
Write-Host 'All smoke checks passed.'
