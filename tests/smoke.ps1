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
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, IntPtr t);
  public static IntPtr Find(string c) { return FindWindow(c, IntPtr.Zero); }
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
}
'@
$script:failed = 0
function Check($name, [scriptblock]$test) {
  foreach ($i in 1..50) { if (& $test) { Write-Host "PASS $name"; return }; Start-Sleep -Milliseconds 200 }
  Write-Host "FAIL $name"; $script:failed++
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

if ($env:GITHUB_ACTIONS) {
  # Every screensaver in turn, with a chosen font and colour. This replaces the settings file, so it runs only on the build machine.
  $settings = "$env:APPDATA\Wakeisle\settings.txt"
  foreach ($s in 'drift', 'aurora', 'spring', 'summer', 'fall', 'winter', 'last_light', 'christmas') {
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

Write-Host '--- log'
$log = Get-Content "$env:LOCALAPPDATA\Wakeisle\logs\wakeisle.log" -Encoding UTF8
$log | Write-Host
if ($log -match ' (ERROR) ') { Write-Host 'FAIL the log has errors'; $script:failed++ }
if ($script:failed) { exit 1 }
exit 0
