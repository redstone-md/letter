# Prints what Letter needs on Windows, in the demo and with invented mail.
# Usage: measure.ps1 <letter.exe> <name of the variant> <measures for LETTER_TRIAL>
param([string]$Program, [string]$Variant, [string]$Trial = '', [int]$Boxes = 12, [int]$Mails = 2000)
$ErrorActionPreference = 'Stop'
Add-Type -Path "$PSScriptRoot/Probe.cs"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
if (-not $Program) {
    # Only a trial of this script.
    $self = Get-Process -Id $PID
    [Probe]::Read($self) | Format-List | Out-String | Write-Host
    Write-Host ([Probe]::Map($self))
    exit 0
}
$env:LETTER_TRIAL = $Trial
$env:LETTER_LOG = 'info'
$rows = [System.Collections.Generic.List[string]]::new()
$pictures = New-Item -ItemType Directory -Force "$PWD/result"

function Add-Row([string]$State, $Before, $Now) {
    $seconds = ($Now.At - $Before.At).TotalSeconds
    $cpu = 100 * ($Now.Cpu - $Before.Cpu) / $seconds
    $row = '| {0} | {1} | {2:0} | {3:0} | {4:0} | {5} | {6} | {7:0.00} | {8:0.0} | {9:0.0} | {10:0} |' -f $Variant, $State, $Now.PrivateSet, $Now.Set, $Now.PrivateBytes, $Now.Handles, $Now.Threads, $cpu, $Now.Cpu, ($Now.Written - $Before.Written), $Now.Written
    $rows.Add($row)
    Write-Host $row
    Write-Host "  busy: $([Probe]::Busy($Before, $Now))"
}

# Readings after so many seconds in this state, each compared with the one before.
function Watch-State([string]$State, [int[]]$After, [switch]$Map) {
    $begin = Get-Date
    $before = [Probe]::Read($script:letter)
    foreach ($seconds in $After) {
        Start-Sleep -Milliseconds ([Math]::Max(1, ($begin.AddSeconds($seconds) - (Get-Date)).TotalMilliseconds))
        $now = [Probe]::Read($script:letter)
        Add-Row "$State, $seconds s" $before $now
        $before = $now
    }
    if ($Map) { Write-Host ([Probe]::Map($script:letter)) }
}

function Save-Picture([string]$Name) {
    try {
        $screen = [System.Windows.Forms.SystemInformation]::VirtualScreen
        $image = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height)
        [System.Drawing.Graphics]::FromImage($image).CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
        $image.Save("$pictures/$Variant-$Name.png", [System.Drawing.Imaging.ImageFormat]::Png)
    } catch { Write-Host "no picture: $_" }
}

function Start-Letter([string[]]$With) {
    $script:letter = if ($With) { Start-Process $Program -ArgumentList $With -PassThru } else { Start-Process $Program -PassThru }
    $null = $script:letter.Handle
    for ($i = 0; $i -lt 100 -and '--background' -notin $With; $i++) {
        Start-Sleep -Milliseconds 100
        $script:letter.Refresh()
        if ($script:letter.MainWindowHandle -ne 0) { break }
    }
    $script:window = $script:letter.MainWindowHandle
    Write-Host "window $($script:window)"
}

function Stop-Letter {
    if (-not $script:letter.HasExited) { & "$(Split-Path $Program)/letter-cli.exe" quit; $null = $script:letter.WaitForExit(20000) }
    if (-not $script:letter.HasExited) { Stop-Process -Id $script:letter.Id; $script:letter.WaitForExit() }
}

Get-CimInstance Win32_VideoController | Format-Table Name, AdapterRAM, CurrentHorizontalResolution, CurrentVerticalResolution | Out-String | Write-Host

Write-Host '::group::demo'
Start-Letter '--demo'
Watch-State 'demo, window' 30, 60, 180 -Map
Save-Picture 'demo'
$null = [Probe]::ShowWindow($window, 6)
Watch-State 'demo, minimised' 30, 60 -Map
Stop-Process -Id $letter.Id
Write-Host '::endgroup::'

