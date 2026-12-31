# Windows release packaging

Build the version in `Cargo.toml` with the joltmon filenames below. The first switch from LoadOwl requires manual setup. In-app updates use the signed manifest. Authenticode signing remains separate.

Before tagging, verify the protected environment and key names below. Keep the existing production key pair. Verify the repository URL in Cargo.toml, the installer and the update feed before moving the repository. After publication, update the pins in the published update smoke test. It checks both release channels across the rename and exercises in-place upgrades only for builds sharing the same product identity.

## Local rehearsal

Use PowerShell 7.2 or newer, Windows x64 and the [Rust MSVC toolchain](DEVELOPMENT.md). From the repository root run the following commands.

```powershell
cargo fetch --locked
$compiler = ./.github/scripts/Get-InnoSetup.ps1
./scripts/Stage-Release.ps1 -Compiler $compiler
./scripts/Test-Release.ps1
./scripts/Test-Installer.ps1 -Compiler $compiler -PayloadDir target/portable
./scripts/Test-Installer.ps1 -Compiler $compiler -PayloadDir target/portable -PreviousProfile
./scripts/Test-Update.ps1 -Compiler $compiler
```

The first script downloads the pinned [Inno Setup compiler](https://github.com/jrsoftware/issrc/releases/tag/is-6_7_3), checks its SHA-256 and extracts it to a temporary folder. You can also pass an existing compiler path. If you set `CARGO_TARGET_DIR`, substitute that folder for `target` in the payload path.

`target/packages` contains four files. The tests sign a disposable copy elsewhere, compare it with the staged binaries, exercise the Rust updater against isolated Windows fixtures and simulate GitHub draft operations. Never distribute the test manifest or an app built with a temporary key.

| Release files | Purpose |
| --- | --- |
| `joltmon.exe` and `joltmon.exe.sha256` | Per-user setup and integrity check |
| `joltmon-portable.zip` and `joltmon-portable.zip.sha256` | Portable application and archive checksum |
| `joltmon-x64.update` | Fifth file, added by the signing job for [in-app verification](UPDATES.md) |

The ZIP contains the application `joltmon.exe`, its own `joltmon.exe.sha256`, `LICENSE` and `THIRD-PARTY.txt`. Only the installer has a top-level EXE download. The build compares the ZIP with `target/portable` before upload. The signing job verifies the archive and reads the app digest from its contents.

## Production signing configuration

The GitHub rename preserved the existing protected environment and its signing key. The workflow maps the repository variable `LOADOWL_UPDATE_PUBLIC_KEY` and environment secret `LOADOWL_UPDATE_PRIVATE_KEY` to `joltmon_UPDATE_PUBLIC_KEY` and `joltmon_UPDATE_PRIVATE_KEY` in the build and signing steps. Keep the original GitHub identifiers until a coordinated migration. The following steps describe provisioning for a new deployment.

1. Create a dedicated ECDSA P-256 key pair with a trusted key manager. Keep an encrypted recovery copy outside the repository. Retain the same key across releases. Existing clients trust the public key embedded at build time.
2. In the repository's Actions variables, set `LOADOWL_UPDATE_PUBLIC_KEY` to exactly 128 hex characters. Use the 32-byte X and 32-byte Y coordinates in big-endian order without the uncompressed point prefix.
3. Create the [GitHub environment](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments) `loadowl-release`. Restrict deployments to tags matching `v*`. joltmon restricts creation, movement and deletion of release tags to organization admins. Review the exact commit and workflow before tagging. Signing is automatic once the checks pass. Publishing requires a separate manual decision.
4. In that environment only, set `LOADOWL_UPDATE_PRIVATE_KEY` to the single-line Base64 encoding of the P-256 private key's PKCS#8 DER bytes. Keep it out of source, logs, artifacts and build jobs. Confirm the public key matches the backup before tagging.

The initial public update key has SHA-256 fingerprint `9071bcee84981ba70e656403d4d5f55232154c91d41ecd11d85947d38ef139d3` over the 64 raw coordinate bytes. Verify the fingerprint independently when restoring a backup.

If the key is lost, existing builds cannot verify updates signed with a replacement key. Plan any rotation while the original key is still available.

## Release review

1. Update the Cargo version and lockfile and prepare `docs/releases/<tag>.md`. State that the Windows binaries are unsigned. Review [Windows CI](../.github/workflows/ci.yml) on the commit, including the fresh-account, Explorer and privacy checks.
2. After approval, push the matching version tag from main. The [workflow](../.github/workflows/release.yml) requires a successful Windows CI push run on main for that exact commit, verifies the version, checks that the executable contains the public key and tests the installer, ZIP and update path. The build digest covers the tag, public key and four files.
3. The protected environment starts automatically for eligible tags. A separate runner downloads the artifact by ID, rechecks the digest and signs the manifest. Missing or mismatched keys stop the run. Only the signing step receives the private key.
4. The workflow creates or refreshes a draft, rejects changes to an existing published release and compares GitHub's asset digests with all five local files. A prerelease tag produces a draft prerelease. Publish stable versions as latest. Check the notes and rehearse installation, upgrade and rollback before manually publishing. The workflow never publishes automatically.
5. After publishing, verify anonymous downloads and follow the [public update checks](DEVELOPMENT.md#manual-update-checks). Update the public download links only once the new assets are available.

## Adding Azure code signing later

Sign and timestamp the application in `target/release/joltmon.exe` before its checksum, ZIP and installer are built. Then sign and timestamp the installer in `target/installer/joltmon.exe` before generating its checksum and signing the update manifest. Verify both publisher signatures on the final bytes. Preserve the separate update key so existing installations can continue to verify new releases.
