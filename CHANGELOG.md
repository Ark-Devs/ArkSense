# Changelog

## 0.7.0

* Every hardware driver now lives in its own folder under `drivers/`, with a
  `driver.toml` manifest. The build finds them and refuses clashing ids, key
  prefixes or USB ids, so contributors can't step on each other.
* New **Displays** page and display driver API: clock, sensor, text or the
  lighting scene on any screen, with rotation, brightness and OLED burn-in care
  (pixel shift, drift, sleep when idle).
* Display drivers: WLED 2D matrix (untested on hardware), a test screen, and
  stubs for the NZXT Kraken LCD and ASUS LiveDash OLED (no public protocol).
* Licence is now MIT only.
* First public release on GitHub.

## Before 0.7.0

* 0.6.4 imports SignalRGB-style effect files.
* 0.6.3 adds Game mode for Counter-Strike 2.
* 0.6.2 fixes the MSI (Windows refused 0.6.1's with error 2613), keeps sync line zones exactly where you drop them, lets you resize them by their edges, and keeps the keyboard light bar in step with the keys.
* 0.6.1 always runs as admin and installs from an MSI.
* 0.6.0 adds an Effects page with 20 effects, named RAM sticks on the sync line, free drag and double-click to flash a zone.
* 0.5.1 watches OpenRGB until its slower RAM scan finishes.
* 0.5.0 added a Windows installer, PawnIO for fans and sensors, a built-in OpenRGB that ArkSense downloads and runs hidden, a hardware scan, and sensors that work without HWiNFO or LibreHardwareMonitor.
