<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/joltmon/dark/horizontal.svg">
    <img alt="joltmon" width="336" src="assets/joltmon/light/horizontal.svg">
  </picture>
</h1>

<p align="center"><strong>PC vitals at a glance.</strong></p>
<p align="center">CPU, GPU, memory, temperatures and network speeds on your Windows 11 taskbar.</p>

<p align="center">
  <a href="#quick-start">Get started</a> · <a href="#what-works-today">Dashboard</a> · <a href="docs/GUIDE.md">User guide</a> · <a href="#build-from-source">Build from source</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/layout-a-dark.png">
    <img src="docs/taskbar.png" width="456" alt="joltmon with CPU at 18% and 48°C, GPU at 6% and 46°C, RAM at 43%, upload at 17 KB/s and download at 209 KB/s">
  </picture>
</p>

**joltmon** is a lightweight, open-source taskbar monitor for Windows 11 x64, built with Rust and Win32. Click the readings beside the clock to see the last minute of activity. Right-click to change what appears on each display.

Monitoring works offline under a standard Windows account. You don’t need a separate sensor app or a joltmon account. [See what stays on your PC](PRIVACY.md).

**Missing CPU or GPU temperature?** joltmon can’t read temperatures on every PC. [Report your hardware on GitHub](https://github.com/joltmon/joltmon/issues/new?template=temperature.yml) so we can investigate and add support where we can verify the sensor.

## Quick start

[Latest Windows 11 x64 release and notes](https://github.com/joltmon/joltmon/releases/latest)

| Choose | Download | How to start |
| --- | --- | --- |
| Installer | [joltmon.exe](https://github.com/joltmon/joltmon/releases/latest/download/joltmon.exe) | Run setup for your Windows account. Choose whether to start at sign-in and check for updates daily. |
| Portable | [joltmon-portable.zip](https://github.com/joltmon/joltmon/releases/latest/download/joltmon-portable.zip) | Extract the entire ZIP to a permanent folder and run `joltmon.exe` there. Exit the app before replacing the files for an update. |

[Verify the checksum](docs/PREVIEW.md#files-and-verification) before running either download. The Windows binaries are unsigned, so Windows may show an unknown publisher warning.

To update, open **Settings → About** and choose **Check for updates**. When a newer version is available, the installed app offers **Update and restart**. A portable copy offers **Download portable ZIP** instead. If both copies are on your PC, exit the portable copy and open joltmon from Start to update the installation. [How updates work](docs/UPDATES.md)

**Moving from LoadOwl?** Exit the old app and run the new installer once before opening a portable copy. Setup can copy your preferences to a new joltmon profile. The old updater cannot install the renamed packages. [See the migration steps](docs/GUIDE.md#upgrade-roll-back-or-remove).

## Your first minute

1. **Find the widget.** A welcome tip points to the readings beside the clock. Click the widget to open the dashboard on that display.
2. **Investigate a spike.** Enable **Settings → General → App ranking**, then click a CPU, GPU or RAM graph to see the busiest apps for that metric.
3. **Make it yours.** Right-click the widget to open **Settings**. Pick your displays, choose a layout and set warning levels. joltmon remembers your monitor setups.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/welcome-dark.png">
    <img src="docs/welcome-light.png" width="414" alt="joltmon welcome tip showing the click and right-click controls">
  </picture>
</p>

## What works today

[Widget layouts](#widget-layouts) · [Alerts](#catch-intermittent-spikes-and-alerts) · [Settings](#settings) · [Temperatures](#cpu-and-gpu-temperature) · [Power](#battery-and-power-consumption) · [Network](#show-network-speeds) · [App ranking](#app-ranking) · [Performance](#performance-baseline)

Click the numbers beside the notification area to open the dashboard on that display. The graphs keep up to 60 samples in memory, so you can see whether a spike just started or has been building for a minute.

Choose **History → Save history** to review [local system readings](docs/GUIDE.md#monitoring-history) after restarting. Choose 1, 7, 15 or 30 days of retention, pause recording or clear saved data from the same page. **Save app names and usage** adds sampled app peaks with separate consent. Both switches default to off.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/dashboard-dark.png">
    <img src="docs/dashboard.png" width="750" alt="Windows dashboard with CPU, GPU, VRAM and RAM graphs, network speeds, uptime, battery, power and temperatures">
  </picture>
</p>

*These images use the Windows interface with sample readings, simulated taskbar backgrounds and fictional workloads. Available sensors depend on your [hardware and drivers](docs/HARDWARE.md).*

| Reading | What to look for |
| --- | --- |
| CPU | Busy time, processor model, effective clock and performance relative to nominal. The dashboard flags sustained slowdowns under load. A thermal warning also requires an elevated reading from a verified CPU sensor. |
| GPU and VRAM | Compare graphics usage with dedicated video memory and shared memory. **More sensors** breaks activity down by engine, including 3D, Copy and Compute where available. |
| RAM | Compare physical memory in use with the amount still available, plus Windows commit charge to spot memory pressure before free RAM reaches zero. |
| System | Check process count, Windows uptime, commit charge, and disk activity, queue length and response time. Enable **Disk space (C:)** to see used and available capacity on your main drive. |
| Network | Read upload and download speeds in bytes per second for the selected adapter. |
| Battery and power | See battery level, AC status, the selected power meter in watts, a recent discharge average and estimated time left on battery. With **Spike recorder** enabled, see relative CPU/GPU activity for the top apps during unplugged samples; this is an activity estimate, not measured per-app watts. |
| Temperature | Compare current CPU and GPU temperatures with their peaks since launch and known rated limits. |

**Click the CPU, GPU or RAM graph** to open **Settings → Apps** directly sorted for that metric. The Apps table also shows per-app GPU utilization, dedicated VRAM, CPU, RAM and I/O. [App ranking details](docs/GUIDE.md#investigate-a-cpu-spike)

**Right-click** to switch readings, load bars or sign-in startup without reopening the menu. Keep at least one reading selected. **Ctrl+Alt+Shift+L** opens the same menu on the display under the pointer when the shortcut is available.

| Quick controls | Narrow dashboard |
| :---: | :---: |
| <img src="docs/menu.png" width="244" alt="Right-click menu with checked readings, load bars and Start with Windows"> | <img src="docs/dashboard-narrow.png" width="244" alt="Single-column dashboard with Settings, History and Exit at the bottom"> |

The dashboard switches to one column on a narrow display. Scroll with the wheel or arrow keys. **Settings**, **History** and **Exit** stay in reach. Use **Tab** or **Shift+Tab** to move between actions and **Enter** or **Space** to activate one. **Esc** closes the dashboard. Choosing **Exit** on the dashboard or **Exit joltmon** on the right-click menu asks for confirmation. **Cancel** is selected by default.

## Widget layouts

Open **Settings → Taskbar → Layout** to try four designs. All four use lighter labels, heavier values and optional load bars on a rounded background. The samples use identical readings so you can compare the type and bars directly.

| Layout | Light | Dark |
| --- | --- | --- |
| **A · Balanced** · default | <img src="docs/taskbar.png" width="304" alt="Balanced light widget with larger percentages and thin bars"> | <img src="docs/layout-a-dark.png" width="304" alt="Balanced dark widget with larger percentages and thin bars"> |
| **B · System size** | <img src="docs/layout-b-light.png" width="304" alt="Light widget with matching label and value sizes"> | <img src="docs/layout-b-dark.png" width="304" alt="Dark widget with matching label and value sizes"> |
| **C · Compact** | <img src="docs/layout-c-light.png" width="273" alt="Compact light widget with narrower gaps"> | <img src="docs/layout-c-dark.png" width="273" alt="Compact dark widget with narrower gaps"> |
| **D · Inline** | <img src="docs/layout-d-light.png" width="304" alt="Light widget with usage bars beside the numbers"> | <img src="docs/layout-d-dark.png" width="304" alt="Dark widget with usage bars beside the numbers"> |

- **Balanced** puts 14 px percentages under 12 px labels. A 3 px bar gives each number a visual scale.
- **System size** uses 12 px for both rows, close to the Windows language indicator. Thicker 4 px bars make changes easy to spot.
- **Compact** keeps the 14 px values, trims labels to 11 px and narrows the gaps. With the readings shown, the widget itself measures 253 px across, compared with 284 px for Balanced. Switching away restores your spacing choice.
- **Inline** puts a short 4 px bar beside each 13 px value. Choose it if you prefer reading the percentage and its bar on the same line.

Sizes refer to 100% Windows scaling. [Compare all four in light and dark](docs/widget-layouts.png).

## Catch intermittent spikes and alerts

Turn on **Settings → General → Spike recorder** to investigate slowdowns after they happen. It is off by default. joltmon records an event when CPU, GPU, VRAM or RAM usage reaches the critical threshold for three consecutive samples. Each metric is tracked independently, so a CPU spike and a RAM spike can be recorded at the same time. Each event includes up to 30 seconds of context before and after the trigger and the top apps for that metric.

Temperature spikes require three consecutive critical readings from the same verified CPU or GPU sensor. A repeated display of the last reading counts only once. Generic ACPI zones can appear on the dashboard but do not trigger device alerts.

Recent events appear in the dashboard’s **Spike recorder** section. Click an event to see its top contributors and capture coverage. Up to 20 events are stored locally in `%LOCALAPPDATA%\joltmon\events.bin`. Turning the recorder off deletes that file. No command lines, full paths or usernames are stored.

Enable **Threshold alerts** (requires Spike recorder) to show a Windows notification when a new event starts. Click the notification to open the dashboard. Alerts respect critical thresholds and a 60-second cooldown per metric.

CPU, GPU, RAM and VRAM alerts use percentages. For example, the default 85% RAM threshold moves from 13.6 GiB on a 16 GiB system to 20.4 GiB when Windows reports 24 GiB. No settings change is needed. A GiB or MiB value beside an app name shows that app’s memory use.

## Settings

Open **Settings** from the dashboard or the right-click menu. **General** controls what runs across the PC. **Taskbar** sets one design for all selected displays. Settings opens on the display you used, scrolls in small windows and brings the focused control into view as you press **Tab**.

### General settings and defaults

![General settings with power, temperature, network speeds, Automatic adapter selection and sign-in startup enabled](docs/settings-general.png)

- **On by default** · Power, temperature, network speeds and **Start with Windows** on new profiles. You can opt out of startup during setup or in General.
- **Off by default** · Disk space, app ranking, spike recorder, threshold alerts, processor utility, CPU core bars, daily update checks and beta notifications. The **Apps** tab appears when you enable ranking; threshold alerts requires the spike recorder.
- **Language** · Follow Windows automatically or select English or Vietnamese. Unsupported Windows languages fall back to English.
- **Upgrading** · Existing feature choices are preserved. If startup points elsewhere, **Repair startup** selects the installed copy. With portable files only, **Use this version** selects the running copy.

<details>
<summary>Advanced CPU settings and Vietnamese interface</summary>

The default **CPU** reading measures the share of time the processors spent working. Enable **Processor utility** for a speed-adjusted percentage. Enable **CPU core bars** to add a separate activity bar for each logical processor.

![General settings expanded to show Processor utility and CPU core bars](docs/settings-advanced.png)

![Vietnamese General settings with automatic network adapter selection](docs/settings-vietnamese.png)

</details>

### Multiple monitors and taskbar position

New profiles show CPU, GPU, RAM, available temperatures and both network directions on **All taskbars**. They use **A · Balanced**, **Follow Windows**, **Neutral** and **Comfortable** spacing. A single sampler supplies all displays.

![Taskbar settings with the shared live preview, reading checkboxes, layout, skin, accent and 75% background opacity](docs/settings-taskbar.png)

**Different monitors at home and work?** Choose **Custom selection**, pick a display and toggle **Show on this display**. For example, keep the widget on your large monitor at work and on both screens at home. joltmon recognizes each group of monitors and restores its selection when you reconnect. A new setup starts on all available taskbars. **Primary only** follows the primary display.

![Custom selection with a display picker and a checkbox for the selected display](docs/settings-displays.png)

On upgrade, the previous primary display supplies the shared design. **Reset widget** restores the widget defaults and keeps your monitor selection. joltmon hides the widget on a screen running a fullscreen app. If a selected taskbar goes away, an available taskbar can temporarily take its place. [How setup detection works](docs/GUIDE.md#show-joltmon-on-multiple-monitors)

Expand **Position and thresholds** to choose **Right edge** or, with centered taskbar icons, **Left edge**. On a vertical taskbar these become **Bottom edge** and **Top edge**. Move the widget inward by 0, 16, 32 or 64 pixels at 100% scale.

### Vertical taskbars on the left or right

joltmon stacks readings upright on either side of the screen. The widget leaves space along both borders and adjusts to the width of the taskbar and the gap between buttons. On narrow taskbars, the temperature can move below its label. Click to open the dashboard beside the taskbar.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/side-sizes-dark.png">
    <img src="docs/side-sizes.png" width="566" alt="Vertical joltmon widget on simulated 32, 48, 64 and 80 pixel Windows taskbars">
  </picture>
</p>

On a 48 px taskbar at 100% scaling, the widget leaves 5 px clear on both sides, or above and below on a horizontal taskbar. Set **Background opacity** from 25% to 100%. It starts at 75%. Text and bars stay fully opaque. High contrast keeps a solid background. The live preview also stacks vertically. **Auto-fit** means the widget has temporarily tightened spacing or hidden readings to fit. [How joltmon handles limited space](docs/GUIDE.md#vertical-taskbars)

<details>
<summary>See the vertical live preview in Settings</summary>

![Side taskbar preview beside the appearance and opacity controls](docs/settings-side.png)

</details>

### Windows skins, colors and warning levels

**Follow Windows** tracks the system theme. You can also choose **Light**, **Dark**, **High contrast** or **Midnight Navy**. Windows contrast themes take priority. Pick a Windows, Blue, Violet, Teal, Neutral or skin-specific accent and choose Comfortable or Compact spacing.

<p align="center"><img src="docs/navy.png" width="314" alt="Optional Midnight Navy skin with amber bars"></p>

The dashboard uses the same skin as the widget you clicked. Enable the optional **C:** disk space widget under **Settings → General**. It checks used, total and available capacity on the fixed C: drive while the dashboard is open. It skips other drives and never scans folders.

<p align="center"><img src="docs/popup.png" width="664" alt="Midnight Navy dashboard showing C: drive space below RAM and process count and uptime next to the hardware readings"></p>

<details>
<summary>Set warning and critical colors for each reading</summary>

![Advanced threshold editor with warning and critical levels for CPU, GPU, VRAM, RAM, power and temperature](docs/settings-metrics.png)

Under **Taskbar → Position and thresholds**, set a warning below the critical level and choose **Save thresholds** or press **Enter**. CPU, GPU, VRAM and RAM start at 60% and 85%. Critical limits also control [spikes and alerts](#catch-intermittent-spikes-and-alerts) when enabled. Power limits only affect highlighting, which starts off. Choose amber and red, blue and orange or monochrome. **Restore thresholds** resets all six pairs across displays.

</details>

## CPU and GPU temperature

**Settings → Sensors** lets you choose a temperature source, switch between Celsius and Fahrenheit and turn individual Windows readers on or off. The source and units apply to all displays. On the taskbar, **CPU 48°** above **18%** means a temperature of 48°C and CPU usage of 18%.

![Sensors settings with automatic power and temperature sources, Windows battery, energy meters, GPU temperature, thermal zones and Fahrenheit](docs/settings-sensors.png)

| Dashboard column | Meaning |
| --- | --- |
| Current | The latest fresh reading. A dash means a value is pending, unavailable or stale. |
| Peak | The highest sample observed since launch for that source. Sampling about every three seconds can miss brief spikes. |
| Rated max | The published junction limit for a verified CPU model or the maximum reported by the GPU driver. A dash means the rating is unknown. |

**Why is my CPU temperature missing?** Windows can expose ACPI thermal zones that cover several components. joltmon labels a zone **CPU · THRM** only on [verified hardware and firmware](docs/HARDWARE.md#dashboard-temperatures). Its reading may lag the CPU die temperature. **No verified sensor** means joltmon has no confirmed CPU mapping for that PC. A known rated limit may still be available. Other zones keep their own labels. GPU temperature comes from the Windows graphics driver through WDDM.

**Request hardware support**

1. Enable **Temperature** in **Settings → General**. In **Settings → Sensors**, check **ACPI thermal zones** for CPU readings or **GPU temperature (WDDM)** for GPU readings.
2. If **Current** still shows a dash after 10 seconds or you see **No verified sensor**, choose **Report missing temperature on GitHub** below the table or in **Settings → Sensors**. You can also [open the issue form](https://github.com/joltmon/joltmon/issues/new?template=temperature.yml).
3. Include your CPU or GPU model and Windows build. For CPU readings, the motherboard model and BIOS version help us verify the sensor. For GPU readings, include the graphics driver version if you know it.

joltmon opens the form in your browser without attaching hardware data. Issues are public, so leave out serial numbers and account names.

Automatic temperature selection prefers the GPU, then the hottest available zone. Both CPU and GPU readings appear beside their respective usage labels when available. Pinning a different zone gives it a separate column. The dashboard keeps both temperature rows.

By default, temperature colors change at 80% and 90% of the rated limit in Celsius, or at 80°C and 90°C when the limit is unknown. Custom temperature thresholds apply to both the widget and dashboard across displays.

## Battery and power consumption

**Automatic** power selection prefers battery discharge while unplugged, then an available Windows Energy Meter. Enable **Power (W)** under **Taskbar** to keep that reading visible. Depending on the PC, you may see APU, socket, CPU package, individual core, GPU or system power.

<p align="center"><img src="docs/inventory.png" width="664" alt="More sensors lists GPU engines, the active power source, separate APU and socket meters, CPU, GPU and individual core watts"></p>

Choose **More sensors** to see the original names, sources and readings. A dot marks the automatic choice. Click a row or use **↑**, **↓** and **Enter** to pin a meter across all displays. **Page Up** and **Page Down** move by one visible page. Choose **Automatic** to unpin it. A missing pinned meter stays selected. Press **Esc** to return to the same place in the dashboard.

**Why do APU and socket power sometimes match?** Firmware can expose overlapping measurements. joltmon keeps one selected power reading on the dashboard and both original channels in More sensors. A pinned socket reading gets an APU label too after five matching samples with changing power. The combined label goes away when they diverge. Adding these readings together can overstate power use.

[Sensor labels and units](docs/GUIDE.md#read-the-sensor-panel) · [Tested hardware](docs/HARDWARE.md) · [CPU package power checks](docs/BESZEL-REVIEW.md#f--package-power)

## Show network speeds

New profiles show an upload and download speed meter. **↑ 17K** at the top means 17 KB/s sent. **↓ 209K** below means 209 KB/s received. Here the taskbar also includes optional VRAM and power readings.

<p align="center"><img src="docs/speeds.png" width="540" alt="CPU, GPU, VRAM, RAM, APU power and network speeds with upload above download"></p>

In **Settings → General → Network adapter**, **Automatic** follows one routed adapter to avoid counting the same traffic twice through a VPN and Wi-Fi. Pick a specific Wi-Fi, Ethernet or VPN adapter to follow that interface even if the route changes. A disconnected manual selection stays pinned. A dash means the rate is unavailable or still warming up.

![Network speeds enabled with Wi-Fi transfer rates and Wi-Fi selected manually](docs/settings-network.png)

The meter reads Windows byte counters. It shows current traffic on the selected adapter, without inspecting packets or running an internet speed test. Choose **Upload** and **Download** separately under **Taskbar → Position and thresholds**. Click the widget to see both rates and the adapter name. Turn off **Network speeds** in General to stop sampling.

<details>
<summary>See the upload-only setting and a dashboard during a download</summary>

![Position and thresholds with Upload checked and Download cleared](docs/settings-network-metrics.png)

<p align="center"><img src="docs/network-popup.png" width="664" alt="Dark dashboard with a Wi-Fi section showing download and upload in bytes per second"></p>

</details>

## App ranking

**Which apps are using the most CPU, RAM or GPU right now?** Turn on **General → App ranking**, open **Apps** and wait for two samples. Click a column to sort by CPU, memory, GPU, reads or writes. Search by executable name to follow one app.

![Apps sorted by CPU usage with three CanvasLab processes grouped in one row at 7.4% CPU](docs/apps.png)

Here, three instances of **CanvasLab.exe** together use 7.4% CPU. joltmon groups matching executable names, even across different folders. **Count** shows how many processes share that name. Watch the row as an export finishes to see whether CPU usage falls.

**Sampling** means a rate needs another reading. **Partial** means some counters or instances are missing from the totals. **Unavailable** and **Access denied** distinguish missing readings from an explicit Windows permission refusal. **Click the CPU, GPU or RAM graph** on the dashboard to open this table sorted for that metric. Dedicated GPU memory is shown in the **VRAM MiB** column. Read and write rates include non-disk transfers. The physical disk totals cover the whole PC. Leaving the Apps tab or minimizing Settings discards the rankings. Restoring Settings on Apps starts fresh with the same search and sorting. [Follow a CPU spike](docs/GUIDE.md#investigate-a-cpu-spike)

## Privacy and local storage

joltmon keeps live graphs in memory and saves preferences in your Windows account. With **Save history** and **Spike recorder** off, it writes no monitoring history. It sends no analytics or crash reports.

Monitoring works offline. [Read about optional GitHub requests, saved preferences and reset instructions](PRIVACY.md).

## Performance baseline

The beta 2 test ran for 60 seconds on an isolated Windows desktop with default collectors. Phase 0 used a 15-minute run. Each dashboard result covers 30 openings through paint. [See the test conditions](docs/VERIFICATION.md#beta-2). These samples describe one PC under different test conditions.

| Metric | Phase 0 | Beta 2 | Target |
| --- | ---: | ---: | ---: |
| Average machine CPU | 0.0091% | 0.0163% | <1% |
| Peak private memory | 7.99 MiB | 8.28 MiB | <40 MiB |
| Dashboard opening p95 | 8.37 ms | 5.80 ms | <200 ms |
| Local executable size | 235.5 KiB | 804.5 KiB | — |

[Phase 0 measurements](docs/PHASE-0.md#first-performance-baseline) · [Preview checks and limits](docs/VERIFICATION.md) · [Windows CI](https://github.com/joltmon/joltmon/actions/workflows/ci.yml)

## Build from source

To build joltmon on Windows 11 x64, use stable Rust for MSVC, Visual Studio C++ Build Tools and the Windows SDK.

```powershell
git clone https://github.com/joltmon/joltmon.git
Set-Location joltmon
cargo test --locked
cargo build --release --locked
.\target\release\joltmon.exe
```

For a [local preview alongside an installed copy](docs/DEVELOPMENT.md#preview-alongside-an-installed-copy), run `.\scripts\Run-Dev.ps1` from the repository root.

If you move the release executable after its first run, disable startup first and re-enable it from the new location.

The [user guide](docs/GUIDE.md#upgrade-roll-back-or-remove) covers upgrades, removal and recovery. See [development notes](docs/DEVELOPMENT.md) for the toolchain and offline builds.

## What's coming

Read the [latest release notes](https://github.com/joltmon/joltmon/releases/latest) and [installation guide](docs/PREVIEW.md) for upgrade steps and known limitations. See the [roadmap and release checklist](docs/PLAN.md) for hardware tests and packaging. Estimated battery impact, read-only local MCP access and guided troubleshooting are [longer-term plans](docs/PRD.md).

[MIT license](LICENSE) · [joltmon brand kit](assets/joltmon/README.md)
