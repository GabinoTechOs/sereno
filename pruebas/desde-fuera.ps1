param($nombre,$exe,$arg='',$sitios,[int]$gasto=10,[int]$veces=3,[int]$inicios=3)
$env:__COMPAT_LAYER='RunAsInvoker'; [Console]::OutputEncoding=[Text.Encoding]::UTF8
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;using System.Collections.Generic;using System.Diagnostics;using System.Drawing;using System.Drawing.Imaging;using System.Runtime.InteropServices;using System.Threading;
public class Q{
[DllImport("user32.dll")]static extern bool PrintWindow(IntPtr h,IntPtr d,uint f);
[DllImport("user32.dll")]static extern bool GetClientRect(IntPtr h,out R r);
[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
[DllImport("user32.dll")]public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int c,uint f);
[DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int n);
delegate bool En(IntPtr h,IntPtr l);[DllImport("user32.dll")]static extern bool EnumWindows(En f,IntPtr l);[DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);[DllImport("user32.dll")]static extern bool IsWindowVisible(IntPtr h);
public static IntPtr Ventana(int pid){IntPtr x=IntPtr.Zero;EnumWindows((h,l)=>{uint p;GetWindowThreadProcessId(h,out p);R r;if(p==pid&&IsWindowVisible(h)&&GetClientRect(h,out r)&&r.r>400){x=h;return false;}return true;},IntPtr.Zero);return x;}
public struct R{public int l,t,r,b;}
public static byte[] Foto(IntPtr h){R r;GetClientRect(h,out r);if(r.r<50)return null;using(var b=new Bitmap(r.r,r.b,PixelFormat.Format32bppRgb)){using(var g=Graphics.FromImage(b)){var d=g.GetHdc();PrintWindow(h,d,3);g.ReleaseHdc(d);}
 var k=b.LockBits(new Rectangle(0,0,b.Width,b.Height),ImageLockMode.ReadOnly,PixelFormat.Format32bppRgb);var v=new byte[k.Stride*k.Height];Marshal.Copy(k.Scan0,v,0,v.Length);b.UnlockBits(k);return v;}}
static double Dif(byte[] a,byte[] b){if(a==null||b==null||a.Length!=b.Length)return 1;int n=0,t=0;for(int i=0;i<a.Length;i+=8){t++;if(Math.Abs(a[i]-b[i])>24||Math.Abs(a[i+1]-b[i+1])>24)n++;}return (double)n/t;}
public static double paso;
// Desde el reloj ya en marcha: tiempo hasta que lo que se ve se parece ya a lo que queda al final.
public static double Hasta(IntPtr h,Stopwatch s,int ms,double tol){var f=new List<byte[]>();var t=new List<double>();double ini=s.Elapsed.TotalMilliseconds;while(s.Elapsed.TotalMilliseconds-ini<ms){double x=s.Elapsed.TotalMilliseconds;var c=Foto(h);f.Add(c);t.Add(s.Elapsed.TotalMilliseconds);}
 paso=ms/(double)f.Count;var u=f[f.Count-1];for(int i=0;i<f.Count;i++)if(Dif(f[i],u)<tol)return t[i];return -1;}
public static double Clic(IntPtr h,int x,int y){var l=(IntPtr)((y<<16)|x);var antes=Foto(h);PostMessage(h,0x200,IntPtr.Zero,l);PostMessage(h,0x201,(IntPtr)1,l);var s=Stopwatch.StartNew();PostMessage(h,0x202,IntPtr.Zero,l);var f=new List<byte[]>();var t=new List<double>();while(s.Elapsed.TotalMilliseconds<800){var c=Foto(h);f.Add(c);t.Add(s.Elapsed.TotalMilliseconds);}paso=800.0/f.Count;var u=f[f.Count-1];cambio=Dif(antes,u);visto=lleno=-1;for(int i=0;i<f.Count;i++){double d=Dif(f[i],u);if(visto<0&&d<0.5*cambio)visto=t[i];if(lleno<0&&d<0.15*cambio)lleno=t[i];}return lleno;}
public static double visto,lleno;
public static double cambio;
}
'@
$null=[Q]::SetProcessDPIAware()
$pn=[IO.Path]::GetFileNameWithoutExtension($exe)
if(Get-Process $pn -ea 0){"$pn ya esta abierto";exit}
function Abrir{ $s=[Diagnostics.Stopwatch]::StartNew(); $p=if($arg){Start-Process $exe $arg -PassThru}else{Start-Process $exe -PassThru}
 while($s.ElapsedMilliseconds -lt 15000){$h=[Q]::Ventana($p.Id);if($h -ne [IntPtr]::Zero){break};Start-Sleep -m 4}; $v=$s.ElapsedMilliseconds
 $c=[Q]::Hasta($h,$s,2500,0.06); ,@($p,$h,$v,$c)}
