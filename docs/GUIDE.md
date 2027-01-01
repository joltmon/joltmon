<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/joltmon/dark/horizontal.svg">
  <img alt="joltmon" width="184" src="../assets/joltmon/light/horizontal.svg">
</picture>

**PC vitals at a glance.**

# User guide

**[Find a Windows installer](https://github.com/joltmon/joltmon/releases)** · [Latest release and all files](https://github.com/joltmon/joltmon/releases/latest) · [Verify the download](PREVIEW.md#files-and-verification)

[Overview](../README.md) · [Hardware compatibility](HARDWARE.md) · [Privacy](../PRIVACY.md)

Run the installer `joltmon.exe` as a standard user. Setup installs for your account and adds joltmon to Start. For a [portable copy](https://github.com/joltmon/joltmon/releases), extract `joltmon-portable.zip` into a separate permanent folder and launch `joltmon.exe`. Look beside the notification area on each available taskbar. New profiles follow Windows with the Neutral accent, comfortable spacing and the Balanced layout. CPU, GPU, RAM, temperatures where supported, and upload and download speeds are visible by default. Screenshots here show the Windows UI with sample readings and fictional apps. Your sensors and available space will differ.

<img src="taskbar.png" width="420" alt="Balanced widget with CPU, GPU, temperatures, RAM, upload and download">

**Click** to see CPU, GPU, RAM and optional disk charts on the left. The right column groups system readings, optional network speeds and recorded spikes above Settings and Exit. Choose **Settings** to customize the widget. Use **Tab** or **Shift+Tab** to focus an action, then **Enter** or **Space** to activate it. Press **Esc** or click elsewhere to close just the panel. **Right-click** to open the dashboard or Settings, change readings, toggle load bars or startup, or exit. Change multiple readings without reopening the menu. On narrow screens the dashboard uses one column. Scroll the readings with the mouse wheel or arrow keys. Settings and Exit stay at the bottom right.

**Exit** on the dashboard or **Exit joltmon** on the right-click menu opens a confirmation dialog. **Cancel** has focus, so pressing **Enter** immediately keeps joltmon running. **Esc** and the close button also cancel. Confirm **Exit joltmon** to stop monitoring on all displays. This leaves your sign-in preference unchanged.

<img src="menu.png" width="244" alt="Quick toggles for each reading, load bars and startup, with Dashboard, Settings and Exit joltmon">

### Find the widget

On each launch, a welcome tip points to one visible widget for ten seconds. If the taskbar is hidden, the tip waits until a widget can appear. Two gentle pulses highlight the readings unless Windows animations are disabled or high contrast is active. Click the tip to dismiss it, or use the widget immediately. Reconnecting a monitor or restarting Explorer does not trigger it again.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="welcome-dark.png">
  <img src="welcome-light.png" width="414" alt="Welcome tip with shortcuts for the dashboard and Settings">
</picture>

To see the tip again, select **Settings → About → Show welcome tip**.

## Read the dashboard

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="dashboard-dark.png">
  <img src="dashboard.png" width="740" alt="Two-column dashboard with network activity, temperatures, Settings, History and Exit">
</picture>

On a [narrow screen](dashboard-narrow.png), CPU, GPU, RAM, network and hardware readings stack in one column. Settings and Exit stay below the scrollable readings.

An ellipsis **…** means the CPU or GPU needs another sample. A dash **—** means the reading is unavailable. A measured **0%** means idle. Missing samples leave gaps in the graphs. joltmon clears the graphs on resume or after a sampling gap of ten seconds or more.

RAM and video memory use GiB. If Windows changes the order of the graphics adapters, each graph follows its adapter. A replacement GPU starts a fresh graph.

Turn on **Settings → General → Disk space (C:)** to add a capacity bar below RAM. It shows the used percentage, used and total space, and available space in GiB for your Windows account. joltmon checks the fixed C: drive on opening and every ten seconds while the dashboard is visible. If C: is missing, inaccessible or a removable drive, the widget shows a dash.

Look for process count and uptime under **System**. These values remain visible when you disable both sensor categories.

<details>
<summary>See the Midnight Navy dashboard with CPU core bars and C: space</summary>

![Optional per-core bars and disk space alongside Wi-Fi, temperatures and power](popup.png)

</details>

## Choose what runs

Open **Settings → General**. The default readings use Windows counters and drivers already available on your PC. Select English, [Vietnamese](settings-vietnamese.png) or the Windows language. If the Windows language is unsupported, joltmon uses English.

![General with network speeds, power, temperature and startup on, disk space and app ranking off](settings-general.png)

Settings opens on the display where you invoked the widget. If the window is too small for the controls, use the scrollbars or the mouse wheel. **Tab** and **Shift+Tab** move between controls and bring the focused control into view. On a button, **Page Up** and **Page Down** scroll the page. Press **Alt** to see tab shortcuts.

Turn on **Settings → General → Spike recorder** to keep recent spike events locally; **Threshold alerts** requires it. Turn on **App ranking** to show the Apps tab; it samples only while Apps is open and visible unless the recorder is active.

### Monitoring history

Open **History** from the dashboard or Settings. Enable **Save history** to record system readings locally. **Keep for** offers **1 day**, **7 days**, **15 days** or **30 days** (default). An existing custom limit stays in effect until you choose a preset. Reducing the limit also expires older spike events. Cleanup runs while joltmon is running and catches up at startup.

![History with a 15-minute CPU chart, a spike marker and sample app peaks](settings-history.png)

Pick a metric and time range. **Older** and **Newer** move by one range. **Latest** returns to the present. For **Custom**, enter a duration and how many minutes ago the range ends, then choose **Apply**. Hover over a bar to inspect the local time, average and peak. Gaps indicate missing data. Thin red markers indicate spike events when available. Transfer totals estimate observed traffic from sampled rates.

The first saved readings normally appear within about a minute. joltmon keeps ten-second summaries for the most recent day and one-minute summaries for older readings. The chart combines them for longer ranges. An unexpected exit can lose buffered readings.

For app details, enable **Save app names and usage** separately. Each minute, joltmon keeps up to five executable names ranked by their busiest resource. It groups matching names across folders. **App peaks** shows the highest observed value and how many one-minute buckets contained that reading. Partial minutes count, so this is not a measurement of time spent using an app. Short tasks can go unsampled. Process I/O can include transfers other than disk traffic. Check the heading for the displayed resource: for example, the battery chart shows CPU activity for context.

Choose **Inspect a spike** or click a red marker to open a 15-minute view around a recorded event. The list switches to contributors sampled by **General → Spike recorder** during the event. A high reading at the same time is a clue, not proof of the cause. Choose **Latest** to return to the current range.

**Pause** keeps existing data and continues expiry. **Resume** starts a new interval. Turning off **Save app names and usage** deletes just the app records in History. **Clear history** removes system and app readings and leaves recording preferences unchanged. Turning **Save history** off also deletes both after confirmation. To delete spike events, turn off **General → Spike recorder** separately.

**Start with Windows** appears below Network speeds. New profiles default to on. Setup preserves a previous opt-out. Clear the checkbox to remove the sign-in entry. If startup points elsewhere, choose **Repair startup** to use the registered installation. Without an installation, **Use this version** registers the running portable copy.

Expand [General → Advanced](settings-advanced.png) for two CPU options. **Processor utility** accounts for CPU speed. Leave it off for busy time, the fraction of the interval the processors spent working. **CPU core bars** adds one dashboard bar per logical processor. Both options start off.

## Show joltmon on multiple monitors

![Taskbar page with the shared layout, live preview, load bars, accent and opacity](settings-taskbar.png)

Open **Settings → Taskbar**. Use **Show widget on** to select **Primary only**, **All taskbars** (the default) or **Custom selection**. Select a monitor and toggle **Show on this display** (**Show here** in a narrow window) to include or exclude it. Keep at least one selected. You can switch to **All taskbars** or **Primary only** and return to **Custom selection** later. Your previous choices for this setup are still there.

joltmon remembers the selection for each group of connected monitors. For example, choose just the large screen at work. The first time you dock at home, joltmon shows up on **All taskbars**. Pick the screens you want there. When you return to work, your office selection comes back automatically, even after restarting joltmon.

While Windows detects a new setup, joltmon waits for the same monitors to stay connected for two seconds. The display controls pause briefly. If the selected taskbar disappears, another available taskbar temporarily hosts the widget. The temporary taskbar stays out of your saved selection unless you select it yourself. The note below **Show widget on** explains what is happening. There are no extra notifications.

Changing the primary display, resolution, scale or arrangement keeps the same setup. **Primary only** follows the current primary screen. The widget layout, readings, opacity and thresholds are shared across all setups.

Each selected taskbar uses one shared layout, appearance, set of readings and thresholds. Windows scaling and the available space determine the size on each screen. To adjust placement, expand **Position and thresholds**.

| Control | What you can change |
| --- | --- |
| Readings | Toggle metrics and load bars across all selected taskbars. |
| Background opacity | Drag to preview 25% to 100% and release to save. Text and bars stay opaque. High contrast uses 100% and keeps your previous setting for other skins. |
| Position | Choose the notification area or the left edge, then move inward by 0, 16, 32 or 64 pixels at 100% scale. The left edge requires centered taskbar icons. |
| Appearance | Choose a skin, compact or comfortable spacing, accent and threshold colors. Windows contrast themes take priority. |
| Reset widget | Restore shared widget defaults and keep the current display selection. |

On upgrade, the primary display’s settings become the shared design. Power is available on the dashboard even with its taskbar checkbox cleared. Choose **Midnight Navy** and **Skin default** for the optional navy palette.

The live preview follows the selected taskbar's orientation. Look for the stacked preview on the right when the taskbar is vertical. **Auto-fit** means joltmon temporarily tightened the spacing or hid some readings to fit the available space. Your saved choices return when there is room again.

Quick menu changes save immediately. Press **Esc** to close the menu. Click a bar to open details in the same skin. **Ctrl+Alt+Shift+L** opens the native menu on the display under the pointer when the shortcut is available. Use **↑** and **↓** or **Tab** and **Shift+Tab** to move. **Home** and **End** jump to the first and last items. Press **Enter** or **Space** to select, **D** for Dashboard or **S** for Settings.

If a monitor has no Windows taskbar, enable **Show my taskbar on all displays** under **Settings → Personalization → Taskbar → Taskbar behaviors**.

![Custom selection with a display picker and Show on this display](settings-displays.png)

To make a smaller widget, turn off Network speeds. **Follow Windows** switches the same widget between these two appearances as the system theme changes.

| Light | Dark |
| --- | --- |
| <img src="light.png" width="229" alt="Balanced light layout with CPU, GPU and RAM"> | <img src="dark.png" width="229" alt="Balanced dark layout with the same readings"> |

joltmon uses the monitor identities Windows reports. A different dock, port or driver can give the same monitor a new identity. If that happens, choose your taskbars once for that connection.

## Vertical taskbars

When Windows puts the taskbar on the left or right, joltmon stacks the readings in the gap between app buttons and the notification area. The dashboard and shortcut menu open toward the desktop. Switching back to the top or bottom restores the horizontal strip. During a move, the widget can briefly hide while Windows repositions the notification icons. It returns automatically when the new position settles.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="side-sizes-dark.png">
  <img src="side-sizes.png" alt="Side taskbar layouts at 32, 48, 64 and 80 logical pixels with the same sample readings">
</picture>

The examples use simulated taskbar backgrounds. At 100% scaling a 48 px taskbar leaves 5 px clear on each side, or above and below the widget on a horizontal taskbar. At 32 px, CPU and GPU temperatures can occupy their own lines. Wider bars give the numbers and usage bars more room. The rounded background blends with the taskbar at 75% opacity by default while labels, readings and bars stay opaque. High contrast uses solid colors.

**Position** changes to **Bottom edge** or **Top edge**. The top option requires centered icons. **Move inward** adjusts the vertical offset. Settings places the preview on the right and stacks the readings vertically.

![Custom selection with a vertical preview beside layout and appearance controls](settings-side.png)

If more icons appear, joltmon can temporarily reduce the inset, tighten spacing or show fewer readings. When no safe gap is available, it hides the widget. Saved selections return when space allows. Use **Ctrl+Alt+Shift+L** to reach Settings if the widget is hidden and the shortcut is available.

## Widget layouts

Choose **Settings → Taskbar → Layout** to change all widgets together. The preview updates immediately. The widget has a flat background with no window border or shadow.

![Balanced, System size, Compact and Inline rendered in light and dark](widget-layouts.png)

| Layout | Label / value at 100% | Usage bars |
| --- | --- | --- |
| A · Balanced (default) | 12 / 14 px | 3 px below |
| B · System size | 12 / 12 px | 4 px below |
| C · Compact | 11 / 14 px | 4 px below, tighter spacing |
| D · Inline | 12 / 13 px | 4 px beside each percentage |

Compact temporarily uses tighter spacing. Switching layouts restores your spacing choice. Turn off **Show load bars** to leave only the labels and values.

The dashboard shows total GPU usage, VRAM, shared memory and the activity chart. Open **More sensors** for engine readings such as 3D, Copy and Compute.

## Set warning levels

![Position, network directions and shared warning and critical thresholds](settings-metrics.png)

Most changes take effect immediately. Expand **Taskbar → Position and thresholds**. For each reading, enter both limits with the warning below the critical level. You can switch tabs or displays while editing. An unfinished temperature pair keeps its original unit even if you switch between °C and °F. Choose **Save thresholds** or press **Enter** before closing Settings. If a pair is invalid, joltmon selects the field to correct and shows the range for that reading. Clear both boxes to remove a custom threshold pair. **Restore thresholds** resets all six pairs for all displays and keeps your metric selection. Power limits only affect highlighting, which starts off. Blank temperature fields use the automatic limits.

The widget, dashboard, **Spike recorder** and **Threshold alerts** share the same critical limits for CPU, GPU, RAM, VRAM and temperature. For RAM and VRAM, joltmon calculates the percentage using the capacity reported with each reading. After a memory upgrade, keep your existing limits. A new spike requires three consecutive critical samples at the new capacity. Older events keep their recorded percentages.

Each metric has its own 60-second cooldown. A spike on one metric can still be recorded while another event is in progress. Temperature spikes require three fresh, consecutive critical readings from the same verified CPU or GPU sensor. In **History**, select a temperature event to see the chart for that device.

If Explorer is restarting, joltmon retries undelivered alerts until their cooldown ends. Changing the Windows clock does not shorten or extend that wait. Disabling a threshold cancels its queued alert.

## Show network speeds

Network speeds start enabled on a new profile. joltmon reads the selected adapter once per second. It refreshes the adapter list on network changes and periodically while the connection is stable. The top row shows upload ↑ and the bottom row shows download ↓. Open **Settings → General** to choose **Automatic** or a specific **Network adapter**. To show only one direction, open **Taskbar → Position and thresholds** and clear the other direction.

- **Automatic** follows one routed adapter. A VPN and its underlying Wi-Fi or Ethernet connection can carry the same bytes, so joltmon never adds them together. Pin an adapter to track a particular connection, including a split-tunnel VPN or a local network without a default route.
- In the widget below, **↑ 17K** means 17 KB/s sent and **↓ 209K** means 209 KB/s received. Rates measure all traffic on that adapter in decimal bytes per second. **0 B/s** means idle. A dash means the adapter is unavailable or the sampler needs a fresh pair of readings. A disconnected manual choice stays selected.
- Click the bar to see the adapter and both rates even when taskbar space is limited. Turn off **Network speeds** to stop sampling. Hiding one arrow changes the widget while the dashboard keeps both directions.

<img src="speeds.png" width="426" alt="Taskbar with upload above download and the optional VRAM and APU columns">

[Automatic Wi-Fi selection in General](settings-network.png) · [Upload-only selection](settings-network-metrics.png) · [Dashboard during a download](network-popup.png)

## Read the sensor panel

In **Sensors**, each selector lists the original channels from the enabled providers. **Automatic** chooses a reading for you. The checkboxes control the Windows battery, energy meters, WDDM GPU temperature and ACPI thermal zones independently. Turning off a provider stops its reader. Clearing **Power** or **Temperature** under **Taskbar** hides the widget reading on all displays. Use **General** to stop the corresponding collector.

With **Temperature** selected in Taskbar, the upper row shows available CPU and GPU temperatures next to their labels. **70°** means 70°C. Fahrenheit uses **°F**. The percentage and bar below each label show utilization. A verified CPU-linked thermal zone can differ from the on-die temperature. Unknown zones never supply the CPU label. If you pin a different zone, or hide the corresponding utilization column, a separate temperature column preserves that reading.

The dashboard shows battery status, the selected power reading and separate CPU and GPU temperatures when enabled. Choosing a taskbar source leaves the dashboard temperature table in place. A selected ACPI zone appears separately unless it already supplies the CPU row.

| Temperature | Meaning |
| --- | --- |
| Current | Latest fresh reading. A dash means missing, unavailable or expired. |
| Peak | Highest observed sample for that source since launch. Sampling runs about every three seconds and can miss brief spikes. Changing GPU adapters resets the GPU peak. |
| Rated max | A published limit for the exact CPU model or the maximum reported by the graphics driver. A dash means no verified limit. |

**CPU · THRM** identifies a CPU-related firmware zone on [verified hardware](HARDWARE.md#dashboard-temperatures). The CPU limit applies to the processor junction. A firmware zone can lag or differ from junction temperature. **No verified sensor** means joltmon cannot link a firmware sensor to the CPU on this PC. A dash in **Current** means there is no fresh reading. A processor can have a known rated limit even when its current temperature is unavailable.

If an enabled reader still has no CPU or GPU reading after 10 seconds, choose **Report missing temperature on GitHub** below the table or in **Settings → Sensors**. The link appears immediately for a CPU without a verified mapping. You can also [open the hardware support form](https://github.com/joltmon/joltmon/issues/new?template=temperature.yml) directly. No hardware details are filled in automatically. Enter only what you want to share publicly.

CPU, GPU, RAM and VRAM load use the shared warning and critical colors, starting at 60% and 85% by default. With no custom temperature limits, **Current** and **Peak** are highlighted at 80% and 90% of the rated maximum in Celsius. Where the rating is unknown, the thresholds are 80°C and 90°C. Only current readings can trigger a spike. **Taskbar → Position and thresholds** overrides the limits for all displays. Switching to Fahrenheit preserves the same limits.

| Taskbar label | Reading |
| --- | --- |
| BAT | Battery discharge in watts. Automatic power prefers this while discharging. |
| APU, SKT, PKG | APU, socket or CPU package power. Automatic power falls back to an available energy meter. |
| CPU, GPU, CORE, SYS | CPU, graphics, individual core or system power in watts. |
| CPU°, GPU°, ZONE | Verified CPU temperature, graphics temperature or a thermal zone. Automatic temperature prefers the GPU, then the hottest available zone. A zone may cover several devices. |
| PWR, TEMP | Generic labels when the source has no short name or no reading is available. |

Choose **More sensors** or press **Enter** in the popup to see GPU Copy and Compute activity, original sensor names, sources and values. A dot marks the source in use when selection is automatic. Click a row or use the arrow keys and **Enter** to pin it across all displays. Short screens show fewer sensors on each page to keep the text readable. **Page Up** and **Page Down** move one visible page at a time. Choose **Automatic** for that category to reset it. **Esc** returns to your previous position in the summary. Press it again to close the popup. A missing pinned source stays selected and displays a dash.

APU and socket meters remain separate in **More sensors**. If you pin Socket Power and the raw readings match for five consecutive samples with changing power, its dashboard label includes APU until they diverge. Component readings can overlap. Adding them can overstate consumption.

<img src="inventory.png" width="664" alt="First sensor page showing sources and watts for separate APU and socket meters">

[Default sensor settings](settings-sensors.png) · [Supported hardware and limitations](HARDWARE.md)

Windows energy meters can provide CPU package watts on supported devices. Select a meter such as `RAPL_Package0_PKG` under **More sensors** to show **CPU package #0 · RAPL** on the dashboard. The taskbar shows tenths of a watt below 10 W and displays `<0.1W` for smaller positive readings. CPU Power, package power and battery draw measure different scopes. Keep them separate.

## Investigate a CPU spike

Suppose the taskbar shows **18% CPU** while you export a document. The one-minute chart can show when the increase began. To see which apps are busy, inspect them while the load is still present.

1. Turn on **App ranking** under General. Open **Apps** and wait for two samples. Click the **CPU** column to put the busiest apps first.
2. In this example, **CanvasLab.exe** accounts for **7.4%** across three processes. The app name groups matching executable names, even if the programs came from different folders.

![CPU ranking with CanvasLab.exe at the top with three processes](apps.png)

3. Search for **CanvasLab** and watch the CPU column as the export finishes. A drop helps connect the workload to the spike. Choose **Clear search** to compare apps again.

**Sampling** means Windows supplied counters but joltmon needs another reading to calculate rates. **Partial** means some counters or instances are missing from the totals. **Access denied** means Windows refused access to every instance; **Unavailable** means there were no usable readings. After an interruption of ten seconds or more, the table starts sampling again.

Reads and writes include non-disk I/O. The physical disk figures at the bottom cover the entire system. A high rank is a lead for investigation. It cannot establish which app consumed the most battery. [How the counters work](PHASE-2.md#what-the-readings-mean)

## Updates and feedback

Open **Settings → About** and select **Check for updates**. A dot on the dashboard gear means a newer version is available. Choose **Release notes** to review the changes.

- **Update and restart** verifies the update and restarts your installed copy.
- **Download portable ZIP** opens the matching GitHub download in your browser. Exit joltmon before replacing the files. If you also installed joltmon, open it from Start to update that installation.
- **Download installer** appears when an installed build lacks an update key. [Verify the installer](PREVIEW.md#files-and-verification) before running it.

**Check for updates daily** and **Include beta releases** start off. Daily checks run only while joltmon is open and never start a download. **Remind me tomorrow** hides the notification for 24 hours. **Skip this version** hides it for this release. Choose **Restore notification** to undo either choice.

**Spike recorder**, **Threshold alerts**, **App ranking**, **Disk space (C:)** and **CPU core bars** default to off. The recorder stores a rolling 30-second buffer and up to 20 local spike events with up to 30 seconds before and after the trigger. Click an event on the dashboard to expand its top contributors and capture coverage. Alerts require the recorder and show a notification when a new event starts. Click the notification to open the dashboard. Turning off the recorder also disables alerts and deletes `%LOCALAPPDATA%\joltmon\events.bin`.

If **General** shows a spike recording warning, check free disk space and close any program holding `events.bin` open. joltmon retries while it runs. Keep it open until the warning clears to save new events held in memory.

The **Performance** line under **CPU** shows effective speed relative to nominal (`% Processor Performance`). Under sustained load, three consecutive readings below 90% trigger a slowdown message. **Thermal or power limit** appears only when a verified CPU sensor also reaches its warning threshold. **Commit charge** shows Windows virtual-memory commitment, and **Disk activity** shows busy time, queue length and average response time. **Click CPU, GPU or RAM** to open the Apps tab sorted by that resource. Apps also shows dedicated GPU memory, and the status line includes system commit pressure.

On a laptop, **Battery** shows charge, state, power draw and an estimated time left from the recent discharge average and Windows remaining capacity. With the recorder enabled, **App activity (est.)** lists the relative share of observed CPU/GPU activity for top apps during unplugged samples; it is not a measured per-app wattage.

![joltmon About with version, manual update check, feedback and author links](settings-about.png)

If the check cannot access the public feed, choose **Release notes** to open GitHub in your browser. Draft releases are excluded from the public feed. An unavailable feed does not tell you whether your copy is current.

- **Browse issues** lets you look for existing reports.
- **Send feedback** and **Report an issue** open different drafts on GitHub. Review the text and remove sensitive details before submitting.
- **Star on GitHub** opens the repository. Select **Star** there if you want to support the project.
- The footer links to [Azad Shaikh’s website](https://azadshaikh.com) and [GitHub profile](https://github.com/azadshaikh).

## Upgrade, roll back or remove

- **From LoadOwl.** Exit the old app and run the installer `joltmon.exe` before launching a portable joltmon build. First-time setup copies the prior registry preferences if no joltmon profile exists. Keep **Start with Windows** checked to move a recognized sign-in entry. If you opt out, disable startup in the old app as well. Confirm your settings before removing the previous app. Its saved recordings remain in the original folder. A portable-only switch starts a separate profile.
- **Installed copy.** For subsequent joltmon beta updates, enable **Include beta releases** in **Settings → About**, then **Check for updates → Update and restart**. joltmon checks the signed manifest and installer before closing. If the new build fails to start, the helper tries to restore the previous files. See [recovery instructions](UPDATES.md#restart-and-recovery) if a backup remains.
- **Stay portable.** Exit joltmon, keep a backup and replace the four files with the contents of the [verified ZIP](PREVIEW.md#files-and-verification).
- **Roll back manually.** Exit and uninstall the installed version first. Restore a trusted backup of the earlier version. Confirm your startup preference after switching.
- **Remove.** Exit joltmon and uninstall through **Windows Settings → Apps → Installed apps**. For a portable-only setup, disable startup before exiting and delete the extracted files. [Preferences remain in your account](../PRIVACY.md) until you reset them.

Use one overlay at a time to avoid covering the same taskbar area. To report a problem, include the Windows build, display scale, selected options and steps to reproduce. Omit real process names, usernames, serial numbers and full desktop screenshots.
