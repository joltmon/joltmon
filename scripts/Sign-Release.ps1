#requires -Version 7.2
using namespace System.Security.Cryptography
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Folder,
    [Parameter(Mandatory)][string]$Tag,
    [Parameter(Mandatory)][string]$Digest
)
$ErrorActionPreference = 'Stop'
Import-Module "$PSScriptRoot\Release.psm1" -Force
$pin = $env:joltmon_UPDATE_PUBLIC_KEY
if (!$pin -or $pin -cnotmatch '\A[0-9a-fA-F]{128}\z' -or !$env:joltmon_UPDATE_PRIVATE_KEY) {
    throw 'Missing update signing configuration.'
}
$folder = (Resolve-Path -LiteralPath $Folder).Path
$appHash = $null
if ((Get-joltmonBundleDigest $folder $Tag $pin -AppHash ([ref]$appHash)) -cne $Digest) {
    throw 'Package, tag or pinned key changed since the build.'
}
# Never spawn a build, installer or external tool with the private key in scope.
$key = [ECDsa]::Create()
$bytes = $null
try {
    $bytes = [Convert]::FromBase64String($env:joltmon_UPDATE_PRIVATE_KEY)
    $consumed = 0
    $key.ImportPkcs8PrivateKey($bytes,[ref]$consumed)
    if ($consumed -ne $bytes.Length -or (Get-joltmonPublicKey $key) -ne $pin) {
        throw 'Private key does not match the pinned update key.'
    }
    $manifest = New-joltmonManifest $key $Tag "$folder\joltmon.exe" $appHash
    [IO.File]::WriteAllBytes("$folder\joltmon-x64.update", $manifest)
} finally {
    if ($bytes) { [Array]::Clear($bytes,0,$bytes.Length) }
    $key.Dispose()
}
Write-Output "Signed and verified the update manifest for $Tag."