function Fin($p){$null=[Q]::PostMessage([Q]::Ventana($p.Id),0x10,[IntPtr]::Zero,[IntPtr]::Zero); if(!$p.WaitForExit(4000)){'no se cierra solo: lo cierro yo';$p.Kill();$p.WaitForExit()}; Start-Sleep -m 600}
"== $nombre"
for($i=1;$i -le $inicios;$i++){ $r=Abrir; "abre: ventana {0} ms, completa {1:N0} ms" -f $r[2],$r[3]; if($i -lt $inicios){Fin $r[0]} }
$p=$r[0];$h=$r[1]
$null=[Q]::SetWindowPos($h,[IntPtr]::Zero,0,0,1240,800,0x16); Start-Sleep 2
$todo=@{};$tv=@();$tl=@()
for($v=0;$v -lt $veces;$v++){ foreach($s in ($sitios -split ' ')){ $n,$x,$y=$s -split ','; $t=[Q]::Clic($h,[int]$x,[int]$y); if(!$todo[$n]){$todo[$n]=@()}; $todo[$n]+=[math]::Round($t); if([Q]::cambio -gt 0.02){$script:tv+=[Q]::visto;$script:tl+=[Q]::lleno}; if($v -eq 0){"  $n cambia {0:P0}" -f [Q]::cambio} } }
foreach($n in $todo.Keys){ $o=$todo[$n]|sort; "{0}: mediana {1} ms  ({2})" -f $n,$o[[int][math]::Floor($o.Count/2)],($todo[$n] -join ' ') }
function Med($a){$a=@($a|sort);"{0:N0} (peor {1:N0})" -f $a[[int][math]::Floor($a.Count/2)],$a[-1]}; "TODAS: a medias $(Med $tv) ms; completa $(Med $tl) ms; $($tv.Count) cambios"; "una captura cada {0:N1} ms" -f [Q]::paso
$n,$x,$y=($sitios -split ' ')[0] -split ','; $null=[Q]::Clic($h,[int]$x,[int]$y); Start-Sleep 2
function Gasto{ $ids=@($p.Id)+@(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($p.Id)"|% ProcessId); $a=0;Get-Process -Id $ids -ea 0|%{$a+=$_.TotalProcessorTime.TotalMilliseconds}; $t=[Diagnostics.Stopwatch]::StartNew(); Start-Sleep $gasto; $b=0;Get-Process -Id $ids -ea 0|%{$b+=$_.TotalProcessorTime.TotalMilliseconds}; $c=100*($b-$a)/$t.ElapsedMilliseconds/$env:NUMBER_OF_PROCESSORS; $m=0;foreach($i in $ids){$m+=(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$i").WorkingSetPrivate}; "{0:N2} % y {1:N0} MB, {2} procesos" -f $c,($m/1MB),$ids.Count }
"a la vista: $(Gasto)"
$null=[Q]::ShowWindow($h,7);Start-Sleep 2; "minimizado: $(Gasto)"
Fin $p
