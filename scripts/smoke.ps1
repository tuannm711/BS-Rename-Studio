# Runs the real release exe and the real installer, and checks the files on disk.
# Meant for CI (a throwaway Windows machine): it installs and uninstalls the app
# for the current user. Needs PowerShell 7.
#   pwsh scripts/smoke.ps1 -Dist <release files> -MakeDemo <make_demo.exe> -OpenGL <Mesa DLLs> -Shots <folder>
param(
    [Parameter(Mandatory)][string]$Dist,
    [Parameter(Mandatory)][string]$MakeDemo,
    [string]$OpenGL,   # software OpenGL for machines without a GPU
    [Parameter(Mandatory)][string]$Shots
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$Setup = (Resolve-Path (Join-Path $Dist '*-setup.exe')).Path
$portable = (Resolve-Path (Join-Path $Dist '*-portable.exe')).Path
$Shots = (New-Item -ItemType Directory $Shots -Force).FullName
if ($OpenGL) { $OpenGL = (Resolve-Path $OpenGL).Path }
$work = Join-Path ([IO.Path]::GetTempPath()) "srs smoke $PID"   # with spaces on purpose
$demo = Join-Path $work 'demo'
$photos = Join-Path $demo 'Ảnh Huế'
# Under its usual process name, in a folder of its own
$exe = Join-Path $work 'app\SmartRenameStudio.exe'
New-Item -ItemType Directory (Split-Path $exe), $demo -Force | Out-Null
Copy-Item $portable $exe

function Assert($ok, $what) { if (-not $ok) { throw "FAILED: $what" }; Write-Host "ok: $what" }
function Names { (Get-ChildItem $photos -Recurse -File | ForEach-Object { [IO.Path]::GetRelativePath($photos, $_.FullName) } | Sort-Object) -join "`n" }

# What was on screen when something went wrong: open windows and a picture.
function Show-Desktop($name) {
    Get-Process | Where-Object MainWindowTitle | Format-Table Id, ProcessName, Responding, CPU, MainWindowTitle -AutoSize | Out-String | Write-Host
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $b = [Windows.Forms.SystemInformation]::VirtualScreen
    $bmp = [Drawing.Bitmap]::new($b.Width, $b.Height)
    [Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
    $bmp.Save((Join-Path $Shots "failed-$name.png"))
}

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
        if ((Get-Date) -gt $deadline) { Show-Desktop $name; Get-Process SmartRenameStudio | Stop-Process -Force; throw "FAILED: '$name' did not finish" }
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
& $MakeDemo $demo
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
