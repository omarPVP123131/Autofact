param([string]$Executable = "target/release/autofact.exe", [string]$Output = "pruebas-windows/windows-real")
# Windows-host CPU lifecycle smoke. Runs on the actual Win32 APIs, no Wine/X11.
# Creates only isolated temporary data; deliberately does not certify OpenGL/DPI.
$ErrorActionPreference = "Stop"
$Executable = (Resolve-Path $Executable).Path
New-Item -ItemType Directory -Force $Output | Out-Null
$Output = (Resolve-Path $Output).Path
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class AutofactWinProbe {
  public delegate bool EnumProc(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr p);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder text, int size);
  [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
  public static IntPtr Find(uint pid) {
    IntPtr result=IntPtr.Zero;
    EnumWindows((h,p)=>{uint found; GetWindowThreadProcessId(h,out found); var name=new StringBuilder(512);GetWindowText(h,name,512);
      if(found==pid && IsWindowVisible(h) && name.ToString().StartsWith("Autofact", StringComparison.Ordinal)){result=h;return false;}return true;},IntPtr.Zero);
    return result;
  }
}
'@
$temp = Join-Path ([IO.Path]::GetTempPath()) ("autofact-win-" + [Guid]::NewGuid().ToString("N"))
$oldData = $env:AUTOFACT_DATA_DIR
$oldQa = $env:AUTOFACT_QA_DIR
$env:AUTOFACT_QA_DIR = Join-Path $Output "qa"
Start-Transcript -Path (Join-Path $Output "pilot-transcript.txt") -Force | Out-Null
$games = [Collections.Generic.List[object]]::new()
$cases = [Collections.Generic.List[object]]::new()
New-Item -ItemType Directory $temp | Out-Null
$a = New-Item -ItemType Directory (Join-Path $temp "launch A")
$b = New-Item -ItemType Directory (Join-Path $temp "launch B")
# Use real Unicode even if the script is read by a legacy code-page shell.
$env:AUTOFACT_DATA_DIR = Join-Path $temp ("Datos Jos"+[char]0xE9+" Garc"+[char]0xED+"a con espacios")
$save = Join-Path $env:AUTOFACT_DATA_DIR "autofact.map"
function Assert-True($condition, $message) { if (-not $condition) { throw $message } }
function Start-Game($directory) {
  $n = $games.Count
  $p = Start-Process -FilePath $Executable -ArgumentList "--cpu" -WorkingDirectory $directory -PassThru -RedirectStandardOutput (Join-Path $Output "$n-stdout.txt") -RedirectStandardError (Join-Path $Output "$n-stderr.txt")
  $null = $p.Handle # Cache the OS process handle before waiting for strict ExitCode 0.
  $games.Add($p)
  for($i=0;$i -lt 150;$i++) {
    $p.Refresh(); Assert-True (-not $p.HasExited) "Native process exited before creating the CPU window"
    $h = [AutofactWinProbe]::Find([uint32]$p.Id)
    if($h -ne [IntPtr]::Zero) { Start-Sleep -Milliseconds 1000; return @{ Process=$p; Handle=$h } }
    Start-Sleep -Milliseconds 100
  }
  throw "Window creation timeout"
}
function Key($game, [int]$vk, [int]$scan) {
  $down = [long](1 -bor ($scan -shl 16))
  Assert-True ([AutofactWinProbe]::PostMessage($game.Handle,0x100,[IntPtr]$vk,[IntPtr]$down)) "WM_KEYDOWN failed"
  Start-Sleep -Milliseconds 500
  $up = $down -bor [long]3221225472
  Assert-True ([AutofactWinProbe]::PostMessage($game.Handle,0x101,[IntPtr]$vk,[IntPtr]$up)) "WM_KEYUP failed"
  Start-Sleep -Milliseconds 800
}
function Request-Close($game) { Assert-True ([AutofactWinProbe]::PostMessage($game.Handle,0x10,[IntPtr]::Zero,[IntPtr]::Zero)) "WM_CLOSE failed"; Start-Sleep -Milliseconds 800 }
function Alive($game) { $game.Process.Refresh(); Assert-True (-not $game.Process.HasExited) "Session unexpectedly exited"; Assert-True ([AutofactWinProbe]::IsWindow($game.Handle)) "HWND was destroyed before confirmation" }
function Exited($game) { Assert-True ($game.Process.WaitForExit(10000)) "Exit timeout"; Assert-True ($game.Process.ExitCode -eq 0) "Nonzero native exit" }
function Discard($game) { Key $game 9 15; Key $game 9 15; Key $game 13 28 }
try {
  $g=Start-Game $a.FullName
  Key $g 0x4E 0x31 # New: does not write until explicitly saved.
  Key $g 0x20 0x39
  Assert-True (-not (Test-Path $save)) "New game overwrote the slot"
  Request-Close $g; Alive $g; Key $g 0x1B 1; Alive $g
  Request-Close $g; Key $g 0x74 0x3F; Exited $g
  Assert-True (Test-Path $save -PathType Leaf) "Save-and-exit did not write"
  Assert-True (([IO.File]::ReadAllText($save)).StartsWith("# AUTOFACT_NATIVE_INTEGRITY 1")) "Missing integrity metadata"
  $cases.Add(@{case="new_cancel_repeat_save_exit_unicode_path";passed=$true})

  $g=Start-Game $b.FullName; Key $g 0x78 0x43; Key $g 0x20 0x39; Key $g 0x74 0x3F
  Request-Close $g; Exited $g
  Assert-True (-not (Test-Path (Join-Path $b.FullName "autofact.map"))) "Slot leaked into working directory"
  $cases.Add(@{case="continue_other_directory_clean_exit";passed=$true})

  [IO.File]::AppendAllText($save,"# appended corruption")
  $hash=(Get-FileHash $save -Algorithm SHA256).Hash
  $g=Start-Game $a.FullName; Key $g 0x78 0x43; Alive $g
  Assert-True ((Get-FileHash $save -Algorithm SHA256).Hash -eq $hash) "Corrupt Continue changed the file"
  Key $g 0x4E 0x31; Request-Close $g; Discard $g; Exited $g
  Assert-True ((Get-FileHash $save -Algorithm SHA256).Hash -eq $hash) "Discard changed the previous file"
  $cases.Add(@{case="corrupt_slot_new_and_discard_preserve_file";passed=$true})

  Remove-Item $save
  New-Item -ItemType Directory $save | Out-Null
  [IO.File]::WriteAllText((Join-Path $save "keep"),"keep")
  $g=Start-Game $a.FullName; Key $g 0x4E 0x31; Request-Close $g; Key $g 0x74 0x3F; Alive $g
  Assert-True (([IO.File]::ReadAllText((Join-Path $save "keep"))) -eq "keep") "Failed save damaged destination"
  Key $g 0x1B 1; Alive $g; Request-Close $g; Discard $g; Exited $g
  $cases.Add(@{case="failed_save_stays_open_cancel_discard";passed=$true})

  @{passed=$true;platform="Windows host";backend="CPU diagnostic only";wine=$false;cases=$cases;processes=$games.Count;physical_gpu_verified=$false;os=[Environment]::OSVersion.VersionString} | ConvertTo-Json -Depth 8 | Set-Content -Encoding UTF8 (Join-Path $Output "resultados.json")
  Write-Host "Windows-host CPU lifecycle smoke PASS: $($cases.Count) cases. No OpenGL or DPI certification."
} catch {
  @{passed=$false;message=$_.Exception.Message;position=$_.InvocationInfo.PositionMessage;stack=$_.ScriptStackTrace;completed_cases=$cases;processes=$games.Count} | ConvertTo-Json -Depth 8 | Set-Content -Encoding UTF8 (Join-Path $Output "failure.json")
  throw
} finally {
  foreach($p in $games) { $p.Refresh(); if(-not $p.HasExited){Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue} }
  $env:AUTOFACT_DATA_DIR=$oldData
  $env:AUTOFACT_QA_DIR=$oldQa
  Stop-Transcript | Out-Null
  Remove-Item $temp -Recurse -Force -ErrorAction SilentlyContinue
}
