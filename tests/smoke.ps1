# Runs the real program and checks that it does what it promises. Used by the build on GitHub.
# It changes Windows settings only for the current session, and quits the program afterwards.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path $Exe).Path
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Win {
  [DllImport("powrprof.dll")] static extern uint CallNtPowerInformation(int l, IntPtr a, uint b, out uint o, uint c);
  public static uint Power() { uint o; CallNtPowerInformation(16, IntPtr.Zero, 0, out o, 4); return o; }
  [DllImport("user32.dll")] static extern bool SystemParametersInfo(uint a, uint b, out int c, uint d);
  [DllImport("user32.dll")] static extern bool SystemParametersInfo(uint a, uint b, IntPtr c, uint d);
  public static int Saver() { int v; SystemParametersInfo(0x10, 0, out v, 0); return v; }
  // Windows only reports a screensaver as active when it also has a waiting time.
  public static void EnableSaver() { SystemParametersInfo(0x0F, 600, IntPtr.Zero, 3); SystemParametersInfo(0x11, 1, IntPtr.Zero, 3); }
  public static void EnableAnimation() { SystemParametersInfo(0x1043, 0, (IntPtr)1, 3); }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, IntPtr t);
  public static IntPtr Find(string c) { return FindWindow(c, IntPtr.Zero); }
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  public struct Point { public int X, Y; }
  public struct Box { public int L, T, R, B; }
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Box r);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  public static Box Rect(string c) { Box r; GetWindowRect(Find(c), out r); return r; }
  public static bool Touches(string c, int x, int y) { return WindowFromPoint(new Point { X = x, Y = y }) == Find(c); }
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint x, uint y, uint data, IntPtr extra);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
}
'@
$script:failed = 0
function Check($name, [scriptblock]$test, $seconds = 10) {
  foreach ($i in 1..(5 * $seconds)) { if (& $test) { Write-Host "PASS $name"; return }; Start-Sleep -Milliseconds 200 }
  Write-Host "FAIL $name"; $script:failed++
}
# For what has to be true already.
function Check-Now($name, [scriptblock]$test) {
  if (& $test) { Write-Host "PASS $name" } else { $r = [Win]::Rect('WakeisleIsland'); Write-Host "FAIL $name, the island is at $($r.L),$($r.T) to $($r.R),$($r.B)"; $script:failed++ }
}
function Send($command) { Start-Process $Exe -ArgumentList $command -Wait }

$before = [Win]::Power() -band 3
if ($env:GITHUB_ACTIONS) {
  # The build machine has no screensaver, so give it one that Wakeisle has to pause.
  Set-ItemProperty 'HKCU:\Control Panel\Desktop' 'SCRNSAVE.EXE' "$env:SystemRoot\System32\scrnsave.scr"
  [Win]::EnableSaver()
  if ([Win]::Saver() -ne 1) { throw 'The screensaver of the build machine could not be turned on' }
}
$saver = [Win]::Saver() -eq 1
Write-Host "Windows screensaver before: $saver"
$p = Start-Process $Exe -ArgumentList '--debug' -PassThru
Check 'the island appears' { [Win]::IsWindowVisible([Win]::Find('WakeisleIsland')) }
Send '--start'
Check 'the screen is kept on' { ([Win]::Power() -band 3) -eq 3 }
if ($saver -and $env:GITHUB_ACTIONS) { Check 'the Windows screensaver is paused' { [Win]::Saver() -eq 0 } }
Send '--screensaver'
Check 'the screensaver opens' { [Win]::Find('WakeisleSaver') -ne [IntPtr]::Zero }
Start-Sleep 2
[void][Win]::PostMessage([Win]::Find('WakeisleSaver'), 0x100, [IntPtr]0x41, [IntPtr]0)
Check 'a key closes the screensaver' { [Win]::Find('WakeisleSaver') -eq [IntPtr]::Zero }
Send '--stop'
Check 'the screen may sleep again' { ([Win]::Power() -band 3) -eq $before }
Check 'the Windows screensaver is back' { ([Win]::Saver() -eq 1) -eq $saver }

