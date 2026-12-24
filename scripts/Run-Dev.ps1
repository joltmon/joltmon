# Run the debug channel without replacing a running executable or changing PATH permanently.
$ErrorActionPreference = 'Stop'
$previousPath = $env:Path
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $bin = Split-Path (rustup which --toolchain stable-x86_64-pc-windows-msvc rustc)
    $env:Path = "$bin;$previousPath"
    $exe = Join-Path $PWD 'target\debug\joltmonDev.exe'
    $existing = Get-Process -Name joltmonDev -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -eq $exe }
    if ($existing) {
        throw 'Close the joltmon Dev window before rebuilding. Leave the installed widget running.'
    }
    cargo build --locked --target-dir target
    if ($LASTEXITCODE) { throw 'joltmon Dev build failed.' }
    Copy-Item -LiteralPath 'target\debug\joltmon.exe' -Destination $exe -Force
    $preview = Start-Process -FilePath $exe -ArgumentList '--dev-preview' -PassThru
    for ($i = 0; $i -lt 150; $i++) {
        $preview.Refresh()
        if ($preview.HasExited) {
            throw 'Preview exited. Check for another Dev session or disabled debug assertions.'
        }
        if ($preview.MainWindowTitle -eq 'joltmon Dev') {
            Write-Output "joltmon Dev is running (PID $($preview.Id))."
            return
        }
        Start-Sleep -Milliseconds 100
    }
    throw 'Timed out waiting for the joltmon Dev window.'
} finally {
    $env:Path = $previousPath
    Pop-Location
}
