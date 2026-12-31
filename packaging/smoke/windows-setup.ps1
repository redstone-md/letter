# Installs Letter as its users do: new, over a running Letter, for all users, and
# removes it again. It stops at the first thing that is not as it should be, and
# it changes the computer, so it is for a machine that is thrown away.
# Usage: packaging/smoke/windows-setup.ps1 <path of the setup> <version> <folder for pictures>
param(
    [Parameter(Mandatory)][string]$Setup,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$Pictures
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms

$quiet = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
$data = Join-Path $env:LOCALAPPDATA 'Redstone\Letter\data'
$places = @{
    CURRENTUSER = @{ App = "$env:LOCALAPPDATA\Programs\Letter"; Hive = 'HKCU:'; Paths = 'User'
        Menu = [Environment]::GetFolderPath('Programs'); Desktop = [Environment]::GetFolderPath('Desktop') }
    ALLUSERS    = @{ App = "$env:ProgramFiles\Letter"; Hive = 'HKLM:'; Paths = 'Machine'
        Menu = [Environment]::GetFolderPath('CommonPrograms'); Desktop = [Environment]::GetFolderPath('CommonDesktopDirectory') }
}

function Assert([bool]$IsRight, [string]$Wish) {
    if (-not $IsRight) {
        Write-Host "::error::$Wish"
        exit 1
    }
    Write-Host "ok: $Wish"
}

# `Start-Process -Wait` would also wait for the Letter that the setup opens again.
function Get-Code([string]$Program, [string[]]$Arguments) {
    $run = Start-Process $Program -ArgumentList $Arguments -PassThru
    # Without this the code is lost.
    $null = $run.Handle
    if (-not $run.WaitForExit(240000)) { return 'none after four minutes' }
    $run.ExitCode
}

function Install([string]$For, [string]$Tasks) {
    $log = Join-Path $Pictures 'setup.log'
    $code = Get-Code $Setup ($quiet + "/$For", "/TASKS=$Tasks", "/LOG=`"$log`"")
    if ($code -ne 0) { Get-Content $log | Write-Host }
    Assert ($code -eq 0) "the setup ends well for $For, code $code"
    $told = & "$($places[$For].App)\letter-cli.exe" --version
    Assert ($told -eq "letter $Version") "the installed program says 'letter $Version', it said '$told'"
    Assert (Test-Path "$($places[$For].App)\letter-translator.exe") 'the program that translates is there'
}

# Everything that the setup puts on the computer.
function Find-Traces([string]$For) {
    $place = $places[$For]
    $hive = $place.Hive
    @(
        $place.App, "$($place.Menu)\Letter.lnk", "$($place.Desktop)\Letter.lnk"
        "$hive\Software\Classes\Letter.mailto", "$hive\Software\Clients\Mail\Letter"
        "$hive\Software\Microsoft\Windows\CurrentVersion\App Paths\letter.exe"
        "$hive\Software\Microsoft\Windows\CurrentVersion\App Paths\letter-cli.exe"
        "$hive\Software\Microsoft\Windows\CurrentVersion\Uninstall\md.redstone.letter_is1"
    ) | Where-Object { Test-Path $_ }
    if (Get-ItemProperty "$hive\Software\RegisteredApplications" -Name Letter -ErrorAction SilentlyContinue) { 'the program for mail' }
    if ([Environment]::GetEnvironmentVariable('Path', $place.Paths) -like "*$($place.App)*") { 'Path' }
}

function Uninstall([string]$For, [string[]]$Also = @()) {
    $code = Get-Code "$($places[$For].App)\unins000.exe" ($quiet + $Also)
    Assert ($code -eq 0) "the removal ends well for $For, code $code"
    # The program that removes deletes itself a moment after its end.
    for ($i = 0; $i -lt 30 -and (Test-Path $places[$For].App); $i++) { Start-Sleep -Seconds 1 }
    $left = @(Find-Traces $For)
    Assert ($left.Count -eq 0) "nothing of the setup is left for $For, there is: $($left -join ', ')"
}

# As an AI program does: `letter mcp` with pipes that stay open.
function Start-Guest {
    $settings = Join-Path $env:APPDATA 'Redstone\Letter\config\settings.toml'
    $null = New-Item -ItemType Directory -Force (Split-Path $settings)
    $kept = @(if (Test-Path $settings) { Get-Content $settings | Where-Object { $_ -notmatch '^mcp-server' } })
    Set-Content $settings (@('mcp-server = true') + $kept)
    $start = [System.Diagnostics.ProcessStartInfo]::new("$($places.CURRENTUSER.App)\letter.exe", 'mcp')
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $start.RedirectStandardOutput = $true
    $guest = [System.Diagnostics.Process]::Start($start)
    Start-Sleep -Seconds 3
    Assert (-not $guest.HasExited) 'letter mcp serves'
    $guest
}

function Find-Letter { Get-Process letter -ErrorAction SilentlyContinue | Where-Object Path -like "$($places.CURRENTUSER.App)*" }

# The first page, for people to look at. No picture is no failure.
$wizard = Start-Process $Setup -ArgumentList '/CURRENTUSER', '/LANG=en' -PassThru
Start-Sleep -Seconds 10
try {
    $screen = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $image = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height)
    [System.Drawing.Graphics]::FromImage($image).CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
    $image.Save((Join-Path $Pictures 'setup.png'), [System.Drawing.Imaging.ImageFormat]::Png)
} catch {
    Write-Host "::warning::no picture of the setup: $_"
}
taskkill /T /F /PID $wizard.Id | Out-Null

Write-Host '--- new'
Install CURRENTUSER 'desktopicon,terminal'
Assert (@(Find-Traces CURRENTUSER).Count -eq 10) 'the setup leaves all that it promises'
& "$PSScriptRoot\windows.ps1" "$($places.CURRENTUSER.App)\letter.exe" (Join-Path $Pictures 'installed.png')
if ($LASTEXITCODE) { exit 1 }

Write-Host '--- over a running Letter'
$letter = Start-Process "$($places.CURRENTUSER.App)\letter.exe" -ArgumentList '--background' -PassThru
# Something of the user, which no update may delete.
$foreign = "$($places.CURRENTUSER.App)\licences\mine.txt"
Set-Content $foreign 'mine'
Start-Sleep -Seconds 15
Assert (-not $letter.HasExited) 'Letter runs beside the clock'
$guest = Start-Guest
Install CURRENTUSER 'desktopicon,terminal'
Assert $letter.HasExited 'the running Letter ended when the setup asked'
Assert $guest.HasExited 'what an AI program started ended as well'
Assert (Test-Path $foreign) 'a file of the user in the folder of Letter stays'
Remove-Item $foreign
Start-Sleep -Seconds 10
Assert ([bool](Find-Letter)) 'the new Letter runs again'

Write-Host '--- a setup that fails'
# A folder where the setup wants to write a program.
$blocked = "$($places.CURRENTUSER.App)\letter-cli.exe"
Remove-Item $blocked
$null = New-Item -ItemType Directory $blocked
$code = Get-Code $Setup ($quiet + '/CURRENTUSER', "/LOG=`"$(Join-Path $Pictures 'failed.log')`"")
Assert ($code -ne 0) "the setup says that it failed, code $code"
Start-Sleep -Seconds 10
Assert ([bool](Find-Letter)) 'Letter runs again after a setup that failed'
Remove-Item $blocked
Install CURRENTUSER 'desktopicon,terminal'

Write-Host '--- removal'
$guest = Start-Guest
Uninstall CURRENTUSER
Assert $guest.HasExited 'the removal ends what an AI program started'
Assert (-not (Find-Letter)) 'no Letter runs after the removal'
Assert (Test-Path $data) 'the mail and the settings of the user stay'

Write-Host '--- removal without letter-cli'
Install CURRENTUSER ''
Remove-Item "$($places.CURRENTUSER.App)\letter-cli.exe"
Uninstall CURRENTUSER

Write-Host '--- for all users'
Install ALLUSERS 'desktopicon,terminal'
Uninstall ALLUSERS '/DELETEDATA=1'
Assert (-not (Test-Path "$env:LOCALAPPDATA\Redstone\Letter")) 'the data goes when it is asked for'
Assert (-not (Test-Path "$env:APPDATA\Redstone\Letter")) 'the settings go when it is asked for'
