# Measure the full LitePet process tree in a private test profile, one case at a time.
[CmdletBinding()]
param(
    [ValidateRange(10,100)][int]$Seconds=60,
    [ValidateRange(3,30)][int]$Warmup=15,
    [ValidateSet('pet','wallpaper','both','groups','panel','house','closed','native','native_full')][string[]]$Cases=@('pet','wallpaper','both'),
    [switch]$Offline
)
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
if ($env:OS -ne 'Windows_NT') { throw 'This test needs an interactive Windows desktop.' }
$logical=[Environment]::ProcessorCount
$reportDir=New-Item -ItemType Directory -Force -Path (Join-Path $root 'target/measure')
$run=Get-Date -Format 'yyyyMMdd-HHmmss'
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class LitePetTestWindow {
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr hwnd,out uint pid);
    [DllImport("user32.dll")] private static extern bool PostMessageW(IntPtr hwnd,uint msg,IntPtr w,IntPtr l);
    public static void Close(long hwnd, uint owner) {
        uint pid;
        if (GetWindowThreadProcessId((IntPtr)hwnd,out pid)!=0 && pid==owner)
            PostMessageW((IntPtr)hwnd,0x0010,IntPtr.Zero,IntPtr.Zero);
    }
}
"@

function Get-LitePetCounters([int]$OwnerId,$Roles) {
    $processes=@{}
    $children=@{}
    $fields=@('IDProcess','CreatingProcessID','PercentProcessorTime','Timestamp_Sys100NS','WorkingSetPrivate','WorkingSet','PrivateBytes')
    foreach($row in (Get-CimInstance -ClassName Win32_PerfRawData_PerfProc_Process -Property $fields)){
        $id=[int]$row.IDProcess
        if($id -le 0){continue}
        $processes[$id]=$row
        $parentId=[int]$row.CreatingProcessID
        $children[$parentId]=@($children[$parentId]) + $id
    }
    if(!$processes.ContainsKey($OwnerId)){throw "Process $OwnerId not present in counters"}
    $times=@{}
    $pending=[Collections.Generic.Queue[int]]::new()
    $pending.Enqueue($OwnerId)
    $privateSet=0L
    $workingSet=0L
    $commit=0L
    $memory=@{gpu=0L;renderer=0L;browser=0L;other=0L}
    while($pending.Count){
        $id=$pending.Dequeue()
        if($times.ContainsKey($id)){continue}
        $p=$processes[$id]
        $times[$id]=[long]$p.PercentProcessorTime
        $privateSet+=[long]$p.WorkingSetPrivate
        $workingSet+=[long]$p.WorkingSet
        $commit+=[long]$p.PrivateBytes
        if($id -ne $OwnerId){
            $role=$Roles."$id"
            if (!$role){$role='other'}
            $memory[$role]+=[long]$p.WorkingSetPrivate
        }
        foreach($child in $children[$id]){if($child){$pending.Enqueue($child)}}
    }
    [pscustomobject]@{
        clock=[long]$processes[$OwnerId].Timestamp_Sys100NS
        times=$times
        privateMiB=$privateSet/1MB
        totalMiB=$workingSet/1MB
        commitMiB=$commit/1MB
        gpuMiB=$memory.gpu/1MB
        rendererMiB=$memory.renderer/1MB
        browserMiB=$memory.browser/1MB
        otherMiB=$memory.other/1MB
        hostMiB=$processes[$OwnerId].WorkingSetPrivate/1MB
    }
}