$port = 23143
$env:LETTER_HOME = "$env:RUNNER_TEMP\letter-home"
python "$PSScriptRoot/imap.py" $port $Boxes $Mails $env:LETTER_HOME
0..($Boxes - 1) | ForEach-Object {
    $key = "account:box$_@mail$_.example"
    $null = cmdkey "/generic:$key.md.redstone.letter" "/user:$key" /pass:invented
}
$server = Start-Process python -ArgumentList "$PSScriptRoot/imap.py", $port, $Boxes, $Mails -PassThru -RedirectStandardError "$pictures/$Variant-imap.log"

Write-Host '::group::first reading'
Start-Letter
$start = $before = [Probe]::Read($letter)
$highest = 0; $sum = 0; $count = 0; $calm = 0
while ($calm -lt 4 -and ((Get-Date).ToUniversalTime() - $start.At).TotalSeconds -lt 1200) {
    Start-Sleep -Seconds 10
    $now = [Probe]::Read($letter)
    $count++
    $sum += $now.PrivateSet
    $highest = [Math]::Max($highest, $now.PrivateSet)
    if ($count % 3 -eq 0) { Write-Host ('{0:0} s: {1:0} MB private set, {2:0} MB private bytes, {3:0} s CPU, {4:0} MB written' -f ($now.At - $start.At).TotalSeconds, $now.PrivateSet, $now.PrivateBytes, $now.Cpu, $now.Written) }
    $isCalm = ($now.Cpu - $before.Cpu) / ($now.At - $before.At).TotalSeconds -lt 0.05
    $calm = if ($isCalm) { $calm + 1 } else { 0 }
    $before = $now
}
Add-Row 'first reading, all of it' $start $before
$rows.Add(('| {0} | first reading, highest {1:0}, mean {2:0} | | | highest {3:0} | | | | | | |' -f $Variant, $highest, ($sum / $count), $before.PeakPrivate))
Save-Picture 'read'
Watch-State 'after it, window' 60, 180 -Map
$null = [Probe]::PostMessageW($window, 0x10, [UIntPtr]::Zero, [IntPtr]::Zero)
Watch-State 'after it, closed' 30, 60, 180 -Map
Stop-Letter
python -c "import sqlite3,sys; print('mails:', sqlite3.connect(sys.argv[1]).execute('select count(*), sum(stage>0), sum(analysis=0) from messages').fetchone())" "$env:LETTER_HOME\data\mail.sqlite3"
Write-Host '::endgroup::'

Write-Host '::group::next start'
Start-Letter
Watch-State 'next start, window' 30, 60, 180 -Map
Save-Picture 'next'
$null = [Probe]::ShowWindow($window, 6)
Watch-State 'next start, minimised' 30, 60, 180 -Map
$null = [Probe]::ShowWindow($window, 9)
Start-Sleep -Seconds 3
$null = [Probe]::PostMessageW($window, 0x10, [UIntPtr]::Zero, [IntPtr]::Zero)
Watch-State 'next start, closed' 30, 60, 180 -Map
# A second start asks the first one for its window.
Start-Process $Program -Wait
Watch-State 'window opened again' 30, 60 -Map
Save-Picture 'again'
Stop-Letter
Write-Host '::endgroup::'

Write-Host '::group::start in the background'
Start-Letter '--background'
Watch-State 'start in the background' 30, 60, 180 -Map
Stop-Letter
Write-Host '::endgroup::'

Stop-Process -Id $server.Id
Get-Content "$pictures/$Variant-imap.log" -Tail 20
Get-ChildItem $env:LETTER_HOME -Recurse -Filter letter*.log | Get-Content | Select-Object -Last 60
$head = '| Variant | State | Private set MB | Working set MB | Private bytes MB | Handles | Threads | CPU %, of one core | CPU s | Written MB in it | Written MB |'
$table = @($head, ('|---' * 11 + '|')) + $rows
$table | Tee-Object "$pictures/$Variant.md" -Append | Write-Host
$table | Add-Content $env:GITHUB_STEP_SUMMARY
