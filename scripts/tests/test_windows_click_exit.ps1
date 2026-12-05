param([string]$Runner = "$PSScriptRoot/../windows/pc/Medir-PC.ps1")
$ErrorActionPreference='Stop'
$text=Get-Content -LiteralPath $Runner -Raw
$cs=[regex]::Match($text,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value
$mock=@'
public static class PcClickMock {
 public static bool CloseOnDown=false, Exited=false;
 public static int Releases=0;
 public static bool GetClientRect(IntPtr h,out PcProbe.R r) {r=new PcProbe.R();r.Ri=1280;r.B=720;return true;}
 public static bool SetCursorPos(int x,int y) {return true;}
 public static void mouse_event(uint flags,uint x,uint y,uint data,UIntPtr extra){if(flags==2 && CloseOnDown)Exited=true;if(flags==4)Releases++;}
}
'@
Add-Type -TypeDefinition ($cs+"`n"+$mock) # declarations+fake, never call Win32

$tokens=$null; $errors=$null
$ast=[System.Management.Automation.Language.Parser]::ParseInput($text,[ref]$tokens,[ref]$errors)
if($errors.Count){throw ($errors | Out-String)}
foreach($name in @('Assert-True','Click-FrameBarrier','Click-Action')) {
 $f=$ast.FindAll({param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst]},$true) | Where-Object {$_.Name -eq $name}
 if(@($f).Count -ne 1){throw ('Missing function '+$name)}
 . ([scriptblock]::Create($f.Extent.Text.Replace('[PcProbe]::','[PcClickMock]::')))
}
function Foreground {}
function Step($name) {}
function Client-Origin {return [pscustomobject]@{X=0;Y=0}}
function Read-State {return [pscustomobject]@{hits=@([pscustomobject]@{enabled=$true;action='Lifecycle(DiscardExit)';rect=@(0,0,100,100)});physical_viewport=@(1280,720)}}
function Refresh-Frames {$script:Waits++;if([PcClickMock]::Exited){throw 'Game exited unexpectedly'}}
$script:H=[IntPtr]::Zero
# Reproduce v2 defect using real Click-Action function with fake OS API.
[PcClickMock]::CloseOnDown=$true; $script:Waits=0; $caught=$false
try {Click-Action 'Lifecycle(DiscardExit)'} catch {if($_.Exception.Message -eq 'Game exited unexpectedly'){$caught=$true}else{throw}}
Assert-True ($caught -and [PcClickMock]::Releases -eq 1) 'Old path must reproduce failure and still release mouse'
# Same function, v3 exit branch. Already-dead child is expected, not a new-frame source.
[PcClickMock]::Exited=$false;[PcClickMock]::Releases=0;$script:Waits=0
Click-Action 'Lifecycle(DiscardExit)' -ExpectedExit
Assert-True ([PcClickMock]::Exited -and $script:Waits -eq 0 -and [PcClickMock]::Releases -eq 1) 'Expected close must skip BOTH barriers and release mouse'
# Non-exit buttons keep their original synchronization.
[PcClickMock]::CloseOnDown=$false;[PcClickMock]::Exited=$false;[PcClickMock]::Releases=0;$script:Waits=0
Click-Action 'Lifecycle(DiscardExit)'
Assert-True ($script:Waits -eq 2 -and [PcClickMock]::Releases -eq 1) 'Ordinary click requires two frame barriers'
Assert-True ($text.Contains("Click-Action 'Lifecycle(DiscardExit)' -ExpectedExit")) 'Call site must opt into expected close'
Write-Output 'CLICK-EXIT PASS: v2 failure reproduced with fake dead child; v3 real function skips two frame barriers on expected close; ordinary buttons still wait; mouse always released. Win32 NOT invoked.'
