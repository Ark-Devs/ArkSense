# ArkSense plan

## What the others do, and where they hurt

| | SignalRGB | Armoury Crate | OpenRGB | ArkSense v1 |
|---|---|---|---|---|
| Whole-PC sync | Yes, 2D canvas | ASUS gear only | Yes, per-device effects | Yes, one sync line |
| Effects | Big library, made as HTML/JS "lightscripts" | Fixed list | Plugins | 7 built in, Rust |
| Music | Pro (paid) | Yes | Plugin | Yes, free, only listens while chosen |
| Screen ambience | Pro, screen capture | No | Plugin | Not yet (v2) |
| Game integrations | Pro, reads the screen | Limited | No | No |
| Fan control | Pro, few controllers | Yes, heavy services | No | Yes, fanctl with safety rules |
| Temperature lighting | Via system monitoring (Pro) | Aura "Smart" mode | No | Yes, free |
| Attack Shark R85 HE | Doesn't work | No | No | Yes: lighting, keymap, macros, Hall effect |
| Start-up | 30-60 s reported on its forum | Several services | Fast | One 7 MB exe, no services |

Complaints that repeat on SignalRGB's own forum and docs: the QtWebEngine
process using 10-30 % CPU and causing stutter in games, slow start, memory that
keeps growing (their docs have a page on it), screen capture costing frames,
and key features behind a subscription. A test this year found SignalRGB
running made 1 % lows worse in several games. Armoury Crate's problem is weight
too: many services, and it fights anything else that touches the lights or fans.

**Where ArkSense wins:** native Rust, no browser engine, no background
services, about 0.1 ms of work per frame, music and temperature effects free,
fans and lights in one place, and a keyboard nobody else supports.

**Where it doesn't yet:** no 2D canvas, no screen ambience, no game
integrations, no community effects, only a few devices so far.

## Architecture

```
arksense.exe
 ├─ window (egui, native OpenGL)          reads shared state, sends new settings
 ├─ engine thread                         owns every device, renders at 10-60 fps
 │    ├─ Aura USB      stream            onboard + ARGB headers, direct mode
 │    ├─ WLED          stream (DDP/UDP)   ESP32 + Coolmoon fans
 │    └─ R85 HE        built-in effects   written only when the scene changes
 ├─ fan thread                            fanctl runner: curves, safety, BIOS hand-back
 └─ music thread                          WASAPI loopback, only while Music is chosen
```

* **Sync line.** Every streamed zone has a position and width on one line from
  0 to 1. Effects are pure functions of (time, live inputs, position), so a
  wave crosses devices seamlessly. A 2D canvas can replace the line later
  without touching the drivers.
* **Two kinds of device.** Stream devices get every frame. Hardware devices
  (the keyboard) get the closest built-in effect, debounced.
* **One device trait.** A new device is one file implementing `LightDevice`.
  That is the plugin model for now; a script or WASM plugin system can come
  when there are devices worth it.
* **Hand-back on exit.** Each device restores what it had (keyboard), returns
  to its own effect (Aura, WLED) or stays as you chose in Settings.

## UI direction (v2)

v1 used egui, an immediate-mode Rust toolkit. It's light, but it can't reach
the polish of Wooting's or G HUB's apps: limited typography, no real shadows,
glow or layout. v2 keeps every line of Rust and moves the window to **Tauri**:
a web page in Windows' own WebView2. No bundled browser, so the exe stays
around 7 MB, and the page only draws (Rust owns all hardware).

* Frameless window with its own title bar and a live status pill.
* Sidebar like G HUB and Synapse: Overview, Lighting, then one entry per
  device, then Fans and Settings.
* Overview opens on a glowing live bar of every LED, device tiles with their
  own live strips, and CPU temperature, fans and engine cost.
* The keyboard page is built like Wooting's: the keyboard drawn large in the
  middle, a context inspector on the right, tabs for Lighting, Keymap, Macros
  and Actuation, and nothing written until you press Save.
* Ark-Devs house style: true black, white controls, red only for state, Sora and Space Mono, dots.

## Next, in the order I'd suggest

1. Run it on the PC: `--demo` first, then the R85 HE, Aura, WLED, then fans.
2. Scene switching from the tray menu (the tray icon itself is in v2).
3. Screen ambience (Windows desktop duplication, sampled at low resolution).
4. 2D layout canvas: drag devices onto a picture of the case.
5. Per-key keyboard effects if a safe live path turns up (the protocol doc
   lists music and screen modes 20-22 fed by the host, not yet decoded).
6. Split into a tiny background service plus a window that only opens when
   needed, if start-up still feels heavy.
