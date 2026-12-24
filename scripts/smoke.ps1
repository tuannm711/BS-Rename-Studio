# Runs the real release exe and the real installer, and checks the files on disk.
# Meant for CI (a throwaway Windows machine): it installs and uninstalls the app
# for the current user. Needs PowerShell 7.
#   pwsh scripts/smoke.ps1 -Dist <release files> -MakeDemo <make_demo.exe> -OpenGL <Mesa DLLs> -Old <setup.exe and portable.exe of v0.1.0> -Shots <folder>
param(
    [Parameter(Mandatory)][string]$Dist,
    [Parameter(Mandatory)][string]$MakeDemo,
    [string]$OpenGL,   # software OpenGL for machines without a GPU
    [Parameter(Mandatory)][string]$Old,
    [Parameter(Mandatory)][string]$Shots
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$Setup = (Resolve-Path (Join-Path $Dist 'BSRenameStudio-*-setup.exe')).Path
$srs = (Resolve-Path (Join-Path $Dist 'srs-*.exe')).Path
$portable = (Resolve-Path (Join-Path $Dist 'BSRenameStudio-*-portable.exe')).Path
$Old = (Resolve-Path $Old).Path
$Shots = (New-Item -ItemType Directory $Shots -Force).FullName
if ($OpenGL) { $OpenGL = (Resolve-Path $OpenGL).Path }
$work = Join-Path ([IO.Path]::GetTempPath()) "srs smoke $PID"   # with spaces on purpose
$demo = Join-Path $work 'demo'
$photos = Join-Path $demo 'Ảnh Huế'
# Under its usual process name, in a folder of its own
$exe = Join-Path $work 'app\BSRenameStudio.exe'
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

# Start $file (exe, associated document or a script that starts it), let it play $steps, wait for it to close.
function Play($name, $file, $arguments, $steps) {
    $env:SRS_SHOT_DIR = Join-Path $Shots $name
    $env:SRS_SHOTS = $steps
    $before = @(Get-Process BSRenameStudio -ErrorAction SilentlyContinue).Count
    Assert ($before -eq 0) "no other instance before '$name'"
    if ($file -is [scriptblock]) { & $file } elseif ($arguments) { Start-Process $file -ArgumentList $arguments } else { Start-Process $file }
    $deadline = (Get-Date).AddSeconds(90)
    Start-Sleep 2
    while (Get-Process BSRenameStudio -ErrorAction SilentlyContinue) {
        if ((Get-Date) -gt $deadline) { Show-Desktop $name; Get-Process BSRenameStudio | Stop-Process -Force; throw "FAILED: '$name' did not finish" }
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

Write-Host '--- move into folders, then undo'
Play 'move' $exe "`"$photos`"" 'movedemo,review,run,close,metadata,select'
Assert (@(Get-ChildItem (Join-Path $photos '2024\05') -Filter '*.jpg').Count -eq 10) '10 photos moved into 2024\05'
Play 'move-undo' $exe $null 'history,histundo,confirm,close,history'
Assert ((Names) -ceq $original) 'undo brought every file back'
Assert (-not (Test-Path (Join-Path $photos '2024'))) 'undo removed the folders it had created'

Write-Host '--- command line'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
function Srs { $o = & $srs @args 2>$null; $script:code = $LASTEXITCODE; $o -join "`n" }
$rules = '--preset', 'sys.photo-date', '--input', $photos
$v = Srs preview @rules --json | ConvertFrom-Json
Assert ($code -eq 0 -and $v.dry_run -and $v.counts.to_change -ge 10) "preview: $($v.counts.to_change) changes"
Assert ((Names) -ceq $original) 'preview changed nothing'
$v = Srs rename @rules --yes --skip-errors --json | ConvertFrom-Json
Assert ($code -in 0, 2 -and $v.run.done -ge 10) "rename: $($v.run.done) done, exit code $code"
Assert ((Names) -cne $original) 'files renamed'
Assert ((Srs history) -match $v.run.run_id) 'history lists the run'
$u = Srs undo $v.run.run_id --yes --json | ConvertFrom-Json
Assert ($code -eq 0 -and $u.run.done -eq $v.run.done -and (Names) -ceq $original) 'undo restored every name'
Srs rename --yes | Out-Null
Assert ($code -eq 1) 'a wrong command line is refused'

Write-Host '--- install, open a .srsw through its association, uninstall'
$env:SRS_DATA_DIR = $null
function UserPath { (Get-Item HKCU:\Environment).GetValue('Path', '', 'DoNotExpandEnvironmentNames') }
$pathBefore = UserPath
$p = Start-Process $Setup -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /LANG=vi /TASKS="explorermenu,addtopath"' -Wait -PassThru
Assert ($p.ExitCode -eq 0) 'silent install'
$app = Join-Path $env:LOCALAPPDATA 'Programs\BS Rename Studio'
Assert (Test-Path "$app\BSRenameStudio.exe") 'installed for the current user'
if ($OpenGL) { Copy-Item "$OpenGL\*.dll" $app }
Assert ((UserPath) -eq (($pathBefore.TrimEnd(';'), $app | Where-Object { $_ }) -join ';')) 'program folder added to PATH'
Assert ((& "$app\srs.exe" --version) -eq "srs $version") 'srs.exe installed'
$menus = '*', 'Directory' | ForEach-Object { "Software\Classes\$_\shell\SmartRenameStudio" }
foreach ($m in $menus) {
    $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($m)
    Assert ($k -and $k.GetValue('') -eq 'Đổi tên bằng BS Rename Studio') "Explorer menu: $m"
}

Write-Host '--- 100 files selected in Explorer open one window'
$many = Join-Path $work 'nhiều file'
New-Item -ItemType Directory $many | Out-Null
1..100 | ForEach-Object { Set-Content (Join-Path $many ('{0:000}.txt' -f $_)) $_ }
Play 'explorer' { (New-Object -ComObject Shell.Application).NameSpace($many).Items().InvokeVerbEx('SmartRenameStudio') } $null 'files=100,quickdemo,settings'
Play 'workspace' (Join-Path $Shots 'rename\demo.srsw') $null 'review,run,close'
Assert (@(Get-ChildItem $photos -Recurse -Filter 'Hue_*').Count -eq 10) 'the workspace opened with its rules and renamed 10 photos'
$journal = Join-Path $env:APPDATA 'SmartRename\journal'
Assert (@(Get-ChildItem $journal -Filter *.jsonl).Count -eq 1) 'run journalled in %APPDATA%'

Write-Host '--- one-click update from a stand-in for GitHub'
$new = '99.0.0'
$site = Join-Path $work 'site'
$files = (New-Item -ItemType Directory "$site\download\v$new" -Force).FullName
Copy-Item $Setup "$files\BSRenameStudio-$new-setup.exe"
# The same program with a tail, to tell it from the one it replaces
[IO.File]::WriteAllBytes("$files\BSRenameStudio-$new-portable.exe", [IO.File]::ReadAllBytes($portable) + [byte[]](1..64))
# As package.ps1 does, for v0.1.0
foreach ($kind in 'setup', 'portable') { Copy-Item "$files\BSRenameStudio-$new-$kind.exe" "$files\SmartRenameStudio-$new-$kind.exe" }
Get-ChildItem $files -Filter *.exe | ForEach-Object { "$((Get-FileHash $_).Hash.ToLower())  $($_.Name)" } | Set-Content "$files\SHA256SUMS.txt"
@{ tag_name = "v$new"; assets = @(Get-ChildItem $files | ForEach-Object { @{ name = $_.Name } }) } | ConvertTo-Json | Set-Content "$site\latest"
$port = 18000 + $PID % 1000
$server = Start-Process python -ArgumentList '-m', 'http.server', $port, '--bind', '127.0.0.1', '--directory', "`"$site`"" -PassThru -WindowStyle Hidden
function Update($name, $program) {
    $env:SRS_SHOT_DIR = Join-Path $Shots $name
    $env:SRS_SHOTS = 'settings,update'
    $env:SRS_UPDATE_URL = "http://127.0.0.1:$port"
    $first = Start-Process $program -PassThru
    if (-not $first.WaitForExit(60000)) { Show-Desktop $name; throw "FAILED: '$name' did not close" }
    for ($i = 0; $i -lt 200; $i++) {
        $next = Get-Process BSRenameStudio, SmartRenameStudio -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $first.Id -and $_.MainWindowHandle -ne 0 }
        if ($next) { break }
        Start-Sleep -Milliseconds 300
    }
    if (-not $next) { Show-Desktop $name }
    Assert $next "'$name' opened the app again"
    # It cleans up after the update.
    for ($i = 0; $i -lt 60 -and ((Test-Path "$program.srs-old") -or (Test-Path "$env:SRS_DATA_DIR\update")); $i++) { Start-Sleep -Milliseconds 300 }
    Stop-Process $next -Force
    $next.WaitForExit()
    $env:SRS_SHOTS = $env:SRS_SHOT_DIR = $env:SRS_UPDATE_URL = $null
}
try {
    for ($i = 0; $i -lt 50; $i++) { try { Invoke-WebRequest "http://127.0.0.1:$port/latest" | Out-Null; break } catch { Start-Sleep -Milliseconds 200 } }
    $env:SRS_DATA_DIR = Join-Path $work 'data update'
    Update 'update-portable' $exe
    Assert ((Get-FileHash $exe).Hash -eq (Get-FileHash "$files\BSRenameStudio-$new-portable.exe").Hash) 'the portable exe is the new one'
    Assert (@(Get-ChildItem (Split-Path $exe) -Filter '*.srs-*').Count -eq 0) 'the old exe is gone'
    # Broken on purpose: the update has to put it back
    Set-Content "$app\srs.exe" 'old'
    Update 'update-installed' "$app\BSRenameStudio.exe"
    Assert ((& "$app\srs.exe" --version) -eq "srs $version") 'the installer replaced the installed files'
    Assert (-not (Test-Path (Join-Path $env:SRS_DATA_DIR 'update'))) 'the downloaded installer is gone'
    foreach ($m in $menus) { Assert ([Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($m)) "the update kept the menu: $m" }

    Write-Host '--- uninstall'
    function Uninstall {
        if ($OpenGL) { Get-ChildItem "$OpenGL\*.dll" | ForEach-Object { Remove-Item (Join-Path $app $_.Name) } }
        Start-Process "$app\unins000.exe" -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait
        for ($i = 0; $i -lt 50 -and (Test-Path $app); $i++) { Start-Sleep -Milliseconds 200 }
        Assert (-not (Test-Path $app)) 'uninstall removed the program folder'
        Assert (-not (Test-Path 'HKCU:\Software\Classes\SmartRenameStudio.Workspace')) 'uninstall removed the file association'
        foreach ($m in $menus) { Assert (-not [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($m)) "uninstall removed the menu: $m" }
        Assert ((UserPath).TrimEnd(';') -eq $pathBefore.TrimEnd(';')) 'uninstall restored PATH'
        Assert (@(Get-ChildItem $journal -Filter *.jsonl).Count -eq 1) 'uninstall kept the user''s journals'
    }
    Uninstall

    Write-Host '--- v0.1.0, called Smart Rename Studio, updates itself to this version'
    $oldExe = Join-Path $work 'old app\SmartRenameStudio.exe'
    New-Item -ItemType Directory (Split-Path $oldExe) | Out-Null
    Copy-Item "$Old\portable.exe" $oldExe
    if ($OpenGL) { Copy-Item "$OpenGL\*.dll" (Split-Path $oldExe) }
    Update 'old-portable' $oldExe
    Assert ((Get-FileHash $oldExe).Hash -eq (Get-FileHash "$files\BSRenameStudio-$new-portable.exe").Hash) 'the old portable exe is the new one'
    $p = Start-Process "$Old\setup.exe" -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /LANG=en /TASKS="explorermenu,desktopicon,addtopath"' -Wait -PassThru
    Assert ($p.ExitCode -eq 0) 'v0.1.0 installed'
    $app = Join-Path $env:LOCALAPPDATA 'Programs\Smart Rename Studio'
    if ($OpenGL) { Copy-Item "$OpenGL\*.dll" $app }
    Update 'old-installed' "$app\SmartRenameStudio.exe"
    Assert ((Test-Path "$app\BSRenameStudio.exe") -and -not (Test-Path "$app\SmartRenameStudio.exe")) 'the program has its new name'
    foreach ($m in $menus) {
        $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($m)
        Assert ($k.GetValue('') -eq 'Rename with BS Rename Studio' -and $k.OpenSubKey('command').GetValue('') -like "*\BSRenameStudio.exe*") "the menu has the new name: $m"
    }
    $open = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Software\Classes\SmartRenameStudio.Workspace\shell\open\command').GetValue('')
    Assert ($open -like '*\BSRenameStudio.exe*') '.srsw files open with the new program'
    foreach ($d in 'Programs', 'Desktop') {
        $d = [Environment]::GetFolderPath($d)
        $links = (Get-ChildItem $d -Recurse -Filter '*Rename Studio.lnk').Name -join ', '
        Assert ($links -eq 'BS Rename Studio.lnk') "one shortcut in ${d}: $links"
    }
    $entries = @(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' | Where-Object DisplayName -like '*Rename Studio*')
    Assert ($entries.Count -eq 1 -and $entries[0].DisplayName -like 'BS Rename Studio*') 'one entry in Installed apps'
    $env:SRS_DATA_DIR = $null
    Uninstall
} finally {
    Stop-Process $server -Force
    $env:SRS_DATA_DIR = $null
}
Write-Host 'All smoke checks passed.'
