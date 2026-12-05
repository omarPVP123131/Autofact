# Shared OS-input helper. A closing action may destroy HWND after KEYDOWN, before
# KEYUP. Accept that only when explicitly requested AND strict ExitCode is zero.
# Injection points allow isolated PowerShell tests without a desktop or game.
function Key(
  $game,
  [int]$vk,
  [int]$scan,
  [switch]$MayExit,
  [scriptblock]$Post = { param($h,$m,$w,$l) [AutofactWinProbe]::PostMessage($h,$m,$w,$l) },
  [scriptblock]$Delay = { param($ms) Start-Sleep -Milliseconds $ms }
) {
  $down = [long](1 -bor ($scan -shl 16))
  Assert-True (& $Post $game.Handle 0x100 ([IntPtr]$vk) ([IntPtr]$down)) "WM_KEYDOWN failed"
  & $Delay 500
  $game.Process.Refresh()
  if ($game.Process.HasExited) {
    Assert-True $MayExit "Session unexpectedly exited during key press"
    Assert-True ($game.Process.ExitCode -eq 0) "Nonzero native exit during key press"
    return
  }
  $up = $down -bor [long]3221225472
  if (-not (& $Post $game.Handle 0x101 ([IntPtr]$vk) ([IntPtr]$up))) {
    Assert-True ($MayExit -and $game.Process.WaitForExit(1000)) "WM_KEYUP failed while process should remain alive"
    Assert-True ($game.Process.ExitCode -eq 0) "Nonzero native exit before key release"
  }
  & $Delay 800
}
