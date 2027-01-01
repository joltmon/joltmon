<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/joltmon/dark/horizontal.svg">
  <img alt="joltmon" width="184" src="../assets/joltmon/light/horizontal.svg">
</picture>

**PC vitals at a glance.**

# Install joltmon on Windows 11 x64

Find the joltmon assets on the [releases page](https://github.com/joltmon/joltmon/releases) or [build local packages](RELEASING.md#local-rehearsal).

## Choose a download

| | Installer | Portable |
| --- | --- | --- |
| Download | [joltmon.exe](https://github.com/joltmon/joltmon/releases) | [joltmon-portable.zip](https://github.com/joltmon/joltmon/releases) |
| Setup | Installs for your Windows account and adds a Start menu shortcut | Extract all four files into a permanent folder and run `joltmon.exe` |
| Startup | Choose during setup or change it later in **General** | On for a new profile, adjustable in **General** |
| Updates | Choose **Update and restart** when a compatible release is available | Choose **Download portable ZIP**, exit the widget and replace the extracted files manually |
| Removal | Use **Windows Settings → Apps → Installed apps → joltmon** | Disable startup, exit and delete the extracted files |

Both versions run as a standard user and share your preferences. The Windows binaries are unsigned. Windows may show an unknown publisher warning. joltmon retrieves the signed manifest during an in-app update.

Extract `joltmon-portable.zip` into a separate folder. The EXE in the ZIP runs the application directly. The EXE on the release page installs it. Each has its own same-named checksum.

## Files and verification

Download the [installer checksum](https://github.com/joltmon/joltmon/releases) or [ZIP checksum](https://github.com/joltmon/joltmon/releases) alongside the matching download. Open PowerShell in that folder. For the portable version, change the first line to `$file = 'joltmon-portable.zip'`.

```powershell
$file = 'joltmon.exe'
$expected = (Get-Content -Raw -LiteralPath "$file.sha256" -ErrorAction Stop).Trim()
$actual = (Get-FileHash -LiteralPath $file -Algorithm SHA256 -ErrorAction Stop).Hash.ToLowerInvariant()
if ($expected -cne "$actual  $file") { throw 'Checksum mismatch. Do not run this download.' }
'Checksum matches'
```

If a checksum differs, download both files again from the [same release](https://github.com/joltmon/joltmon/releases/latest). Use the checksum from the same version and filename.

## First run

1. If joltmon is running, choose **Exit joltmon** and confirm. Run `joltmon.exe` once. Setup installs to `%LOCALAPPDATA%\Programs\joltmon`.
2. Choose **Start with Windows**, a desktop shortcut and optional daily update checks. Existing startup opt-outs are respected. Setup leaves your old portable files in place and can move a recognized startup entry to the installed copy.
3. Click the readings beside the clock to open the dashboard. Check **Settings → About** for your version and **General** for startup. If offered, **Repair startup** points the sign-in entry to the installed copy.

**Switching from an earlier beta?** Use the installer before launching a portable copy. Read the [migration and rollback steps](GUIDE.md#upgrade-roll-back-or-remove).

<img src="taskbar.png" width="420" alt="joltmon with CPU, GPU, RAM, temperatures and network speeds">

## What you can try

- Launch joltmon and look for the [welcome tip](GUIDE.md#find-the-widget). Right-click the readings to toggle metrics, load bars or startup. Press **S** in the menu for Settings.
- Choose where to show the widget at home and at work. Check that [monitor selections](GUIDE.md#show-joltmon-on-multiple-monitors) return when you reconnect. All selected displays share one design.
- Try [four layouts in light and dark](GUIDE.md#widget-layouts), set background opacity and check the [side taskbar preview](settings-side.png) on supported Windows systems.
- Click to compare the last minute of activity with current temperatures and peak readings. **More sensors** lets you pin the power or temperature source.
- Look for upload above download on the widget. Compare the selected adapter with Windows, then switch back to Automatic. [Network speed controls](GUIDE.md#show-network-speeds)
- Add C: capacity and CPU core bars to the dashboard. Turn on [app ranking](GUIDE.md#investigate-a-cpu-spike) to investigate a spike. Minimize Settings and restore it to start a fresh sample.

![joltmon dashboard with sample values and actions on the right](dashboard.png)

## Known limits

- Sensor availability varies by device and driver. On the tested ASUS laptop, Windows exposed CPU package watts, GPU temperature and ACPI zones. The CPU-linked THRM zone on verified firmware can differ from the die temperature. [Hardware coverage](HARDWARE.md)
- The overlay needs available taskbar space. A crowded or fullscreen screen can hide it. Physical hot-plug, primary display changes, right-side docking and sleep still need dedicated testing. [Verification record](VERIFICATION.md)
- A battery or power reading is an estimate based on Windows counters and this session's recent samples; per-app activity is a relative CPU/GPU activity share, not measured app watts. A physical unplugged discharge check on the tested laptop remains open.
- Some resource counters are inaccessible under a standard account. App grouping uses the executable name. Per-process transfers can include non-disk I/O.
- The build keeps optional spike snapshots rather than a continuous saved timeline, has no agent endpoint, and does not claim measured per-app battery attribution.

[Upgrade, roll back or remove](GUIDE.md#upgrade-roll-back-or-remove) · [Report issues](https://github.com/joltmon/joltmon/issues)
