# Opens the demo and takes a picture of the desktop.
# Usage: packaging/smoke/windows.ps1 <path of letter.exe> <picture.png>
param(
    [Parameter(Mandatory)][string]$Program,
    [Parameter(Mandatory)][string]$Picture
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms

$log = Join-Path $env:LOCALAPPDATA 'Redstone\Letter\data\letter.log'
$started = Get-Date
$letter = Start-Process -FilePath $Program -ArgumentList '--demo' -PassThru
# Without this the exit code is lost when the program ends early.
$null = $letter.Handle
Start-Sleep -Seconds 20
$letter.Refresh()

# The wallpaper and the taskbar have many colours of their own, so only the
# colours inside the window count.
Add-Type @'
using System;
using System.Runtime.InteropServices;
public struct Frame { public int Left, Top, Right, Bottom; }
public static class Desktop {
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Frame frame);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
}
'@
$frame = [Frame]::new()
if (-not $letter.HasExited -and $letter.MainWindowHandle -ne 0) {
    $null = [Desktop]::SetForegroundWindow($letter.MainWindowHandle)
    Start-Sleep -Seconds 2
    $null = [Desktop]::GetWindowRect($letter.MainWindowHandle, [ref]$frame)
}
$screen = [System.Windows.Forms.SystemInformation]::VirtualScreen
$image = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height)
$colours = [System.Collections.Generic.HashSet[int]]::new()
try {
    $canvas = [System.Drawing.Graphics]::FromImage($image)
    $canvas.CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
    $image.Save($Picture, [System.Drawing.Imaging.ImageFormat]::Png)
    for ($x = [Math]::Max(0, $frame.Left - $screen.X); $x -lt [Math]::Min($image.Width, $frame.Right - $screen.X); $x += 5) {
        for ($y = [Math]::Max(0, $frame.Top - $screen.Y); $y -lt [Math]::Min($image.Height, $frame.Bottom - $screen.Y); $y += 5) {
            $null = $colours.Add($image.GetPixel($x, $y).ToArgb())
        }
    }
    Write-Host "$($colours.Count) colours in the window of $($frame.Right - $frame.Left) x $($frame.Bottom - $frame.Top)"
} catch {
    Write-Host "::warning::no picture of the screen: $_"
}

if (Test-Path $log) {
    Write-Host '--- letter.log'
    Get-Content $log
}
if ($letter.HasExited) {
    # Windows itself writes down which module a crash was in.
    Get-WinEvent -ErrorAction SilentlyContinue -FilterHashtable @{
        LogName = 'Application'; StartTime = $started; Level = 1, 2
    } | Format-List TimeCreated, ProviderName, Message | Out-String | Write-Host
    Write-Host ('::error::letter.exe --demo ended with code 0x{0:X8}' -f $letter.ExitCode)
    exit 1
}
$title = $letter.MainWindowTitle
Write-Host "Window: '$title', answers: $($letter.Responding)"
$isShown = $letter.MainWindowHandle -ne 0 -and $title -like 'Letter*' -and $letter.Responding
Stop-Process -Id $letter.Id
if (-not $isShown) {
    Write-Host '::error::letter.exe runs without a window that answers'
    exit 1
}
if ($colours.Count -gt 0 -and $colours.Count -le 50) {
    Write-Host '::error::the window is empty'
    exit 1
}
