param([int]$ProcId, [string]$Salida, [string]$Pasos = "")
# Prueba la app en pantalla sin tocar el mouse ni el teclado de verdad (se puede seguir usando la PC):
# los clics, la rueda y las teclas van como mensajes a la ventana de la app, y la imagen sale con
# PrintWindow, que anda aunque la ventana esté tapada.
#
# Uso (PowerShell):
#   $p = Start-Process target\debug\GestionDinero.exe -PassThru; Start-Sleep 6
#   tools\captura.ps1 -ProcId $p.Id -Salida C:\temp\foto.png -Pasos "c:92,137|p:1200"
#   Stop-Process -Id $p.Id          # cerrar solo la que se abrió
#
# Las coordenadas son relativas a la esquina de la ventana (con la barra de título). Pasos separados
# por "|":
#   "c:X,Y"   clic en (X,Y)
#   "m:X,Y"   solo mover el mouse ahí (para los carteles al pasar; no siempre los dispara)
#   "s:X,Y,N" rueda N muescas (negativo = abajo) con el mouse en (X,Y)
#   "h:X,Y,N" rueda horizontal
#   "t:TEXTO" escribir TEXTO en el campo con foco (letras, números, espacio, coma y punto)
#   "k:HEX"   una tecla por código virtual: 0D Enter, 08 Borrar, 1B Esc, 09 Tab, 23 Fin, 24 Inicio
#   "p:MS"    esperar MS milisegundos
#   "r:W,H"   cambiar el tamaño de la ventana (sin activarla)
#
# Límites: Ctrl, Alt y Mayús no llegan (Windows los lee del teclado real), así que los atajos como
# Ctrl+Z no se pueden probar así; tampoco los menús de arriba. El clic en un campo pone el cursor
# donde cae: para reemplazar un valor, "k:23" (Fin) y después "k:08" (Borrar) las veces necesarias.
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class V2 {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint f);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int hh, uint f);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  public static IntPtr Buscar(uint pid) {
    IntPtr hallada = IntPtr.Zero;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p);
      if (p == pid && IsWindowVisible(h)) { var sb = new StringBuilder(256); GetWindowText(h, sb, 256);
        if (sb.ToString().StartsWith("Gesti")) { hallada = h; return false; } }
      return true; }, IntPtr.Zero);
    return hallada;
  }
  static IntPtr Coord(int x, int y) { return (IntPtr)(((y & 0xFFFF) << 16) | (x & 0xFFFF)); }
  // (sx, sy): en pantalla.
  public static void Mover(IntPtr h, int sx, int sy) {
    var p = new POINT { X = sx, Y = sy }; ScreenToClient(h, ref p);
    PostMessage(h, 0x0200, IntPtr.Zero, Coord(p.X, p.Y));
  }
  public static void Clic(IntPtr h, int sx, int sy) {
    var p = new POINT { X = sx, Y = sy }; ScreenToClient(h, ref p);
    PostMessage(h, 0x0200, IntPtr.Zero, Coord(p.X, p.Y));
    PostMessage(h, 0x0201, (IntPtr)1, Coord(p.X, p.Y));
    PostMessage(h, 0x0202, IntPtr.Zero, Coord(p.X, p.Y));
  }
  public static void Tecla(IntPtr h, int vk, char c) {
    PostMessage(h, 0x0100, (IntPtr)vk, (IntPtr)1);
    if (c != '\0') PostMessage(h, 0x0102, (IntPtr)c, (IntPtr)1);
    PostMessage(h, 0x0101, (IntPtr)vk, (IntPtr)(unchecked((int)0xC0000001)));
  }
  public static void RuedaH(IntPtr h, int sx, int sy, int n) {
    PostMessage(h, 0x020E, (IntPtr)((n * 120) << 16), Coord(sx, sy));
  }
  public static void Rueda(IntPtr h, int sx, int sy, int n) {
    Mover(h, sx, sy);
    PostMessage(h, 0x020A, (IntPtr)((n * 120) << 16), Coord(sx, sy));
  }
}
"@
$h = [V2]::Buscar([uint32]$ProcId)
if ($h -eq [IntPtr]::Zero) { Write-Output "sin ventana"; exit 1 }
$r = New-Object V2+RECT
[V2]::GetWindowRect($h, [ref]$r) | Out-Null
if ($Pasos -ne "") {
  foreach ($t in $Pasos.Split("|")) {
    $v = $t.Substring(2).Split(",")
    switch ($t.Substring(0, 2)) {
      "c:" { [V2]::Clic($h, $r.L + [int]$v[0], $r.T + [int]$v[1]) }
      "m:" { [V2]::Mover($h, $r.L + [int]$v[0], $r.T + [int]$v[1]) }
      "s:" { [V2]::Rueda($h, $r.L + [int]$v[0], $r.T + [int]$v[1], [int]$v[2]) }
      "h:" { [V2]::RuedaH($h, $r.L + [int]$v[0], $r.T + [int]$v[1], [int]$v[2]) }
      "t:" { foreach ($ch in $t.Substring(2).ToCharArray()) { $vk = [int][char]::ToUpper($ch); if ($ch -eq ' ') { $vk = 0x20 }; if ($ch -eq ',') { $vk = 0xBC }; if ($ch -eq '.') { $vk = 0xBE }; [V2]::Tecla($h, $vk, $ch); Start-Sleep -Milliseconds 60 } }
      "k:" { $vk = [Convert]::ToInt32($v[0], 16); $ch = [char]0; if ($vk -eq 0x0D) { $ch = [char]13 }; if ($vk -eq 0x08) { $ch = [char]8 }; [V2]::Tecla($h, $vk, $ch) }
      "p:" { Start-Sleep -Milliseconds ([int]$v[0]) }
      "r:" { [V2]::SetWindowPos($h, [IntPtr]::Zero, 0, 0, [int]$v[0], [int]$v[1], 0x16) | Out-Null; Start-Sleep -Milliseconds 500; [V2]::GetWindowRect($h, [ref]$r) | Out-Null }
      default { Write-Output "paso desconocido: $t"; exit 3 }
    }
    Start-Sleep -Milliseconds 500
  }
}
$w = $r.R - $r.L; $alto = $r.B - $r.T
$bmp = New-Object System.Drawing.Bitmap $w, $alto
$g = [System.Drawing.Graphics]::FromImage($bmp)
$hdc = $g.GetHdc()
# 2 = PW_RENDERFULLCONTENT: lo que dibuja la ventana, aunque esté tapada.
[V2]::PrintWindow($h, $hdc, 2) | Out-Null
$g.ReleaseHdc($hdc)
$bmp.Save($Salida)
Write-Output "ok $w x $alto"
