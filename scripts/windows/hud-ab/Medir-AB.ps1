param([switch]$Smoke, [switch]$SelfTest)
# Windows PowerShell 5.1+. Matched Windows A/B, local-only, isolated demo.
# A is a newly matched recompilation, NOT the historical archived r7 EXE.
$ErrorActionPreference = 'Stop'
function Assert-True($condition, [string]$message) { if (-not $condition) { throw $message } }
function Key-Message([byte]$vk, [bool]$up) {
    # Match the scancodes decoded by minifb WM_KEYDOWN/WM_KEYUP, not VK alone.
    $scan=switch($vk) {32 {0x39}; 76 {0x26}; default {throw "Unsupported pilot key"}}
    $value=[long]1 -bor ([long]$scan -shl 16)
    if($up) {$value=$value -bor [long]3221225472}
    return [IntPtr]$value
}
function Click-FrameBarrier([bool]$ExpectedExit, [scriptblock]$waitForFrames) {
    # Exit actions may destroy the window before mouse-up. Never wait for their frames.
    if (-not $ExpectedExit) { & $waitForFrames }
}
function Median($values) {
    $a = @($values | Sort-Object); Assert-True ($a.Count -gt 0) 'Empty median'
    if ($a.Count % 2) { return [double]$a[[int][Math]::Floor($a.Count/2)] }
    return ([double]$a[$a.Count/2-1]+[double]$a[$a.Count/2])/2
}
function Check-State($a, $b, [bool]$paused) {
    Assert-True ($b.screen -eq 'Playing') 'Game left Playing screen'
    Assert-True ([bool]$b.paused -eq $paused) 'Pause state changed'
    Assert-True ($b.camera -eq $a.camera) 'Camera changed'
    Assert-True (($b.physical_viewport -join ',') -eq ($a.physical_viewport -join ',')) 'Viewport changed'
    Assert-True ($b.entities -eq $a.entities) 'Entity count changed'
    if ($paused) { Assert-True ($b.world_signature -eq $a.world_signature) 'Paused world changed' }
}
function Rate($a, $b) {
    $dt = [double]$b.seconds - [double]$a.seconds
    Assert-True ($dt -ge 30) 'Measured window shorter than 30 seconds'
    Assert-True ($b.frame -gt $a.frame) 'No new rendered frames'
    return ([double]$b.frame-[double]$a.frame)/$dt
}
function New-ABPlans([bool]$short) {
    $plans=@()
    $modes=@('throughput','cpu_submit')
    if($short) {$modes=@('cpu_submit')}
    foreach($mode in $modes) {
        $order=@('A','B','B','A','B','A','A','B')
        if($short) {$order=@('A','B')}
        for($i=0;$i -lt $order.Count;$i++) {
            $variant=$order[$i]; $prefix=if($mode -eq 'throughput'){'normal'}else{'perfil-cpu'}
            $plans+=,@{name=('{0}-{1:d2}-{2}' -f $prefix,($i+1),$variant);variant=$variant;mode=$mode;night=$false;paused=$false;block=([int][Math]::Floor($i/4)+1);position=($i+1)}
        }
    }
    return $plans
}
function AB-Summary($rows) {
    $summary=@()
    foreach($mode in @('throughput','cpu_submit')) { foreach($variant in @('A','B')) {
        $g=@($rows | Where-Object {$_.mode -eq $mode -and $_.variant -eq $variant -and $_.valid})
        if($g.Count) {
            $hud=$null; if($mode -eq 'cpu_submit') {$hud=Median @($g | ForEach-Object {$_.stage_median_ms.hud_cpu_ms})}
            $summary+=,@{mode=$mode;variant=$variant;samples=$g.Count;median_fps=(Median @($g | ForEach-Object {$_.fps}));hud_cpu_median_ms=$hud}
        }
    } }
    return $summary
}
if ($SelfTest) {
    Assert-True ((Median @(3,1,2)) -eq 2) 'Odd median'
    Assert-True ((Median @(4,1,3,2)) -eq 2.5) 'Even median'
    Assert-True ((Rate @{seconds=0;frame=1} @{seconds=30;frame=1501}) -eq 50) 'Frame rate'
    $s = [pscustomobject]@{screen='Playing';paused=$true;camera='fixed';physical_viewport=@(1280,720);entities=60;world_signature='abc'}
    Check-State $s $s $true
    $caught=0
    foreach ($field in @('screen','paused','camera','physical_viewport','entities','world_signature')) {
        $b = $s | ConvertTo-Json | ConvertFrom-Json
        switch($field) { 'paused' {$b.paused=$false}; 'physical_viewport' {$b.physical_viewport=@(800,600)}; 'entities' {$b.entities=1}; default {$b.$field='changed'} }
        try { Check-State $s $b $true } catch { $caught++ }
    }
    Assert-True ($caught -eq 6) 'Invariant negative tests'
    $caught=$false; try { Rate @{seconds=0;frame=1} @{seconds=29;frame=300} } catch {$caught=$true}
    Assert-True $caught 'Short windows must fail'
    foreach($vk in @(32,76)) {
        $scan=if($vk -eq 32){0x39}else{0x26}
        $down=(Key-Message $vk $false).ToInt64(); $up=(Key-Message $vk $true).ToInt64()
        Assert-True ((($down -shr 16) -band 0x1ff) -eq $scan) 'WM_KEYDOWN scancode decoding regression'
        Assert-True ((($up -shr 16) -band 0x1ff) -eq $scan) 'WM_KEYUP scancode decoding regression'
        Assert-True (($down -band 0xc0000000L) -eq 0 -and ($up -band 0xc0000000L) -eq 0xc0000000L) 'Transition bits'
        Assert-True (($down -band 0xffff) -eq 1) 'Repeat count'
    }
    Assert-True ((([long]0 -shr 16) -band 0x1ff) -eq 0) 'Old zero-scancode fixture'
    $script:barrierCalls=0
    Click-FrameBarrier $false {$script:barrierCalls++}
    Assert-True ($script:barrierCalls -eq 1) 'Normal click must synchronize frames'
    Click-FrameBarrier $true {throw 'Exited game cannot render another frame'}
    Assert-True ($script:barrierCalls -eq 1) 'Expected exit must bypass both frame barriers'
    $plans=@(New-ABPlans $false)
    Assert-True ($plans.Count -eq 16 -and @($plans.name | Sort-Object -Unique).Count -eq 16) 'Full A/B plan count/unique names'
    foreach($mode in @('throughput','cpu_submit')) {
        $p=@($plans | Where-Object {$_.mode -eq $mode})
        Assert-True (($p.variant -join '') -eq 'ABBABAAB') 'Counterbalanced ABBA/BAAB order'
        Assert-True (@($p | Where-Object {$_.variant -eq 'A'}).Count -eq 4 -and @($p | Where-Object {$_.variant -eq 'B'}).Count -eq 4) 'Balanced four repetitions'
    }
    Assert-True (@(New-ABPlans $true).Count -eq 2) 'Short A/B must not masquerade as full'
    $fake=@()
    foreach($mode in @('throughput','cpu_submit')) { foreach($v in @('A','B')) { $fake+=,[pscustomobject]@{mode=$mode;variant=$v;valid=$true;fps=50;stage_median_ms=@{hud_cpu_ms=2}} } }
    $sum=@(AB-Summary $fake)
    Assert-True ($sum.Count -eq 4 -and @($sum | Where-Object {$_.mode -eq 'throughput' -and $null -ne $_.hud_cpu_median_ms}).Count -eq 0) 'Do not mix diagnostic HUD and normal FPS'
    $rejected=[pscustomobject]@{mode='cpu_submit';variant='A';valid=$false;fps=9999;stage_median_ms=@{hud_cpu_ms=9999}}
    $sum2=@(AB-Summary @($fake+$rejected))
    Assert-True (@($sum2 | Where-Object {$_.variant -eq 'A' -and $_.mode -eq 'cpu_submit' -and $_.samples -eq 1 -and $_.hud_cpu_median_ms -eq 2}).Count -eq 1) 'Failed measurements must not enter summaries'
    Write-Output 'AB PLAN PASS: 16 unique runs; ABBA/BAAB per mode; 4 per variant; smoke 2; normal/profile summaries kept separate.'
    Write-Output 'EXIT REGRESSION PASS: normal clicks wait; expected exit skips frame wait even when callback would report dead process.'
    Write-Output 'KEY REGRESSION PASS: Space39/L26, down/up decoding, release bits, repeat count; zero-scan input cannot select either key.'
    Write-Output 'SELFTEST PASS: medians, FPS, short-window rejection, six state-change rejections.'
    exit 0
}
Assert-True ($env:OS -eq 'Windows_NT') 'This measurement requires Windows. SelfTest is portable.'
$Root = $PSScriptRoot
$manifest = Get-Content -Encoding UTF8 -LiteralPath (Join-Path $Root 'MANIFIESTO.json') -Raw | ConvertFrom-Json
foreach ($f in $manifest.files) {
    Assert-True ((Get-FileHash -LiteralPath (Join-Path $Root $f.path) -Algorithm SHA256).Hash -eq $f.sha256) ('Package file changed: '+$f.path)
}
Assert-True ($manifest.variants.A.sha256 -ne $manifest.variants.B.sha256) 'A/B binaries must differ'
Assert-True (@(Get-Process -Name 'A-referencia','B-candidato','Autofact-experimental','autofact' -ErrorAction SilentlyContinue).Count -eq 0) 'Close other Autofact windows first.'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class PcProbe {
 [StructLayout(LayoutKind.Sequential)] public struct R {public int L,T,Ri,B;}
 [StructLayout(LayoutKind.Sequential)] public struct P {public int X,Y;}
 [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h,out R r);
 [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h,ref P p);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern void mouse_event(uint flags,uint x,uint y,uint data,UIntPtr extra);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h,int n);
 [DllImport("user32.dll")] public static extern bool AdjustWindowRectEx(ref R r,uint style,bool menu,uint ex);
 [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int he,uint flags);
}
'@
[void][PcProbe]::SetProcessDPIAware()
$Session = Join-Path $Root ('resultados\'+(Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[guid]::NewGuid().ToString('N').Substring(0,6))
$Share = Join-Path $Session 'para-compartir'; New-Item -ItemType Directory -Path $Share -Force | Out-Null
function Json-File($value, $path) { $value | ConvertTo-Json -Depth 32 | Set-Content -LiteralPath $path -Encoding UTF8 }
$Checkpoint='startup'
function Step([string]$name) {
    $script:Checkpoint=$name
    if($script:Share) { Add-Content -LiteralPath (Join-Path $script:Share 'pasos.log') -Encoding UTF8 -Value ((Get-Date -Format 'HH:mm:ss.fff')+' '+$name) }
}
function Read-State {
    for ($attempt=0; $attempt -lt 30; $attempt++) {
        try { return (Get-Content -Encoding UTF8 -LiteralPath $script:StatePath -Raw | ConvertFrom-Json) } catch { Start-Sleep -Milliseconds 100 }
    }
    throw 'QA state missing/unreadable. See sanitized startup log.'
}
function Wait-State([scriptblock]$condition, [int]$seconds=60) {
    $timer=[Diagnostics.Stopwatch]::StartNew()
    while ($timer.Elapsed.TotalSeconds -lt $seconds) {
        $script:Game.Refresh(); Assert-True (-not $script:Game.HasExited) 'Game exited unexpectedly'
        try { $s=Read-State } catch { Start-Sleep -Milliseconds 100; continue }
        if (& $condition $s) { return $s }
        Start-Sleep -Milliseconds 100
    }
    throw ('Timed out waiting for game state; step='+$script:Checkpoint+'; frame='+$s.frame+'; screen='+$s.screen+'; paused='+$s.paused)
}
function Foreground {
    Assert-True ([PcProbe]::GetForegroundWindow() -eq $script:H) 'Focus lost. Do not switch applications during measurement; rerun the test.'
}
function Refresh-Frames {
    $old=Read-State
    [void](Wait-State {param($s) $s.frame -ge ($old.frame+4)} 30)
}
function Press-Key([byte]$vk) {
    Foreground; Step ('key-down-'+$vk)
    try {
        Assert-True ([PcProbe]::PostMessage($script:H,0x100,[IntPtr][int]$vk,(Key-Message $vk $false))) 'WM_KEYDOWN failed'
        Start-Sleep -Milliseconds 250; Refresh-Frames
    } finally { [void][PcProbe]::PostMessage($script:H,0x101,[IntPtr][int]$vk,(Key-Message $vk $true)) }
    Step ('key-up-'+$vk)
    Refresh-Frames
}
function Client-Origin {
    $p=New-Object PcProbe+P; Assert-True ([PcProbe]::ClientToScreen($script:H,[ref]$p)) 'ClientToScreen failed'; return $p
}
function Click-Action([string]$action, [switch]$ExpectedExit) {
    Foreground; Step ('click-'+$action); $s=Read-State; $hits=@($s.hits | Where-Object {$_.enabled -and $_.action -eq $action})
    Assert-True ($hits.Count -eq 1) ('Missing/ambiguous UI action: '+$action)
    $r=New-Object PcProbe+R; Assert-True ([PcProbe]::GetClientRect($script:H,[ref]$r)) 'Client rectangle unavailable'
    $p=Client-Origin; $hit=$hits[0].rect
    $x=$p.X+[int](($hit[0]+$hit[2]/2)*$r.Ri/$s.physical_viewport[0]); $y=$p.Y+[int](($hit[1]+$hit[3]/2)*$r.B/$s.physical_viewport[1])
    [void][PcProbe]::SetCursorPos($x,$y); Foreground
    try { [PcProbe]::mouse_event(2,0,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 250; Click-FrameBarrier ([bool]$ExpectedExit) { Refresh-Frames } }
    finally { [PcProbe]::mouse_event(4,0,0,0,[UIntPtr]::Zero) }
    Click-FrameBarrier ([bool]$ExpectedExit) { Refresh-Frames }
}
function Screenshot([string]$path) {
    Foreground; $r=New-Object PcProbe+R; Assert-True ([PcProbe]::GetClientRect($script:H,[ref]$r)) 'No client rect'
    $p=Client-Origin; $area=[Drawing.Rectangle]::new($p.X,$p.Y,$r.Ri,$r.B)
    Assert-True ([Windows.Forms.SystemInformation]::VirtualScreen.Contains($area)) 'Game window is clipped; cannot capture complete client'
    $bmp=[Drawing.Bitmap]::new($r.Ri,$r.B); $g=[Drawing.Graphics]::FromImage($bmp)
    try { $g.CopyFromScreen($p.X,$p.Y,0,0,$bmp.Size); $bmp.Save($path,[Drawing.Imaging.ImageFormat]::Png) }
    finally { $g.Dispose(); $bmp.Dispose() }
}
function Sample-State($timer) {
    $a=$timer.Elapsed.TotalSeconds; $s=Read-State; $b=$timer.Elapsed.TotalSeconds
    return [pscustomobject]@{seconds=($a+$b)/2;read_ms=($b-$a)*1000;frame=[long]$s.frame;state=$s}
}
$rows=[Collections.Generic.List[object]]::new(); $Game=$null; $failure=$null
$OldEnv=@{}; Get-ChildItem Env: | Where-Object {$_.Name -like 'AUTOFACT*' -or $_.Name -like 'LIBGL*' -or $_.Name -like 'MESA*' -or $_.Name -eq 'GALLIUM_DRIVER'} | ForEach-Object { $OldEnv[$_.Name]=$_.Value; [Environment]::SetEnvironmentVariable($_.Name,$null,'Process') }
try {
    $gpu=@(Get-CimInstance Win32_VideoController | Select-Object Name,DriverVersion,DriverDate,VideoProcessor,CurrentHorizontalResolution,CurrentVerticalResolution,CurrentRefreshRate)
    $cpu=@(Get-CimInstance Win32_Processor | Select-Object Name,NumberOfCores,NumberOfLogicalProcessors)
    $os=Get-CimInstance Win32_OperatingSystem | Select-Object Caption,Version,BuildNumber,OSArchitecture
    $mem=(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory
    Json-File @{gpu=$gpu;cpu=$cpu;os=$os;ram_bytes=$mem;powershell=$PSVersionTable.PSVersion.ToString();screens=@([Windows.Forms.Screen]::AllScreens | ForEach-Object {@{bounds=$_.Bounds.ToString();primary=$_.Primary}});privacy='No serials, hostname, user, network info or full dxdiag requested. Captures request game client region only; overlays/notifications may appear. Inspect before sharing.'} (Join-Path $Share 'equipo.json')
    Write-Host 'Autofact HUD A/B: comparacion local aislada. No se sube nada. No usar raton/teclado ni cambiar de ventana.'
    Write-Host 'Deja el equipo conectado a corriente. No cambies resolucion, DPI, energia o VSync durante la prueba.'
    Write-Host 'Inicio en 8 segundos. Para cancelar, cierra el juego; se conservara un informe parcial.'
    Start-Sleep -Seconds 8
    $plans=@(New-ABPlans ([bool]$Smoke))
    $Profile=$false
    Copy-Item -LiteralPath (Join-Path $Root 'BUILD_PAIR.json') -Destination (Join-Path $Share 'BUILD_PAIR.json')
    $reference=$null; $referenceRenderer=$null
    foreach ($plan in $plans) {
        $Profile=($plan.mode -eq 'cpu_submit')
        $binary=$manifest.variants.($plan.variant)
        $Exe=Join-Path $Root $binary.path
        $gameHash=(Get-FileHash -LiteralPath $Exe -Algorithm SHA256).Hash.ToLower()
        Assert-True ($gameHash -eq $binary.sha256) 'Variant EXE hash changed'
        $name=$plan.name; Write-Host ('Midiendo '+$name+' ...')
        $runDir=Join-Path $Session $name; New-Item -ItemType Directory $runDir | Out-Null
        $env:AUTOFACT_DATA_DIR=Join-Path $runDir 'datos-aislados'; $env:AUTOFACT_QA_DIR=Join-Path $runDir 'qa'; $StatePath=Join-Path $env:AUTOFACT_QA_DIR 'state.json'
        $profilePath=Join-Path $Share ($name+'-etapas.csv')
        if ($Profile) { $env:AUTOFACT_RENDER_PROFILE=$profilePath; $env:AUTOFACT_RENDER_PROFILE_SYNC=if($plan.mode -eq 'serialized_finish'){'1'}else{'0'} }
        else { Remove-Item Env:AUTOFACT_RENDER_PROFILE,Env:AUTOFACT_RENDER_PROFILE_SYNC -ErrorAction SilentlyContinue }
        $stderr=Join-Path $runDir 'stderr.log'; $stdout=Join-Path $runDir 'stdout.log'
        $Game=Start-Process -FilePath $Exe -WorkingDirectory $runDir -PassThru -RedirectStandardError $stderr -RedirectStandardOutput $stdout
        try {
            # Force the process handle open while the child is alive. Otherwise, after exit
            # Windows may deny a query handle and .NET returns ExitCode as null (neither 0 nor error).
            $null=$Game.Handle
            Step ($name+'-wait-start'); [void](Wait-State {param($s) $s.screen -eq 'Start'})
            $Game.Refresh(); $H=$Game.MainWindowHandle; Assert-True ($H -ne [IntPtr]::Zero) 'Game window not found'
            $work=[Windows.Forms.Screen]::PrimaryScreen.WorkingArea; $w=[Math]::Min(1280,$work.Width-48); $height=[Math]::Min(720,$work.Height-100)
            Assert-True ($w -ge 800 -and $height -ge 450) 'Desktop too small for reproducible test'
            $rect=New-Object PcProbe+R; $rect.Ri=$w; $rect.B=$height
            [void][PcProbe]::AdjustWindowRectEx([ref]$rect,[uint32][PcProbe]::GetWindowLong($H,-16),$false,[uint32][PcProbe]::GetWindowLong($H,-20))
            [void][PcProbe]::SetWindowPos($H,[IntPtr]::Zero,($work.X+16),($work.Y+16),($rect.Ri-$rect.L),($rect.B-$rect.T),0)
            [void][PcProbe]::SetForegroundWindow($H); Start-Sleep -Seconds 1; Refresh-Frames; Foreground
            $log=Get-Content -Encoding UTF8 -LiteralPath $stderr -Raw
            Assert-True ($log -match 'Renderer: OpenGL 3.3;' -and $log -notmatch 'Activando respaldo CPU') 'OpenGL renderer not confirmed; CPU fallback must not count as GPU measurement'
            $renderer=($log -split "`n" | Where-Object {$_ -match 'Renderer:'}) -join '; '
            Click-Action 'Lifecycle(Demo)'; [void](Wait-State {param($s) $s.screen -eq 'Playing'})
            if (-not (Read-State).paused) { Press-Key 32 }
            Step 'verify-paused-before-focus'; [void](Wait-State {param($s) $s.paused}); Click-Action 'Focus'
            Press-Key 76; if ($plan.night) { Press-Key 76 }
            $solar=(Read-State).status
            Assert-True (($plan.night -and $solar -like 'Noche Fija*') -or (-not $plan.night -and $solar -like 'Sol Fijo*')) 'Fixed lighting could not be verified'
            $origin=Client-Origin; [void][PcProbe]::SetCursorPos(($origin.X+$w-20),($origin.Y+$height-20)); Refresh-Frames
            if (-not $plan.paused) { Press-Key 32 }
            [void](Wait-State {param($s) [bool]$s.paused -eq [bool]$plan.paused})
            Step 'warmup-5s'; Start-Sleep -Seconds 5; Foreground; Step 'measuring'
            $timer=[Diagnostics.Stopwatch]::StartNew(); $first=Sample-State $timer; $samples=[Collections.Generic.List[object]]::new(); $samples.Add($first); $lastAdvance=$first.seconds; $observedFrame=$first.frame
            $profileStart=0; if($Profile) {$profileStart=@(Get-Content -Encoding UTF8 -LiteralPath $profilePath).Count-1}
            while ($timer.Elapsed.TotalSeconds -lt 30.25) {
                Start-Sleep -Milliseconds 200; Foreground; $sample=Sample-State $timer
                Check-State $first.state $sample.state ([bool]$plan.paused)
                $samples.Add($sample)
                if ($sample.frame -gt $observedFrame) {$lastAdvance=$sample.seconds; $observedFrame=$sample.frame}
                Assert-True (($sample.seconds-$lastAdvance) -lt 12) 'Frame counter stalled for 12 seconds'
            }
            $last=$samples[$samples.Count-1]; $fps=Rate $first $last
            $profileEnd=0; if($Profile) {$profileEnd=@(Get-Content -Encoding UTF8 -LiteralPath $profilePath).Count-1}
            if ($null -eq $reference) { $reference=$first.state; $referenceRenderer=$renderer }
            Assert-True ($renderer -eq $referenceRenderer) 'Renderer changed across A/B runs'
            Assert-True ($reference.camera -eq $first.state.camera -and ($reference.physical_viewport -join ',') -eq ($first.state.physical_viewport -join ',') -and $reference.entities -eq $first.state.entities) 'Cross-run camera/viewport/entity mismatch'
            Json-File $first.state (Join-Path $Share ($name+'-inicio.json')); Json-File $last.state (Join-Path $Share ($name+'-fin.json'))
            $samples | Select-Object seconds,frame,read_ms,@{Name='screen';Expression={$_.state.screen}},@{Name='paused';Expression={$_.state.paused}},@{Name='camera';Expression={$_.state.camera}},@{Name='viewport';Expression={$_.state.physical_viewport -join 'x'}},@{Name='entities';Expression={$_.state.entities}},@{Name='world_signature';Expression={$_.state.world_signature}} | Export-Csv -LiteralPath (Join-Path $Share ($name+'-muestras.csv')) -NoTypeInformation -Encoding UTF8
            Screenshot (Join-Path $Share ($name+'.png'))
            $row=[ordered]@{case=$name;variant=$plan.variant;game_sha256=$gameHash;block=$plan.block;position=$plan.position;mode=$plan.mode;night=[bool]$plan.night;paused=[bool]$plan.paused;fps=$fps;elapsed_seconds=($last.seconds-$first.seconds);rendered_frames=($last.frame-$first.frame);camera=$first.state.camera;viewport=$first.state.physical_viewport;entities=$first.state.entities;renderer=$renderer;profile_row_start=$profileStart;profile_row_end=$null;stage_median_ms=$null;measurement_recorded=$true;shutdown_verified=$false;exit_code=$null;valid=$false}
            Json-File $row (Join-Path $Share ($name+'-medicion.json'))
            # Close only this isolated child; discard its demo through normal UI.
            [void][PcProbe]::PostMessage($H,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
            $closing=[Diagnostics.Stopwatch]::StartNew()
            while ($closing.Elapsed.TotalSeconds -lt 15) {
                $Game.Refresh(); if($Game.HasExited){break}
                $closeState=Read-State
                if ($closeState.screen -eq 'ConfirmExit') { Click-Action 'Lifecycle(DiscardExit)' -ExpectedExit; break }
                Start-Sleep -Milliseconds 100
            }
            Assert-True ($Game.WaitForExit(15000)) 'Game did not close after discard'
            Assert-True ($Game.ExitCode -eq 0) 'Game exited with error'
            $row.shutdown_verified=$true; $row.exit_code=$Game.ExitCode
            if ($Profile) {
                $pr=@(Import-Csv -LiteralPath $profilePath); $row.profile_row_end=$profileEnd; $cut=@($pr | Select-Object -Skip $profileStart -First ($profileEnd-$profileStart))
                Assert-True ($cut.Count -gt 0) 'No stage profile rows; diagnostic is incomplete'
                foreach($p in $cut) {
                    Assert-True ($p.mode -eq 'cpu_submit' -and $p.paused -eq '0' -and [int]$p.width -eq $first.state.physical_viewport[0] -and [int]$p.height -eq $first.state.physical_viewport[1]) 'Unexpected profile row mode/pause/viewport'
                }
                $stats=[ordered]@{}; foreach ($key in $cut[0].PSObject.Properties.Name) { if($key.EndsWith('_ms')) { $stats[$key]=Median @($cut | ForEach-Object {[double]::Parse($_.$key,[Globalization.CultureInfo]::InvariantCulture)}) } }; $row.stage_median_ms=$stats
            }
            $row.valid=$true
            Json-File $row (Join-Path $Share ($name+'-medicion.json'))
            $rows.Add([pscustomobject]$row)
        } finally {
            if ($null -ne $Game) { $Game.Refresh(); if(-not $Game.HasExited){Stop-Process -Id $Game.Id -Force -ErrorAction SilentlyContinue}; $Game=$null }
            if (Test-Path -LiteralPath $stderr) {
                $text=Get-Content -Encoding UTF8 -LiteralPath $stderr -Raw
                if($null -ne $text) { $text=$text.Replace($Root,'<PAQUETE>').Replace($env:USERPROFILE,'<PERFIL>'); $text | Set-Content -LiteralPath (Join-Path $Share ($name+'-motor.log')) -Encoding UTF8 }
            }
        }
    }
} catch { $failure=$_.Exception.Message.Replace($Root,'<PAQUETE>').Replace($env:USERPROFILE,'<PERFIL>'); Write-Host ('PRUEBA INCOMPLETA: '+$failure) -ForegroundColor Red
    $failureStack=([string]$_.ScriptStackTrace).Replace($Root,'<PAQUETE>').Replace($env:USERPROFILE,'<PERFIL>')
    try { Json-File (Read-State) (Join-Path $Share 'FALLO-ultimo-estado.json') } catch {}
    Json-File @{step=$Checkpoint;error=$failure;script_stack=$failureStack} (Join-Path $Share 'FALLO-piloto.json')
}
finally {
    if ($null -ne $Game) { $Game.Refresh(); if(-not $Game.HasExited){Stop-Process -Id $Game.Id -Force -ErrorAction SilentlyContinue} }
    Get-ChildItem Env: | Where-Object {$_.Name -like 'AUTOFACT*'} | ForEach-Object {[Environment]::SetEnvironmentVariable($_.Name,$null,'Process')}
    foreach($key in $OldEnv.Keys) {[Environment]::SetEnvironmentVariable($key,$OldEnv[$key],'Process')}
}
$summary=@(AB-Summary @($rows.ToArray()))
$result=@{schema=3;pilot_version='hud-ab-1';smoke=[bool]$Smoke;expected_runs=$(if($Smoke){2}else{16});last_step=$Checkpoint;complete=($null -eq $failure -and $rows.Count -eq $plans.Count);error=$failure;variants=$manifest.variants;runs=@($rows.ToArray());summary=$summary;optimization_accepted=$false;limits=@(
'A is a matched recompilation, NOT the historical archived r7 EXE. Same source/compiler/flags except radar lookup.',
'Full suite: ABBA/BAAB per mode, four runs per variant per mode. Smoke is only two diagnostic runs.',
'CPU-submit profile HUD time is diagnostic wall time. Normal FPS has no profile. Never mix these modes.',
'60 FPS target and requested VSync unchanged; less CPU work does not promise higher FPS.',
'QA-observed throughput, not per-frame p95/1% low or GPU timer queries. QA/profile writes add overhead.',
'Only demo, fixed day-running, one camera. No universal stability/visual/large-world certification.',
'Profile boundaries are observed file-row counts, approximate vs QA frames. Screenshots taken after measured boundary.',
'Screenshots are evidence of appearance, not exact cross-run pixel equivalence of a moving simulation.',
'No driver/system settings changed, no automatic upload, no normal saves read or included.',
'Preparation includes Linux PowerShell parser/mocks and Wine tests; physical Windows/PowerShell 5.1 remains to validate.',
'Completion certifies collection only, never automatically accepts an optimization.')}
Json-File $result (Join-Path $Share 'RESULTADOS.json')
$shareZip=$Session+'-PARA-COMPARTIR.zip'; Compress-Archive -Path (Join-Path $Share '*') -DestinationPath $shareZip
Write-Host ('Archivo para devolver: '+$shareZip) -ForegroundColor Cyan
if (-not $result.complete) { exit 1 }
Write-Host 'Prueba finalizada. Revisa el ZIP antes de enviarlo. No se ha subido nada.' -ForegroundColor Green
