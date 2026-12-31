<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/joltmon/dark/horizontal.svg">
  <img alt="joltmon" width="184" src="assets/joltmon/light/horizontal.svg">
</picture>

**PC vitals at a glance.**

# joltmon privacy

## v1.0.0

On a first installation, setup copies existing preferences from an earlier beta if present. It leaves the original profile and previous spike recordings in place. No profile data is uploaded.

The [Windows installer](https://github.com/joltmon/joltmon/releases) and portable ZIP share the same monitoring and privacy defaults. See the [Beta 2 privacy notes](https://github.com/joltmon/joltmon/blob/v0.1.0-beta.2/PRIVACY.md) for the earlier portable version.

joltmon reads performance counters and hardware information locally. It holds up to 60 samples per live graph in memory. Exiting the app discards those samples. It sends no analytics or crash reports. Monitoring and opening Settings work offline.

**Save history** is off by default. When enabled, SQLite stores numeric summaries of CPU, GPU, memory, temperatures, power, battery, disk performance, process count and enabled network rates, along with UTC timestamps, sampling coverage and session boundaries. The database is stored unencrypted in `%LOCALAPPDATA%\joltmon\history.db` with SQLite side files. Access depends on Windows file permissions.

**Save app names and usage** requires separate consent and is off by default. While recording, it adds up to five executable names per minute and their sampled peak CPU, GPU, memory, dedicated GPU memory and I/O rates. This works even when Settings is closed. Names can reveal which software you use. History excludes command lines, window titles, full paths, network addresses and process IDs. Turning this switch off deletes the app records from History and keeps the system readings. The separate spike recorder can still retain names in events.

Choose 1, 7, 15 or 30 days in **Settings → History** (default 30). Previously saved custom limits remain in effect until changed. The same age limit applies to spike events. Expired data is filtered from history queries and pruned during operation and at next launch. Storage pressure may shorten coverage. Pausing preserves existing readings subject to expiry. Clearing or disabling saved history deletes the database and its side files; this does not securely erase physical storage. The separate spike recorder has its own deletion control. Uninstalling can leave user data behind. Clear both histories before uninstalling to remove them.

Disk space is off by default. When enabled and the dashboard is open, the C: widget asks Windows for capacity and available space on the fixed C: volume only. It does not scan folders, enumerate other drives or save disk space history.

CPU core bars are off by default. Enabling them in **General → Advanced** adds a Windows counter for individual logical processors.

Power and temperature are on by default. Windows supplies battery, energy, GPU and thermal-zone readings when supported. Disable either category in **General** or individual Windows readers in **Sensors**. Clearing a power or temperature reading in **Taskbar** only hides it across the selected taskbars. The dashboard can still use it.

The temperature table keeps peaks in memory until exit. joltmon checks the local board model and BIOS version to identify verified CPU thermal zones. It does not save or transmit those identifiers.

Network speeds are on by default for new profiles. joltmon keeps existing saved feature switches during an upgrade. Right-click the widget and clear **Network speeds** to stop sampling. When enabled, one local worker reads Windows interface byte counters, adapter names and connection state. Automatic selection also reads the Windows routing tables. The worker subscribes to local interface and route changes while running. It sends no probes, opens no network listener and reads no packet contents. Rates stay in memory unless you enable **Save history**. A manual choice saves the Windows interface GUID in `NetworkAdapter`. Choosing Automatic removes that preference. Turning off the feature stops the worker and clears live readings while retaining the adapter choice. Previously saved rates follow the history retention limit.

App ranking is off by default. While the Apps tab is open, a local worker reads executable names and resource counters, including dedicated GPU memory. It uses process IDs and start times internally to calculate rates and avoid combining unrelated samples when Windows reuses an ID. Only totals grouped by executable name reach the table. Leaving Apps or minimizing Settings discards those totals and stops the live table worker. Restoring Settings starts a new sample if Apps is still selected. The live table saves no search terms, command lines or activity history.

**Spike recorder** is off by default. When you enable it in **General**, joltmon keeps a rolling 30-second summary in memory. Three consecutive readings at or above a critical threshold trigger an event. Each event includes up to 30 seconds before and after the trigger. joltmon saves up to 20 events in `%LOCALAPPDATA%\joltmon\events.bin` on this PC. Records include timestamps, metric summaries, battery state, top executable names and their activity. They exclude command lines, full executable paths, usernames and network history. Turning off **Spike recorder** deletes this file and disables alerts. Uninstalling joltmon leaves the user data folder in place.

joltmon writes new recordings to a temporary file, `events.tmp`, before replacing the previous file. If Windows blocks deletion, the recordings may remain on disk until the lock clears. joltmon retries deletion and uses an empty `events.delete` file in the same folder to remember the request across restarts. **Settings → General** shows a warning while deletion is pending.

**Threshold alerts** is off by default and requires the recorder. When enabled, joltmon shows a notification-area icon and a Windows notification when a recorded event starts. Notifications may include the top app’s name and usage. Click a notification to open the dashboard. joltmon sends no notification content off the PC.

**Battery estimates** are computed locally from Windows battery capacity, discharge rate and this session's recent samples. Per-app battery activity is a relative activity share derived from observed CPU and GPU activity, not a measured per-app watt figure. Estimates stop or clear while charging or when readings are missing.

joltmon saves feature switches (`Features`), disabled sensor readers (`DisabledProviders`), any pinned sensor identifiers (`PowerSource` and `TemperatureSource`), display preferences and language under `HKEY_CURRENT_USER\Software\joltmon`. **Start with Windows** is on by default. Setup or the first portable launch with this default sets `StartupInitialized` and, if missing, adds a value named `joltmon` under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`. That value contains the quoted executable path. Uncheck **Settings → General → Start with Windows** to remove the entry. joltmon remembers that registration was attempted and leaves the entry alone on later launches. When using portable files alone, choose **Use this version** to replace an old sign-in path.

The installer checks the current user's joltmon startup entry, profile and Windows uninstall record. It can move a recognized portable startup path to the installed copy. It leaves other files and saved settings in place. joltmon uses the installed copy for new startup registrations when the Windows record and the expected executable match. **Repair startup** is available if the entry points elsewhere. These checks run locally.

The welcome tip runs locally each time the app starts. It appears once per launch, can be replayed from **About** and keeps no record of whether you have seen it. Older versions may have left a `WelcomePending` value, which this version ignores.

The shared layout, readings, opacity, position and thresholds live under `Software\joltmon\Widget`. The app uses the primary display's prior settings to initialize this shared profile. joltmon saves the taskbar mode and the last custom selection for each monitor setup under `Software\joltmon\MonitorSetups`. The key for each setup combines local hashes of the Windows monitor interfaces or fallback display names. It imports the previous visibility settings once for a matching setup and leaves `Software\joltmon\Displays` intact for rollback. It checks window geometry and visibility to avoid drawing over fullscreen apps. It does not save window titles, app identities or raw monitor paths.

On vertical taskbars, joltmon uses Windows UI Automation to find free space. It requests control types, visibility and bounding rectangles from the taskbar. It keeps button positions in memory and does not request button names or inspect window contents.

To uninstall, choose **Exit joltmon** and remove joltmon in **Windows Settings → Apps → Installed apps**. The uninstaller removes only a sign-in entry pointing to the installation. For a portable-only copy, disable startup before exiting and deleting its files. To reset preferences, remove only the `joltmon` preferences key above while the app is closed. Resetting preferences also resets the startup default. The original Taskbar Monitor uses separate settings.

## Optional updates and external links

**Report missing temperature on GitHub** opens a public issue form in your default browser only when you select the link. The URL is the same for every PC. joltmon attaches no hardware identifiers, readings, logs or settings. You choose what to enter and whether to submit. Leave out serial numbers, account names and full system reports.

**Settings → About → Check for updates** makes a single HTTPS request for public joltmon releases at `api.github.com`. GitHub receives the request IP address and a generic joltmon user agent. joltmon compares versions on your PC. It sends no installed version, account token, settings, hardware details or readings.

Update checks default to manual. You can allow one automatic GitHub check every 24 hours while joltmon runs. A manual check restarts that interval. Beta releases require separate opt-in. joltmon saves the two preferences, the last attempt time and an available release tag under `HKEY_CURRENT_USER\Software\joltmon\Updates`. The `MutedVersions` subkey keeps skips and reminders by release tag so changing channels preserves them. Disabling daily checks prevents future automatic requests. Updates download and install only on request.

On an eligible installed build, selecting **Update & restart** requests the selected release's signed manifest and installer from `github.com` and GitHub's release asset servers. GitHub receives the requested tag and filenames, IP address and generic user agent. These requests include no readings or preferences. [Update files and rollback copies](docs/UPDATES.md) stay under the installation folder in `.update`. The previous files are kept if recovery fails.

The other About buttons open GitHub or the author’s website, `azadshaikh.com`, in your default browser. Your usual browser sign-in and privacy settings apply. Opening About alone makes no requests. Feedback and bug reports begin as editable drafts with generic prompts. You decide what to share and when to submit. Opening the repository does not star it for you.

## Planned features

Local agent access remains planned and is separate from saving history. See the [product requirements](docs/PRD.md).

An MCP client can forward its inputs to a remote model. For entirely on-device use, connect only a local client and model with external sharing disabled. joltmon cannot control what another application does with data it receives.

For questions, use [joltmon issues](https://github.com/joltmon/joltmon/issues). Public issue reports are visible to others. Remove identifying details before sharing.
