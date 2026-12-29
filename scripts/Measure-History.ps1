#requires -Version 7.2
# Use the disposable Windows desktop and redirected profile in the test host.
[CmdletBinding()]
param(
    [ValidateRange(60,3600)][int]$Seconds = 900,
    [ValidateSet('off','system','apps')][string[]]$Modes = @('off','system','apps'),
    [switch]$Battery
)
$ErrorActionPreference = 'Stop'
function Read-Capacity {
    $packs = @(Get-CimInstance -Namespace root/wmi -ClassName BatteryStatus)
    if (!$packs.Count -or ($packs | Where-Object {
        $_.PowerOnline -or !$_.Discharging -or $_.RemainingCapacity -in 0,4294967295
    })) {
        throw 'Battery comparison requires unplugged, discharging batteries reporting capacity.'
    }
    ($packs | Measure-Object RemainingCapacity -Sum).Sum
}
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    if ($Battery) { $null = Read-Capacity }
    $artifacts = cargo test --release --locked --no-run --message-format=json-render-diagnostics
    if ($LASTEXITCODE) { throw 'Release test build failed.' }
    $exe = @($artifacts | ConvertFrom-Json | Where-Object {
        $_.target.name -eq 'joltmon' -and $_.profile.test -and $_.executable
    })
    if ($exe.Count -ne 1) { throw 'Expected one joltmon test executable.' }
    foreach ($mode in $Modes) {
        $info = [Diagnostics.ProcessStartInfo]::new($exe[0].executable)
        $info.UseShellExecute = $false
        $info.Arguments = '--exact overlay::tests::isolated_windows_session --nocapture'
        $info.Environment['JOLTMON_HISTORY_BENCH'] = $mode
        $info.Environment['JOLTMON_BENCH_SECONDS'] = "$Seconds"
        $info.Environment.Remove('joltmon_ISOLATED_CHILD') | Out-Null
        if ($Battery) { $before = Read-Capacity }
        $watch = [Diagnostics.Stopwatch]::StartNew()
        $child = [Diagnostics.Process]::Start($info)
        try {
            $child.WaitForExit()
            if ($child.ExitCode) { throw "Benchmark failed: $mode" }
        } finally { $child.Dispose() }
        $watch.Stop()
        if ($Battery) {
            $used = $before - (Read-Capacity)
            if ($used -le 0) { throw 'Battery gauge did not register a discharge.' }
            Write-Output "$mode whole-machine capacity decrease: $used reported units in $($watch.Elapsed.TotalSeconds) s including warmup"
        }
    }
} finally { Pop-Location }
