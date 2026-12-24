# Chụp giao diện bản debug trên một desktop ẩn của Windows: không hiện lên màn, không lấy focus (được cả khi đang chơi game).
#   pwsh tft-overlay/tools/ui-check/check.ps1 [-Steps <tệp kịch bản>]
# Kịch bản dùng: Shot <tên>, Click <x> <y>, Key <mã phím ảo>. Ảnh + log ở tft-overlay/target/ui-check/ (cấu hình thử riêng).
param([string]$Steps = "$PSScriptRoot\steps.ps1")
$repo = (Resolve-Path "$PSScriptRoot\..\..").Path
$w = "$repo\target\ui-check"
New-Item -ItemType Directory -Force "$w\cfg" | Out-Null
Remove-Item "$w\*.png" -ErrorAction SilentlyContinue
Copy-Item "$repo\target\start\debug\tft-overlay.exe" "$w\ui-check.exe" -Force
# Exe nhãn Low sẽ tự xin UAC trên màn thật ⇒ không chạy.
if ((icacls "$w\ui-check.exe" | Out-String) -match 'Low Mandatory') { throw 'target/ mang nhãn Low, xem mục Bẫy trong CLAUDE.md' }
'{"translucent":false}' | Set-Content "$w\cfg\config.json"
@{records=@(1..14 | % { @{finishedAtUnix=1798000000+$_;paidRolls=$_*3;freeRolls=$_} })} | ConvertTo-Json -Depth 4 | Set-Content "$w\cfg\history.json"
Add-Type @"
using System;using System.Runtime.InteropServices;
public class D{[StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]public struct SI{public int cb;public string r;public string desk;public string title;public int x,y,xs,ys,xc,yc,fa,flags;public short sw,cb2;public IntPtr r2,i,o,e;}
[StructLayout(LayoutKind.Sequential)]public struct PI{public IntPtr p,t;public int pid,tid;}
[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr CreateDesktop(string n,IntPtr a,IntPtr b,int f,uint acc,IntPtr sa);
[DllImport("user32.dll")]public static extern bool CloseDesktop(IntPtr h);
[DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]public static extern bool CreateProcess(string a,string c,IntPtr x,IntPtr y,bool inh,uint fl,IntPtr env,string cwd,ref SI s,out PI p);
[DllImport("kernel32.dll")]public static extern uint WaitForSingleObject(IntPtr h,uint ms);
[DllImport("kernel32.dll")]public static extern bool TerminateProcess(IntPtr h,uint c);}
"@
$d=[D]::CreateDesktop('tftcheck',0,0,0,0x10000000,0)
$si=New-Object D+SI;$si.cb=[Runtime.InteropServices.Marshal]::SizeOf($si);$si.desk='tftcheck'
$pi=New-Object D+PI
$cmd="pwsh -NoProfile -Command `"& '$PSScriptRoot\run.ps1' '$w' '$Steps' *> '$w\out.txt'`""
$exe=(Get-Command pwsh).Source
if(![D]::CreateProcess($exe,$cmd,0,0,$false,0x08000000,0,$w,[ref]$si,[ref]$pi)){"create failed"}
elseif([D]::WaitForSingleObject($pi.p,45000) -ne 0){[void][D]::TerminateProcess($pi.p,1);'timeout'}
Get-Process ui-check -ErrorAction SilentlyContinue | Stop-Process
[void][D]::CloseDesktop($d)
Get-Content "$w\out.txt"

