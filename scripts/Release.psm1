#requires -Version 7.2
# Shared by local staging, the isolated signing job and the upgrade tests.
using namespace System.Security.Cryptography
using namespace System.IO.Compression
$ErrorActionPreference = 'Stop'
$payload = 'joltmon.exe','joltmon.exe.sha256','LICENSE','THIRD-PARTY.txt'
$downloads = 'joltmon.exe','joltmon-portable.zip'

function Get-joltmonPublicKey([ECDsa]$Key) {
    $point = $Key.ExportParameters($false)
    if ($point.Curve.Oid.Value -ne [ECCurve+NamedCurves]::nistP256.Oid.Value) {
        throw 'A P-256 update key is required.'
    }
    [Convert]::ToHexString([byte[]]($point.Q.X + $point.Q.Y)).ToLowerInvariant()
}

function Get-joltmonHash([string]$File) {
    (Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash.ToLowerInvariant()
}

function New-joltmonManifest([ECDsa]$Key, [string]$Tag, [string]$Installer, [ValidatePattern('^[0-9a-f]{64}$')][string]$AppHash) {
    if ($Tag.Length -gt 96 -or $Tag -cnotmatch '\Av\d+\.\d+\.\d+(?:-[a-zA-Z0-9.-]+)?\z') {
        throw 'Invalid joltmon release tag.'
    }
    $size = (Get-Item -LiteralPath $Installer).Length
    if ($size -lt 1 -or $size -gt 32MB) { throw 'Installer exceeds update limits.' }
    $lines = 'joltmon/windows-x64/1',$Tag,$size,(Get-joltmonHash $Installer),$AppHash,''
    $body = [Text.Encoding]::UTF8.GetBytes(($lines -join [char]10))
    $format = [DSASignatureFormat]::IeeeP1363FixedFieldConcatenation
    $sig = $Key.SignData($body, [HashAlgorithmName]::SHA256, $format)
    if ($sig.Length -ne 64 -or !$Key.VerifyData($body, $sig, [HashAlgorithmName]::SHA256, $format)) {
        throw 'Update signature did not verify.'
    }
    return ,([byte[]]($sig + $body))
}

function New-joltmonPackages([string]$Target) {
    $out = Join-Path $Target 'packages'
    $null = New-Item -ItemType Directory -Force -Path $out
    foreach ($name in 'joltmon.exe','joltmon.exe.sha256') {
        Copy-Item -LiteralPath "$Target\installer\$name" -Destination $out -Force
    }
    $zip = Join-Path $out 'joltmon-portable.zip'
    $files = $payload | ForEach-Object { Join-Path "$Target/portable" $_ }
    Compress-Archive -LiteralPath $files -DestinationPath $zip -Force
    "$(Get-joltmonHash $zip)  joltmon-portable.zip" | Set-Content -LiteralPath "$zip.sha256" -Encoding ascii
}

function Get-joltmonBundleDigest([string]$Folder, [string]$Tag, [string]$PublicKey,
    [string]$PayloadDir, [ref]$AppHash) {
    # Bind the tag and compiled key to the exact build handed to the signing job.
    $expected = $downloads + @($downloads | ForEach-Object { "$_.sha256" })
    $actual = @(Get-ChildItem -LiteralPath $Folder -Force)
    if ($actual.Count -ne $expected.Count -or ($actual | Where-Object {
        $_.PSIsContainer -or $_.LinkType -or !$_.Length -or $_.Name -cnotin $expected
    })) { throw 'Unexpected or missing release file.' }
    $hashes = @{}
    foreach ($file in $expected) { $hashes[$file] = Get-joltmonHash "$Folder\$file" }
    foreach ($file in $downloads) {
        if ((Get-Content -Raw -LiteralPath "$Folder\$file.sha256").TrimEnd() -cne "$($hashes[$file])  $file") {
            throw "Checksum mismatch for $file."
        }
    }
    $inside = @{}
    $zip = [ZipFile]::OpenRead("$Folder\joltmon-portable.zip")
    try {
        if ($zip.Entries.Count -ne $payload.Count) { throw 'Unexpected ZIP contents.' }
        foreach ($name in $payload) {
            $entry = $zip.GetEntry($name)
            if (!$entry -or $entry.Length -lt 1 -or $entry.Length -gt 32MB) {
                throw "Missing or invalid ZIP entry $name."
            }
            $stream = $entry.Open()
            try {
                $inside[$name] = [Convert]::ToHexString([SHA256]::HashData($stream)).ToLowerInvariant()
                if ($PayloadDir -and $inside[$name] -cne (Get-joltmonHash "$PayloadDir\$name")) {
                    throw "ZIP content mismatch for $name."
                }
            } finally { $stream.Dispose() }
        }
        if ($inside['LICENSE'] -cne (Get-joltmonHash "$PSScriptRoot\..\LICENSE")) { throw 'Incorrect license.' }
        $app = $inside['joltmon.exe']
        if ($app -eq $hashes['joltmon.exe']) { throw 'Installer and application must differ.' }
        $check = $zip.GetEntry('joltmon.exe.sha256')
        if ($check.Length -gt 128) { throw 'Invalid app checksum length.' }
        $reader = [IO.StreamReader]::new($check.Open())
        try {
            if ($reader.ReadToEnd().TrimEnd() -cne "$app  joltmon.exe") { throw 'Invalid portable app checksum.' }
        } finally { $reader.Dispose() }
        if ($AppHash) { $AppHash.Value = $app }
    } finally { $zip.Dispose() }
    $lines = @($Tag,$PublicKey) + @($expected | ForEach-Object { "$($hashes[$_])  $_" })
    [Convert]::ToHexString([SHA256]::HashData([Text.Encoding]::UTF8.GetBytes(($lines -join [char]10))))
}
Export-ModuleMember -Function Get-joltmonPublicKey,New-joltmonManifest,New-joltmonPackages,Get-joltmonBundleDigest