Send '--start'
Check 'the screen is kept on again' { ([Win]::Power() -band 3) -eq 3 }
Stop-Process -Id $p.Id -Force
Check 'a crash does not keep the screen on' { ([Win]::Power() -band 3) -eq $before }
$p = Start-Process $Exe -ArgumentList '--debug' -PassThru
Check 'the next start repairs the Windows screensaver' { ([Win]::Saver() -eq 1) -eq $saver }
Check 'the island is back' { [Win]::IsWindowVisible([Win]::Find('WakeisleIsland')) }
Send '--quit'
Check 'quitting ends the program' { $p.HasExited }

# A screensaver that hangs covers the whole screen, so Wakeisle has to notice it and start again.
$p = Start-Process $Exe -ArgumentList '--debug', '--start', '--test-hang' -PassThru
Check 'the island appears before the hang' { [Win]::IsWindowVisible([Win]::Find('WakeisleIsland')) }
Send '--screensaver'
Check 'the screensaver that will hang opens' { [Win]::Find('WakeisleSaver') -ne [IntPtr]::Zero }
Start-Sleep 8
Check 'a hanging screensaver goes away' { $p.HasExited -and [Win]::Find('WakeisleSaver') -eq [IntPtr]::Zero }
Check 'the island is back after the hang' { [Win]::IsWindowVisible([Win]::Find('WakeisleIsland')) }
Check 'the screen is still kept on after the hang' { ([Win]::Power() -band 3) -eq 3 }
Send '--quit'
Check 'it quits after the hang' { [Win]::Find('WakeisleIsland') -eq [IntPtr]::Zero }

if ($env:GITHUB_ACTIONS) {
  # Every screensaver in turn, with a chosen font and colour. This replaces the settings file, so it runs only on the build machine.
  $settings = "$env:APPDATA\Wakeisle\settings.txt"
  foreach ($s in 'drift', 'aurora', 'spring', 'summer', 'fall', 'winter', 'last_light', 'christmas', 'pixel_town', 'block_world') {
    Set-Content $settings "screensaver = $s`n$s.font = Georgia`nisland.font = Arial`nisland.color = 7cc8ff" -Encoding UTF8
    $p = Start-Process $Exe -ArgumentList '--debug' -PassThru
    Check "the island appears for $s" { [Win]::IsWindowVisible([Win]::Find('WakeisleIsland')) }
    Send '--screensaver'
    Check "$s opens" { [Win]::Find('WakeisleSaver') -ne [IntPtr]::Zero }
    Start-Sleep 3
    Check "$s is still running" { [Win]::Find('WakeisleSaver') -ne [IntPtr]::Zero }
    [void][Win]::PostMessage([Win]::Find('WakeisleSaver'), 0x100, [IntPtr]0x41, [IntPtr]0)
    Check "$s closes" { [Win]::Find('WakeisleSaver') -eq [IntPtr]::Zero }
    Send '--quit'
    Check "$s quits" { $p.HasExited }
    if ((Get-Content $settings -Raw) -notmatch "(?s)island.color = 7cc8ff.*$s.font = Georgia") { Write-Host "FAIL settings of $s were not kept"; $script:failed++ }
  }
}

