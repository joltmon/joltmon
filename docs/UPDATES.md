# In-app updates for Windows x64

Use the [installer](PREVIEW.md) for the first switch to joltmon. Earlier builds request the previous filenames and manifest format. Future installed joltmon releases can use the signed update flow below.

## What users see

**Settings → About** offers **Update and restart** when the running executable matches the registered per-user installation, the build has an update key and a newer release is available. **Release notes** opens the matching GitHub release. Daily checks only look for releases.

A portable copy shows **Download portable ZIP**. An installed build without an update key shows **Download installer**. Both buttons use your browser to download the matching release file for [manual verification](PREVIEW.md#files-and-verification). If both copies exist, exit the portable copy and open the installed copy from Start to update it.

joltmon keeps monitoring during download and verification. Closing Settings leaves the update running. A failed download or failed signature check leaves the current app running. Users can retry or view the release on GitHub.

## Release files

Build the app with `joltmon_UPDATE_PUBLIC_KEY` set to 128 hex digits representing the P-256 public point, X then Y, each 32 bytes in big-endian order. The key is compiled into the app. Keep the private key outside the repository, app and installer. The [release workflow](RELEASING.md) tests signing with disposable keys and reserves the production key for the protected draft job.

The client requests two fixed filenames from the selected tag under [joltmon releases](https://github.com/joltmon/joltmon/releases). It accepts one HTTPS redirect to `release-assets.githubusercontent.com` or `objects.githubusercontent.com`. The release feed cannot supply a command, local path, download host or key.

1. `joltmon-x64.update` is at most 512 bytes. The first 64 bytes are an ECDSA P-256 signature in IEEE P1363 format over the SHA-256 digest of the remaining bytes. Sign the following UTF-8 text with LF endings including the final newline. Replace each placeholder with its value.

   ```text
   joltmon/windows-x64/1
   <exact release tag>
   <decimal installer length in bytes>
   <SHA-256 of the downloaded installer joltmon.exe in hex>
   <SHA-256 of the installed joltmon.exe in hex>
   ```

2. The installer `joltmon.exe` must match the signed size and digest. The size limit is 32 MiB. The tag must match the selected release and have higher semantic version precedence than the running build. joltmon checks the app hash again after setup, before launching it.

The manifest signature authenticates the release files. Windows executable signing is separate. Local preview builds have no Authenticode certificate.

## Restart and recovery

The app stages files in `%LOCALAPPDATA%\Programs\joltmon\.update`. The installer stays in `.update\joltmon.exe`, separate from the running application one directory above. A one-use helper verifies the installer again, holds it open against writes, checks the parent process and backs up the four installed files in `rollback`. It waits for both an explicit commit from the app and the parent process to exit. No service or scheduled task is installed.

Setup replaces only the payload in update mode. It keeps startup, shortcuts, the uninstaller and preferences. The helper launches the verified app and waits up to 30 seconds for it to process the first monitoring tick. Success removes the backup and updates the Windows installed version.

On setup failure, hash mismatch, early exit or startup timeout, the helper restores the previous payload and checks its startup too. If recovery fails, it retains the backup and shows its path. A pending backup blocks further updates. The helper executable can remain until the next update or uninstall.

A power loss or forced shutdown of the helper can interrupt recovery. Exit joltmon and check that setup has stopped. Preserve the rollback folder before repairing the installation from a trusted installer. Only move the saved backup out of `.update` once the repaired widget starts. Recovery covers the four payload files. It does not revert registry preferences or later runtime crashes.

## Verification

Use the [installer build prerequisites](DEVELOPMENT.md#local-installer-preview) and run these commands from the repository root.

```powershell
cargo test --locked --offline
./scripts/Test-Installer.ps1
./scripts/Test-Update.ps1
```

The updater test generates a disposable key in memory and runs real Inno Setup against isolated fixtures. It checks invalid signatures, tampering, mismatched versions, locked files, cross-process approval and cancellation, successful restart, rollback and backup retention when a locked file prevents recovery. The installer suite checks that update mode preserves an existing test installation. Neither test replaces the live widget. The [published update check](https://github.com/joltmon/joltmon/actions/runs/51573580856) passed for Beta 5 → Beta 6. It verified both beta channel settings, forced rollback with a locked checksum file, then retried the installed upgrade and confirmed restart and preference preservation.
