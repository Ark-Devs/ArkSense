# Changelog

## 0.7.3

* New driver `aula-win60he`: AULA WIN 60 HE MAX keyboard lighting with its
  built-in effects, on the USB cable. Untested on the keyboard.
* New driver `attack-shark-x11`: the Attack Shark X11 mouse's light, on the
  USB cable. It reads the mouse's sleep and click settings first and keeps
  them. Untested on the mouse.
* ArkSense no longer lists the Attack Shark R85 HE as "Not found" on PCs
  without one. The Keyboard and Mouse pages show what is actually plugged in.
* The Attack Shark receiver is named as a receiver, with a warning that its
  DPI settings are for the R1 (the X11 uses the same receiver id).
* OpenRGB status explains what to do when it finds nothing (Gigabyte boards
  and RAM need it as administrator) or isn't answering (start its SDK server).
* Fans: when the board's fan chip isn't supported (Gigabyte's ITE chips), the
  page says so in plain words.
* Update notice: a banner on the home page when a newer release is on GitHub,
  with a button to the release page. Settings, "Check for updates" turns it off.

## 0.7.2

* LiveDash: the `asus-livedash` driver now speaks the two LiveDash versions
  worked out in the open, ROG Strix X299-E Gaming II (128 x 32 picture, from
  openlivedash's protocol notes) and ROG Maximus Z690 Extreme (text, from
  Polylux). Neither has run in ArkSense yet. Other boards, the Maximus XII
  Extreme included, still need their protocol recorded.
* Displays: **Copy ASUS USB details** lists every ASUS USB device with its
  report descriptor, read only, to help add new LiveDash boards.
* New guide: docs/livedash-capture.md.
* Screens that draw their own text get a label and a value.

## 0.7.1

* Fixes updating from an older version, where the new pages (like Displays)
  didn't show. The installer now closes the running ArkSense before removing
  the old version, always copies its own files, and the exe carries its real
  version number (0.6.4 and 0.7.0 both said 0.6.4 inside).
* ArkSense clears WebView2's cached copy of its window once after each update.
* The Displays page says so when it can't read the screen list, instead of
  waiting forever.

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
