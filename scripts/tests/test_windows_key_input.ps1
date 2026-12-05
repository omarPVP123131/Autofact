# Deterministic pilot regression tests; no OS input, no game, no certification.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/windows_key_input.ps1"
function Assert-True($condition, $message) { if (-not $condition) { throw $message } }
function New-FakeGame {
  $process = [pscustomobject]@{HasExited=$false;ExitCode=0}
  $process | Add-Member ScriptMethod Refresh { }
  $process | Add-Member ScriptMethod WaitForExit { param($ms) return $this.HasExited }
  return @{Process=$process;Handle=[IntPtr]1}
}
function Expect-Failure([scriptblock]$Action, [string]$Expected) {
  $message = $null
  try { & $Action } catch { $message = $_.Exception.Message }
  Assert-True ($message -like "*$Expected*") "Expected failure: $Expected; got: $message"
}
$script:messages = [Collections.Generic.List[object]]::new()
$post = {
  param($h,$m,$w,$l)
  $script:messages.Add(@{message=$m;bits=$l.ToInt64()})
  if ($script:mode -eq 'down-failure') { return $false }
  if ($script:mode -eq 'early-exit') { $script:game.Process.HasExited=$true }
  if ($script:mode -eq 'late-exit' -and $m -eq 0x101) { $script:game.Process.HasExited=$true; return $false }
  if ($script:mode -eq 'up-failure' -and $m -eq 0x101) { return $false }
  return $true
}
$delay = { param($ms) }
$script:mode='live';$script:game=New-FakeGame
Key $script:game 0x74 0x3f -Post $post -Delay $delay
Assert-True ($script:messages.Count -eq 2) 'Live key must send both messages'
Assert-True ($script:messages[0].bits -eq 4128769) 'KEYDOWN scan bits'
Assert-True ($script:messages[1].bits -eq 3225354241) 'KEYUP transition bits'
$script:mode='early-exit';$script:game=New-FakeGame
Key $script:game 0x74 0x3f -MayExit -Post $post -Delay $delay
$script:game=New-FakeGame
Expect-Failure { Key $script:game 0x74 0x3f -Post $post -Delay $delay } 'unexpectedly exited'
$script:game=New-FakeGame;$script:game.Process.ExitCode=3
Expect-Failure { Key $script:game 0x74 0x3f -MayExit -Post $post -Delay $delay } 'Nonzero native exit'
$script:mode='late-exit';$script:game=New-FakeGame
Key $script:game 0x74 0x3f -MayExit -Post $post -Delay $delay
$script:game=New-FakeGame
Expect-Failure { Key $script:game 0x74 0x3f -Post $post -Delay $delay } 'WM_KEYUP failed'
$script:game=New-FakeGame;$script:game.Process.ExitCode=4
Expect-Failure { Key $script:game 0x74 0x3f -MayExit -Post $post -Delay $delay } 'Nonzero native exit'
$script:mode='up-failure';$script:game=New-FakeGame
Expect-Failure { Key $script:game 0x74 0x3f -MayExit -Post $post -Delay $delay } 'WM_KEYUP failed'
$script:mode='down-failure';$script:game=New-FakeGame
Expect-Failure { Key $script:game 0x74 0x3f -MayExit -Post $post -Delay $delay } 'WM_KEYDOWN failed'
Write-Host 'PASS: 9 deterministic key-input scenarios; expected close race accepted only with ExitCode 0. No physical Windows certification.'
