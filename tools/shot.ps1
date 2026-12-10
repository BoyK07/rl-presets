param([string]$Exe,[string]$Out,[int]$Wait=3)
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W { [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
public struct RECT { public int L,T,R,B; } }
"@
Add-Type -AssemblyName System.Drawing
$p = Start-Process $Exe -PassThru; Start-Sleep $Wait; $p.Refresh()
$h = $p.MainWindowHandle; $r = New-Object W+RECT; [W]::GetWindowRect($h,[ref]$r) | Out-Null
$bmp = New-Object Drawing.Bitmap ($r.R-$r.L),($r.B-$r.T); $g=[Drawing.Graphics]::FromImage($bmp); $dc=$g.GetHdc()
[W]::PrintWindow($h,$dc,2) | Out-Null; $g.ReleaseHdc($dc); $bmp.Save($Out); $p.Kill()
