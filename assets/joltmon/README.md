# joltmon
PC vitals at a glance.

Start with joltmon-guide.pdf or open guide.html offline. The stationery photograph is an illustrative mockup. Use the SVG files for production.

## Choose a file

- light/ contains black artwork for light backgrounds. dark/ contains white artwork for dark backgrounds. Icons and social files include their own backgrounds in the named color.
- horizontal.svg combines the symbol and name. stacked.svg fits a square. wordmark.svg contains the name alone. symbol.svg is the six-stripe Bolt. All four are transparent, outlined vectors. PNG suffixes indicate width in pixels.
- icons/ includes a vector tile and individual PNG sizes. The small variants preserve the bolt with four stripes at 16 and 20 px and five at 24 and 32 px. Use the supplied pixels for these sizes.
- joltmon.ico includes ten Windows sizes from 16 through 256 px. Choose one tile color for the installed app. Windows does not switch ICO files automatically.
- web/ includes SVG and ICO favicons, an Apple touch icon (180.png), manifest icons and a sample site manifest. Deploy one web folder together and adapt start_url to the hosting path.
- social/ includes a square avatar (1024), link preview (1200 × 630), GitHub preview (1280 × 640) and banner (1500 × 500).
- tokens.css and palette.json contain matching theme values. Apply data-joltmon="dark" or data-joltmon="light" to the UI container.

## Brand copy

**Name** — joltmon, always lowercase.

**Tagline** — PC vitals at a glance.

**Short description** — A lightweight, open-source Windows 11 taskbar monitor for CPU, GPU, memory, network speeds and supported temperatures.

**About** — joltmon puts live PC readings beside the clock. Click the widget to see the last minute of activity. Monitoring works offline without an account or telemetry.

## Use on a theme-aware page

Adjust paths to match the page. If your application has a manual theme switch, follow that setting in preference to the system theme.

```html
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="dark/horizontal.svg">
  <img src="light/horizontal.svg" width="300" alt="joltmon">
</picture>
```

Keep the symbol upright and the lightning cutout open. Avoid shadows, colored fills, stretching, retyping the lettering or placing the logo directly over detailed photography. Choose a plain contrasting panel instead.
