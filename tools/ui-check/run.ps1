# Chạy trong desktop ẩn (do check.ps1 gọi): mở app, chạy kịch bản steps, chụp từng bước.
param($w, $steps)
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;using System.Runtime.InteropServices;
public class U{[StructLayout(LayoutKind.Sequential)]public struct R{public int L,T,Rt,B;}
[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);
[DllImport("user32.dll")]public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint f);
[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
[DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);
delegate bool E(IntPtr h,IntPtr l);[DllImport("user32.dll")]static extern bool EnumWindows(E e,IntPtr l);
[DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
[DllImport("user32.dll")]static extern bool IsWindowVisible(IntPtr h);
public static IntPtr Find(uint pid){IntPtr f=IntPtr.Zero;EnumWindows((h,l)=>{uint p;GetWindowThreadProcessId(h,out p);if(p==pid&&IsWindowVisible(h)){R r;GetWindowRect(h,out r);if(r.Rt-r.L>100){f=h;return false;}}return true;},IntPtr.Zero);return f;}}
"@
$env:TFT_OVERLAY_CONFIG_DIR="$w\cfg"
$fg=[U]::GetForegroundWindow()
$p=Start-Process "$w\ui-check.exe" -PassThru -NoNewWindow
try{
for($i=0;$i -lt 40;$i++){Start-Sleep -Milliseconds 250;$h=[U]::Find($p.Id);if($h -ne 0){break}}
Start-Sleep 1; if([U]::GetForegroundWindow() -eq $h){"took focus";[void][U]::SetForegroundWindow($fg)}; Start-Sleep 1
"pid $($p.Id) hwnd $h foreground same: $($fg -eq [U]::GetForegroundWindow())"
function Shot($n){$r=New-Object U+R;[void][U]::GetWindowRect($h,[ref]$r);$b=New-Object -TypeName System.Drawing.Bitmap -ArgumentList ($r.Rt-$r.L),($r.B-$r.T);$g=[Drawing.Graphics]::FromImage($b);$dc=$g.GetHdc();[void][U]::PrintWindow($h,$dc,2);$g.ReleaseHdc($dc);$b.Save("$w\$n.png");"$n $($r.L),$($r.T) $($b.Width)x$($b.Height)";$b.Dispose()}
function Click($x,$y){$l=[IntPtr](($y -shl 16) -bor $x);[void][U]::PostMessage($h,0x200,[IntPtr]0,$l);Start-Sleep -Milliseconds 120;[void][U]::PostMessage($h,0x201,[IntPtr]1,$l);Start-Sleep -Milliseconds 80;[void][U]::PostMessage($h,0x202,[IntPtr]0,$l);Start-Sleep -Milliseconds 700}
function Key($v){[void][U]::PostMessage($h,0x100,[IntPtr]$v,[IntPtr]1);Start-Sleep -Milliseconds 60;[void][U]::PostMessage($h,0x101,[IntPtr]$v,[IntPtr]0xC0000001L);Start-Sleep -Milliseconds 500}
. $steps
}finally{Stop-Process -Id $p.Id -ErrorAction SilentlyContinue}
Get-Content "$w\cfg\config.json" -ErrorAction SilentlyContinue
"history: " + (Get-Content "$w\cfg\history.json" -Raw | ConvertFrom-Json).records.Count