if ($env:GITHUB_ACTIONS) {
  # Hidden, the island cannot be seen, but touching the top edge has to bring it back.
  [void][Win]::SetCursorPos(300, 400)
  Set-Content $settings "hide = true" -Encoding UTF8
  $p = Start-Process $Exe -ArgumentList '--debug', '--start' -PassThru
  Start-Sleep 8
  $r = [Win]::Rect('WakeisleIsland')
  Write-Host "hidden island: $($r.L),$($r.T) to $($r.R),$($r.B)"
  $x = [int](($r.L + $r.R) / 2)
  Check 'the island is tucked away' { $r = [Win]::Rect('WakeisleIsland'); $r.T -eq 0 -and $r.B -le 8 }
  Check 'the mouse can touch the hidden island' { [Win]::Touches('WakeisleIsland', $x, 1) }
  [void][Win]::SetCursorPos($x, 1)
  Check 'touching the top edge brings it back' { $r = [Win]::Rect('WakeisleIsland'); $r.B - $r.T -ge 40 }
  Send '--quit'
  Check 'the hidden island quits' { $p.HasExited }

  # Left alone, the island opens into a small scene from time to time. The build machine has
  # animation effects turned off, which Wakeisle respects, so turn them on first.
  [Win]::EnableAnimation()
  [void][Win]::SetCursorPos(300, 400)
  Set-Content $settings "screensaver = christmas`nisland.animation = screensaver" -Encoding UTF8
  $p = Start-Process $Exe -ArgumentList '--debug', '--start' -PassThru
  Start-Sleep 41
  $r = [Win]::Rect('WakeisleIsland')
  if ($r.R - $r.L -ge 150) { Write-Host 'FAIL the island is small while it rests'; $script:failed++ }
  Check 'the resting island plays its animation' { $r = [Win]::Rect('WakeisleIsland'); $r.R - $r.L -ge 150 }
  Check 'the island is small again' { $r = [Win]::Rect('WakeisleIsland'); $r.R - $r.L -lt 100 }
  Send '--quit'
  Check 'the animated island quits' { $p.HasExited }

  # By default it melts, spreads along the top edge, and drops back into its place in the centre.
  Set-Content $settings "screensaver = matrix`nmake_way = true" -Encoding UTF8
  $p = Start-Process $Exe -ArgumentList '--debug', '--start' -PassThru
  Start-Sleep 41
  $r = [Win]::Rect('WakeisleIsland')
  $middle = ($r.L + $r.R) / 2
  Check 'the island clings to the top edge' { $r = [Win]::Rect('WakeisleIsland'); $r.T -eq 0 -and $r.R - $r.L -ge 150 }
  Check 'the island is back in the centre' { $r = [Win]::Rect('WakeisleIsland'); $r.T -lt 30 -and $r.R - $r.L -lt 100 -and [Math]::Abs(($r.L + $r.R) / 2 - $middle) -le 1 }

  # Pointing at it must not keep the mouse from what is behind it, such as the tabs of a browser.
  $y = [int](($r.T + $r.B) / 2)
  Check 'the resting island is under the mouse' { [Win]::Touches('WakeisleIsland', $middle, $y) }
  [void][Win]::SetCursorPos($middle, $y)
  Check 'the island makes way for the mouse' { $r = [Win]::Rect('WakeisleIsland'); $r.B -le 14 -and -not [Win]::Touches('WakeisleIsland', $middle, $y) }
  [void][Win]::SetCursorPos($middle, 0)
  Check 'holding the top edge calls it back' { $r = [Win]::Rect('WakeisleIsland'); $r.B - $r.T -ge 40 -and [Win]::Touches('WakeisleIsland', $middle, 30) }
  # It has to stay for the mouse it came for, first above it and then on it.
  Start-Sleep 2
  Check-Now 'it waits for the mouse at the edge' { $r = [Win]::Rect('WakeisleIsland'); $r.B - $r.T -ge 40 -and $r.R - $r.L -ge 150 }
  foreach ($to in 4, 8, 12, 18, 25, 30) { [void][Win]::SetCursorPos($middle, $to); Start-Sleep -Milliseconds 120 }
  Start-Sleep 1
  Check-Now 'it does not flee from the mouse it came for' { [Win]::Touches('WakeisleIsland', $middle, 30) -and [Win]::Rect('WakeisleIsland').R - [Win]::Rect('WakeisleIsland').L -ge 150 }
  [void][Win]::SetCursorPos(300, 400)
  Check 'it rests again when the mouse has left' { $r = [Win]::Rect('WakeisleIsland'); $r.R - $r.L -lt 100 -and [Win]::Touches('WakeisleIsland', $middle, $y) }
  Send '--quit'
  Check 'the island quits after that' { $p.HasExited }

  # Dragged aside, it stays there while the mouse is near the top, and then walks back.
  Set-Content $settings "screensaver = matrix" -Encoding UTF8
  $p = Start-Process $Exe -ArgumentList '--debug', '--start' -PassThru
  Start-Sleep 6
  function Middle { $r = [Win]::Rect('WakeisleIsland'); ($r.L + $r.R) / 2 }
  [void][Win]::SetCursorPos($middle, 25)
  Check 'the island opens for the mouse' { $r = [Win]::Rect('WakeisleIsland'); $r.R - $r.L -ge 150 }
  Start-Sleep 1
  [Win]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero)
  foreach ($i in 1..10) { Start-Sleep -Milliseconds 40; [void][Win]::SetCursorPos($middle - 25 * $i, 25) }
  Start-Sleep -Milliseconds 300
  [Win]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero)
  [void][Win]::SetCursorPos($middle, 60)
  Start-Sleep 3
  Check-Now 'the island stays where it was dropped' { [Math]::Abs((Middle) - $middle + 250) -le 40 -and -not [Win]::Touches('WakeisleIsland', $middle, 25) }
  [void][Win]::SetCursorPos($middle, 500)
  Check 'it climbs to the top edge' { [Win]::Rect('WakeisleIsland').T -eq 0 }
  Check 'it is back in the centre afterwards' { $r = [Win]::Rect('WakeisleIsland'); $r.T -ge 10 -and $r.R - $r.L -lt 100 -and [Math]::Abs((Middle) - $middle) -le 1 } 30
  Send '--quit'
  Check 'the dragged island quits' { $p.HasExited }

  # Its colour follows what is behind it: a dark blue window, then a white one.
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $form = New-Object System.Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; ShowInTaskbar = $false; TopMost = $true }
  function Suits {
    $l = Get-Content "$env:LOCALAPPDATA\Wakeisle\logs\wakeisle.log" -Encoding UTF8 | Select-String 'suits what is behind the island: ([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})' | Select-Object -Last 1
    if ($l) { $l.Matches[0].Groups[1..3].Value | ForEach-Object { [Convert]::ToInt32($_, 16) } } else { 0, 0, 0 }
  }
  Set-Content $settings "screensaver = matrix`nisland.match_behind = true`nisland.animation = none" -Encoding UTF8
  $form.BackColor = [System.Drawing.Color]::FromArgb(30, 58, 138); 
  # Nothing else may show there, such as the console of the build machine.
  (New-Object -ComObject Shell.Application).MinimizeAll()
  Start-Sleep 1
  $form.Show()
  $form.Bounds = New-Object System.Drawing.Rectangle 0, 0, ([System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Width), 400
  $form.BringToFront(); $form.Refresh()
  Write-Host "The coloured window is at $($form.Bounds)"
  $p = Start-Process $Exe -ArgumentList '--debug', '--start' -PassThru
  Check 'the colour follows a blue window' { [System.Windows.Forms.Application]::DoEvents(); $r, $g, $b = Suits; $b -ge 230 -and $b - $r -ge 50 }
  $form.BackColor = [System.Drawing.Color]::White; $form.Refresh()
  Check 'the colour follows a white window' { [System.Windows.Forms.Application]::DoEvents(); $r, $g, $b = Suits; $r -ge 215 -and [Math]::Abs($r - $b) -le 14 }
  # Nothing but the white window may count, neither the island nor its shadow.
  Start-Sleep 3
  [System.Windows.Forms.Application]::DoEvents()
  $r = [Win]::Rect('WakeisleIsland')
  $shot = New-Object System.Drawing.Bitmap 400, 50
  $pen = [System.Drawing.Graphics]::FromImage($shot)
  $pen.CopyFromScreen($middle - 200, 0, 0, 0, $shot.Size)
  Write-Host "The island is at $($r.L),$($r.T) to $($r.R),$($r.B). The screen around it, from $($middle - 200) in steps of 10:"
  foreach ($y in 2, 12, 25, 38, 48) { Write-Host ("{0,3}: " -f $y) ((0..39 | ForEach-Object { '{0:x2}' -f $shot.GetPixel(10 * $_, $y).G }) -join ' ') }
  Check-Now 'the colour on white is nearly white' { $r, $g, $b = Suits; $r -ge 224 -and $b -ge 224 }
  $form.Close()
  Send '--quit'
  Check 'the coloured island quits' { $p.HasExited }
}

Write-Host '--- log'
$log = Get-Content "$env:LOCALAPPDATA\Wakeisle\logs\wakeisle.log" -Encoding UTF8
$log | Write-Host
# The hang above was on purpose.
if ($log -match ' (ERROR) ' -notmatch 'watch: the screensaver hung') { Write-Host 'FAIL the log has errors'; $script:failed++ }
if ($script:failed) { exit 1 }
exit 0