function Measure-LitePetCase([string]$Scenario,[string]$TestBinary){
    $start=[Diagnostics.ProcessStartInfo]::new($TestBinary)
    $start.Arguments='--ignored --exact app::measurement::'+$Scenario+' --nocapture --test-threads=1'
    $start.UseShellExecute=$false
    $start.CreateNoWindow=$true
    $start.RedirectStandardOutput=$true
    $start.RedirectStandardError=$true
    $start.WorkingDirectory=$root
    $start.EnvironmentVariables['TEMP']=$reportDir.FullName
    $start.EnvironmentVariables['TMP']=$reportDir.FullName
    $proc=[Diagnostics.Process]::Start($start)
    $errors=$proc.StandardError.ReadToEndAsync()
    $info=$null
    $samples=[Collections.Generic.List[object]]::new()
    try {
        while($null -ne ($line=$proc.StandardOutput.ReadLine())){
            if($line -match 'LITEPET_READY (.+)$'){
                $info=$Matches[1]|ConvertFrom-Json
                break
            }
        }
        if(!$info -or $info.pid -ne $proc.Id){throw "Fixture was not ready. $($errors.GetAwaiter().GetResult())"}
        "$Scenario starting, $Warmup s warm-up. $($info |ConvertTo-Json -Compress)" | Write-Host
        Start-Sleep -Seconds $Warmup
        $prev=Get-LitePetCounters $proc.Id $info.render.roles
        $t0=$prev.clock
        $cpuTime=0L
        $hostTime=0L
        $byRole=@{gpu=0L;renderer=0L;browser=0L;other=0L}
        $clock=[Diagnostics.Stopwatch]::StartNew()
        $next=2000
        do {
            $sleep=$next-$clock.ElapsedMilliseconds
            if($sleep -gt 0){Start-Sleep -Milliseconds $sleep}
            $next+=2000
            $now=Get-LitePetCounters $proc.Id $info.render.roles
            $duration=$now.clock-$prev.clock
            if ($duration -le 0){continue}
            $delta=0L
            foreach ($id in $now.times.Keys){
                $amount=[Math]::Max(0L,($now.times[$id]-[long]$prev.times[$id]))
                $delta+=$amount
                if ($id -ne $proc.Id) {
                    $role=$info.render.roles."$id"
                    if (!$role){$role='other'}
                    $byRole[$role]+=$amount
                }
            }
            $cpuTime+=$delta
            $hostTime+=$now.times[$proc.Id]-$prev.times[$proc.Id]
            $samples.Add([pscustomobject]@{
                elapsed=[math]::Round(($now.clock-$t0)/1e7,2)
                processes=$now.times.Count
                cpu=[math]::Round(100*$delta/$duration/$logical,3)
                privateMiB=[math]::Round($now.privateMiB,2)
                totalMiB=[math]::Round($now.totalMiB,2)
                commitMiB=[math]::Round($now.commitMiB,2)
                gpuMiB=[math]::Round($now.gpuMiB,2)
                rendererMiB=[math]::Round($now.rendererMiB,2)
                browserMiB=[math]::Round($now.browserMiB,2)
                otherMiB=[math]::Round($now.otherMiB,2)
                hostMiB=[math]::Round($now.hostMiB,2)
            })
            $prev=$now
        }while($clock.Elapsed.TotalSeconds -lt $Seconds)
    } finally {
        if($info){[LitePetTestWindow]::Close($info.hwnd,$proc.Id)}
        if(!$proc.WaitForExit(15000)){throw 'Timed out waiting for the isolated test to close.'}
    }
    $log=$proc.StandardOutput.ReadToEnd()
    if($proc.ExitCode -ne 0 -or $log -notmatch 'LITEPET_DONE'){throw "$log $($errors.GetAwaiter().GetResult())"}
    $proc.Dispose()
    $fps=$null
    if ($info.wall) {
        if ($log -notmatch 'LITEPET_DONE (\{[^\r\n]+\})'){throw 'Missing render state'}
        $end=$Matches[1]|ConvertFrom-Json
        if ($info.render.theme -ne $end.theme -or $end.frames -le $info.render.frames -or
            ($info.render.pixels -join ',') -ne ($end.pixels -join ',')){throw 'Render target changed or froze'}
        $fps=[Math]::Round(1000*($end.frames-$info.render.frames)/($end.time-$info.render.time),2)
    }
    $count=$samples.processes|Measure-Object -Minimum -Maximum
    if ($info.webview -and $count.Minimum -lt 2){throw 'WebView2 process group missing'}
    if (!$info.webview -and $count.Maximum -ne 1){throw 'Unexpected child process in the native case'}
    $mem=$samples.privateMiB|Measure-Object -Average -Maximum
    $cpu=$samples.cpu|Measure-Object -Maximum
    $result=[ordered]@{
        mode=$Scenario
        offscreen=$info.offscreen
        sharedRuntime=$info.shared
        control=$info.panel
        desktopEngine=if ($info.webview){'WebView2'}elseif ($info.render.renderer -eq 'wgpu'){'wgpu'}elseif ($info.wall){'GPUI'}else{'off'}
        theme=$info.render.theme
        canvas=$info.render.pixels
        items=$info.render.items
        fps=$fps
        version=$info.version
        screen=$info.screen
        workArea=$info.work
        dpi=$info.dpi
        petSize=$info.size
        quality=$info.quality
        cpuCount=$logical
        warmup=$Warmup
        duration=$samples[-1].elapsed
        samples=$samples.Count
        minProcessCount=$count.Minimum
        maxProcessCount=$count.Maximum
        cpuPct=[math]::Round(100*$cpuTime/($prev.clock-$t0)/$logical,3)
        hostCpuPct=[math]::Round(100*$hostTime/($prev.clock-$t0)/$logical,3)
        peakCpuPct=$cpu.Maximum
        privateMiB=[math]::Round($mem.Average,1)
        peakPrivateMiB=$mem.Maximum
        workingSetMiB=[math]::Round(($samples.totalMiB|Measure-Object -Average).Average,1)
        hostMiB=[math]::Round(($samples.hostMiB|Measure-Object -Average).Average,1)
    }
    foreach ($key in 'commitMiB','gpuMiB','rendererMiB','browserMiB','otherMiB') {
        $result[$key]=[math]::Round(($samples|Measure-Object -Property $key -Average).Average,1)
    }
    foreach ($role in $byRole.Keys) {
        $result[$role+'CpuPct']=[math]::Round(100*$byRole[$role]/($prev.clock-$t0)/$logical,3)
    }
    $samples|Export-Csv -Encoding UTF8 -LiteralPath (Join-Path $reportDir.FullName "$run-$Scenario.csv")
    $result|ConvertTo-Json -Compress|Write-Host
    [pscustomobject]$result
}

Push-Location -LiteralPath $root
try{
    $flags=@('--release','--locked','--no-run','--bin','litepet','--message-format=json-render-diagnostics')
    if($Offline){$flags+='--offline'}
    $build=cargo test @flags
    if($LASTEXITCODE){throw 'Could not build the optimized test host.'}
    $binary=@($build | ForEach-Object {ConvertFrom-Json -InputObject $_} | Where-Object {
        $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'litepet' -and $_.executable -and $_.profile.test
    })
    if($binary.Count -ne 1){throw 'Expected one test executable.'}
    Write-Host 'Using isolated off-screen windows and a temporary profile.'
    $results=@(foreach($case in $Cases){Measure-LitePetCase $case $binary[0].executable})
    $report=[ordered]@{
        cpu=(Get-CimInstance Win32_Processor|Select-Object -First 1).Name
        screen=$results[0].screen
        cases=$results
    }
    $report | ConvertTo-Json -Depth 6 | Set-Content -Encoding UTF8 -LiteralPath (Join-Path $reportDir.FullName "$run.json")
    $results|Format-Table mode,cpuPct,privateMiB,peakPrivateMiB,workingSetMiB,minProcessCount,maxProcessCount
}finally{Pop-Location}
