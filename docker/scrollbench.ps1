# Host-side bench (Windows): starts the exe on fixture data, sends real mouse-wheel input, prints frame stats.
# Only run when the PC is idle. usage: scrollbench.ps1 -Exe <path> -Fixture <dir> [-Scene controls] [-Page presets] [-X 700 -Y 450]
param([string]$Exe, [string]$Fixture, [string]$Scene = "controls", [string]$Page = "presets", [int]$X = 800, [int]$Y = 500, [int]$Notches = 40, [int]$DelayMs = 100)
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W { [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
 [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, int d, int e);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); }
"@
$log = Join-Path $env:TEMP "rlp-stats-$Scene-$Page.log"; Remove-Item $log -ErrorAction SilentlyContinue
$env:RLP_DATA_DIR = "$Fixture\data"; $env:RLP_RL_ROOT = "$Fixture\rl\TAGame"; $env:RLP_PAGE = $Page; $env:RLP_SCENE = $Scene
$env:RLP_PRESET = "comp-setup"; $env:RLP_FRAME_STATS = $log; $env:RLP_WINDOW_POS = "50,50"
$p = Start-Process $Exe -PassThru
Start-Sleep 4
[W]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
[W]::SetCursorPos($X, $Y) | Out-Null
Start-Sleep 2
foreach ($dir in -120, 120) { for ($i = 0; $i -lt $Notches; $i++) { [W]::mouse_event(0x800, 0, 0, $dir, 0); Start-Sleep -Milliseconds $DelayMs } }
Start-Sleep 2
Stop-Process $p -Force
Get-Content $log
