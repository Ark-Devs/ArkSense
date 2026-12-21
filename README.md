# ArkSense

One small Rust app for a PC's lighting, fans, sensors and peripherals, built to
replace Armoury Crate, SignalRGB, the Attack Shark apps and HWiNFO's everyday jobs.

* **One scene across every light.** Every LED sits on one shared "sync line",
  so a rainbow really flows from the board to the fans instead of each device
  running its own copy. Anything OpenRGB knows can join in.
* **Every sensor in one list.** Temperatures, fans, loads, clocks, power and
  voltages, searchable, renamable, with two minutes of history and CSV logging.
* **Fan curves from any sensor.** Radiator fans can follow the GPU. fanctl's
  safety rules stay in charge (pump floor, critical temperature, lost sensor =
  full speed, fans back to the BIOS on exit, crash or kill).
* **Profiles** that switch by themselves when a game starts, **temperature
  alerts**, and a small **in-game overlay**.
* **The whole R85 HE and the R1 mouse.** Keyboard lighting, keymap, macros and
  Hall effect settings; mouse DPI stages, polling rate and debounce; key macros
  on the buttons of any mouse.
* **Light and always there.** One exe plus one small DLL. It starts with
  Windows in the tray and puts your last lighting back.

* **Screens too.** Pump LCDs, motherboard OLEDs and LED matrices get a clock,
  any sensor, your own text or the lighting scene, with burn-in care for OLEDs.
* **Open to new hardware.** Every driver is one folder under `drivers/`; add
  yours without touching the rest (see [drivers/README.md](drivers/README.md)).

> **Status: 0.7.3.** Every hardware driver lives in its own folder under
> `drivers/` so anyone can add one, there's a **Displays** page for screens,
> and it's MIT licensed. 0.7.3 adds untested drivers for the AULA WIN 60 HE
> MAX keyboard and the Attack Shark X11 mouse, and an update notice.
> On the maintainer's PC (ROG Maximus XII Extreme, Attack Shark R85 HE, NZXT
> RGB & Fan Controller, 4 G.Skill sticks through OpenRGB), the lights of all
> of those sync. Much else hasn't run on real hardware yet: read
> "What is untested" before you rely on it. Earlier versions are listed in
> [CHANGELOG.md](CHANGELOG.md).

## Installing

Run the newest `ArkSense-*.msi` from the [latest release](https://github.com/Ark-Devs/ArkSense/releases/latest). Windows asks for admin rights, and may show a
"Windows protected your PC" warning because the installer isn't code-signed
yet: choose More info, then Run anyway. After the licence page it:

1. closes any running ArkSense and removes an older ArkSense installed by the
   0.5.x or 0.6.0 setup.exe, keeping your settings;
2. installs ArkSense to Program Files, with the signed PawnIO modules;
3. downloads Microsoft WebView2, which draws the window, if it's missing
   (Windows 11 already has it);
4. installs the PawnIO driver, unless it's already there (fans, RAM lighting
   and the CPU, voltage and board sensors need it);
5. downloads the official OpenRGB 1.1 from codeberg.org, checks it against a
   known SHA-256 and unpacks it into `components` beside arksense.exe;
6. adds a log-on task so ArkSense starts with Windows as admin, and starts it.

A download that fails doesn't stop the install; ArkSense's Settings, Setup can
retry it. Uninstalling from Settings, Apps removes ArkSense, its log-on task
and the downloaded OpenRGB, and leaves PawnIO (other tools use it) and your
settings in `%APPDATA%\ArkSense`.

ArkSense always runs as admin from 0.6.1: RAM lighting, the CPU temperature
and fan control all need it. Opened from the Start menu, Windows asks first;
started with Windows, it doesn't. The older NSIS setup.exe in `installer/`
still builds.
The portable zip still works too; it just skips the installer's checks.

## OpenRGB inside ArkSense

ArkSense starts its downloaded OpenRGB hidden, as a local server on port 6742,
with its own settings folder, and stops it when ArkSense quits (a Windows job
object makes sure of that even after a crash). If you already run OpenRGB with
its server on, ArkSense uses yours instead. OpenRGB isn't bundled: it's
downloaded from its official source, so ArkSense stays MIT and OpenRGB
keeps its own GPL-2.0 licence and source. RAM lighting through OpenRGB needs
ArkSense running as admin and the PawnIO driver.

## Hardware scan

The first start opens Hardware scan. It lists every USB device from a maker of
RGB gear, and every device with a vendor-specific HID interface, sorted into:
driven by ArkSense, driven through OpenRGB, OpenRGB may support it (when
OpenRGB isn't running), and not supported yet, with a button that copies the
device's details. Most RGB gear needs no Windows driver at all; what it needs
is software that knows its protocol, which is ArkSense's own drivers or
OpenRGB. RAM and most graphics cards aren't on USB, so they appear only through
OpenRGB.

## Close other lighting apps first

SignalRGB, Armoury Crate (and its ASUS LightingService), iCUE, NZXT CAM, G HUB,
Synapse, MSI Center and RGB Fusion all write to the same controllers. Two
programs writing to one controller makes the lights flicker between both
programs' colours. ArkSense shows a red warning while any of them runs. Quit
them fully (tray icon too), or turn off, in them, the devices ArkSense drives.
OpenRGB is fine for the devices ArkSense uses through it.

ArkSense writes a still scene once and then only when the colours change; only
WLED gets a repeat every second, because WLED goes back to its own effect if it
stops hearing from ArkSense.

## Supported hardware

ArkSense finds what's plugged in when it starts (Settings, "Check again" looks
again) and shows only what it found. Anything it can't drive is listed with the
reason instead of failing.

### Lighting

| Hardware | How | Status |
|---|---|---|
| ASUS Aura USB controllers (ROG/TUF/Prime boards since about 2019: onboard LEDs and ARGB headers) | ArkSense's own driver, USB HID direct mode | Written from OpenRGB's protocol notes. Runs on a Maximus XII Extreme |
| Attack Shark R85 HE (ROYUAN board 3123), R86 HE | ArkSense's own driver, USB cable only | Lighting runs on an R85 HE; R86 HE untested |
| NZXT RGB & Fan Controller (the one built into the H9 Elite is 1e71:2011), NZXT RGB Controller, Smart Device V2, HUE 2, and the F120/F140 RGB, RGB Duo and RGB Core fans on them | ArkSense's own driver, USB HID direct mode. LED counts are read from the controller | Ported from nzxtcli (MIT). Runs on the 1e71:2011 controller. Lighting only, not fan speed |
| AULA WIN 60 HE MAX keyboard (1ca2:1902) | ArkSense's own driver, USB cable only, the keyboard's built-in effects. Lighting only, no keymap | Untested. Written from the MIT aula-win60he-tool and the SDK it uses |
| Attack Shark X11 mouse (1d57:fa55 on the cable) | ArkSense's own driver, USB cable only, the mouse's built-in effects. Its sleep and click settings are read first and kept | Untested. Written from the MIT attack-shark-x11-driver docs |
| Gigabyte boards (RGB Fusion 2) | Through OpenRGB. Needs OpenRGB as administrator with PawnIO | Not checked by ArkSense; depends on OpenRGB's support for the board |
| Any WLED controller (ESP32/ESP8266 LED strips and fans) | Network: DDP frames + JSON API | Untested |
| **Everything OpenRGB supports**: RAM (Corsair, G.Skill, Kingston, TeamGroup...), GPUs, coolers and AIOs, mice, headsets, other boards, LED strips | OpenRGB's SDK server (ArkSense runs its own copy, or uses yours on port 6742) | Runs with OpenRGB 1.1 (4 G.Skill RAM sticks) |

Boards, keyboards and NZXT controllers that ArkSense drives itself are left out
of the OpenRGB list so two programs never write to the same device.

If a device from a maker ArkSense has a driver for is plugged in but can't be
used (only its 2.4 GHz receiver, the vendor app holding it, or a model
ArkSense hasn't been checked against), it shows in the sidebar, marked "Not
found", with the reason. On a PC with none of that maker's hardware, nothing
is listed.

The Attack Shark R1 and X11 share one 2.4 GHz receiver id, so on the receiver
ArkSense can't tell them apart. The Mouse page's DPI settings are for the R1;
the X11's light needs its cable.

Fan control drives the Nuvoton NCT6797D, NCT6798D and NCT6799D chips found on
many ASUS boards. Gigabyte boards use ITE chips, which ArkSense can't drive
yet; their fan speeds still show on the Sensors page.

### Update notice

ArkSense looks at the latest release on GitHub at start-up and every six
hours, and shows a banner on the home page when there's a newer version. The
button opens the release page; nothing is downloaded or installed by itself.
Turn it off with Settings, "Check for updates". It needs releases published
with a version tag such as `v0.7.3`.

### Sensors

Built in, no other program needed:

* **Windows performance counters** (no admin, no driver): CPU load per thread
  and in total, CPU effective clock, GPU load per engine (any brand), memory use.
* **PawnIO, as admin**: CPU package and per-core temperatures, per-core
  effective clocks, CPU package and core power (Intel), the board's fan speeds,
  temperatures and voltages from the Nuvoton chip. Voltage names follow the
  ROG Maximus XII Formula's map in LibreHardwareMonitor (the Extreme isn't
  listed there), so check them against the BIOS once. DRAM voltage and VRM
  temperature on ASUS boards sit in ASUS's embedded controller, which
  ArkSense doesn't read yet.
* **AMD driver** (atiadlxx.dll): GPU temperature, fan, core and memory clocks,
  load and core voltage on Radeon and FirePro cards, through AMD's Overdrive 5
  calls. Newer cards may not answer those.
* **NVIDIA driver** (NVML), LibreHardwareMonitor and HWiNFO as before.

| Source | What you get | Needs |
|---|---|---|
| The board's fan chip (Nuvoton NCT6798D, through fanctl) | CPU, socket and board temperatures, every fan header's speed | Admin rights and the PawnIO driver |
| NVIDIA graphics cards (NVML, part of the driver) | Temperature, fan, power, core and memory clocks, load | An NVIDIA driver |
| **LibreHardwareMonitor** (MPL-2.0) | Everything it reads: CPUs (Intel, AMD), AMD and Intel GPUs, most board sensor chips, drives, memory | LibreHardwareMonitor running with Options > Remote Web Server on (port 8085) |
| **HWiNFO** | Everything it reads | HWiNFO running with Shared Memory Support on. The free version turns that off after 12 hours; tick it again or use HWiNFO Pro |

ArkSense reads LibreHardwareMonitor's and HWiNFO's published data; it includes
none of their code.

### Fan control

| Hardware | Status |
|---|---|
| Nuvoton NCT6798D (ASUS Z490/Z590 and many others) | fanctl's register map, unit-tested, never run on a board |
| Other Super I/O chips | Read only: speeds and temperatures show, nothing is written |
| GPU fans | Shown, not controlled |

### Mice and keyboards

| Hardware | What works | Source |
|---|---|---|
| Attack Shark R1 (1d57:fa60 receiver, 1d57:fa61 cable) | Six DPI stages, active stage, polling rate, debounce, sleep, angle snap, ripple control. Lift-off distance isn't known yet | Ported from jlucaso1/attack-shark-r1 (MIT OR Apache-2.0); untested |
| Any mouse | Back, forward and middle buttons can play recorded key macros (software, while ArkSense runs) | ArkSense |
| Attack Shark R85 HE | See the keyboard page below | Sharkfin's protocol docs |

Not driven: the DeepCool LE720 pump display (no USB), fan speed on the NZXT
controller, and the ASUS Fan Extension Card II headers (no public protocol). If their ARGB
cables go to a board ARGB header, they become part of the Aura zones.

## The window

Rust does all the work; the window is a small web page shown by Windows' own
WebView2 (built into Windows 10 and 11), through Tauri. That's what lets it
look like a modern app (custom title bar, the Ark-Devs look: true black, Sora and Space Mono type, dot-matrix and LED-dot previews)
without shipping a browser. The page only draws: it never touches hardware.

## Pages

### Keyboard page

* **Lighting:** follow the PC scene, or pick any of the keyboard's 19 effects
  by hand with colour, rainbow, brightness, speed and direction, plus the side
  light. **Per-key paint** stores your colours in the keyboard (mode 13).
* **Keymap:** click a key, pick what it does (letters, symbols, F1-F24,
  navigation, modifiers, media keys, Fn, disabled). Changes wait until you
  press Save. Labels come from what the keyboard actually reports.
* **Macros:** 50 slots. Record by typing, edit the waits, set repeats, name
  them, and put one on a key (play once, toggle loop, or while held).
* **Actuation:** select keys (or All / WASD / Letters) and set the press
  point, rapid trigger with its press and release steps, and the bottom dead
  zone. Presets: Rapid 0.4 mm RT, Competitive 1.0 mm RT, Balanced 1.5 mm,
  Typing 2.0 mm. Each Save is one write to the keyboard's memory, and values
  outside safe ranges (0.1-3.4 mm actuation) are refused.

### Why the keyboard plays its own effects

The R85 HE keeps lighting settings inside the board. Its per-key colour upload
goes to flash, and Sharkfin measured that repeated uploads stall the USB
endpoint until the keyboard is replugged. So ArkSense never streams to it: it
picks the keyboard's closest built-in effect (static, breathing, spectrum,
wave) with your colour and speed, and only writes when the scene really changes
(after you stop dragging a slider, and for CPU temperature no more than once
every 3 s by default). On quit it puts back exactly what the keyboard had.

## Displays

The **Displays** page lists every screen a driver found. For each one you
choose what it shows (a clock, any reading from the Sensors page, your own
text, or the lighting scene), its colours, brightness and rotation, and see a
live preview of the exact picture.

**Burn-in care** (on by default for OLED screens): pixel shift moves the
picture a little every minute, drift makes the content glide around the
screen, and sleep blanks it when the PC has been idle. These slow down new
wear; they can't remove burn-in a panel already has.

| Screen | Driver | Status |
|---|---|---|
| WLED LED matrix (set up as 2D in WLED) | `wled-matrix`, DDP over the network | Untested on hardware |
| Test screen (only in the window) | `virtual-screen` | Working |
| NZXT Kraken pump LCD | `nzxt-kraken-lcd` | Stub: no public protocol |
| ASUS ROG LiveDash OLED on the Strix X299-E Gaming II (picture) and Maximus Z690 Extreme (text) | `asus-livedash` | Untested in ArkSense; protocols from openlivedash and Polylux, who ran them on those boards |
| LiveDash on other boards, Maximus XII Extreme included | none yet | Protocol not known: see docs/livedash-capture.md |

The NZXT stub notices the pump but can't draw on it: its screen protocol is
only described in GPL code (which can't be copied into this MIT project) and
needs a WinUSB driver that stops NZXT CAM working. LiveDash differs from board
to board; for a board that isn't supported yet, **Copy ASUS USB details** on
the Displays page (read only) and
[docs/livedash-capture.md](docs/livedash-capture.md) explain how to record
what Armoury Crate sends, which is what a new driver needs.

## Effects

The **Effects** page is the library: every effect with a live preview, sorted
into Basic, Calm, Lively, Music and Reacts to the PC, with search and stars.
Click one and it plays on every synced device at once. Each effect keeps its
own colours, speed and other settings, so switching back brings them back;
Reset puts one back to how it started.

- **Basic:** Static, Breathing, Spectrum, Rainbow wave, Gradient flow, Off.
- **Calm:** Aurora, Ocean, Candle, Starfield.
- **Lively:** Matrix rain, Fire, Meteor, Ripple, Scanner, Heartbeat.
- **Music:** Music (a bar from the middle with the bass), Music rainbow, Beat
  flash. They listen to what Windows is playing (WASAPI loopback) only while
  one of them is chosen.
- **Reacts to the PC:** CPU temperature, cool at idle and hot under load.

Starred effects show on the Lighting page and the Overview. Save any setup as
a named scene on the Lighting page.

The keyboard and its light bar can't stream colours, so they play their
nearest built-in effect (Matrix rain and Starfield breathe in your colour,
Aurora and Ocean become a wave, Music rainbow becomes Spectrum, and so on).
The light bar's wave animates faster than the keys' at the same setting, so
for wave effects it runs 2 steps slower; the Bar wave speed slider on the
Keyboard page changes that. Other effects use the keys' own speed.

On the sync line, drag a zone anywhere and it stays exactly where you let go.
Drag its left or right edge to make it shorter or longer: a shorter zone
squeezes the effect, so waves cross it faster.
Double-click a zone (or press Flash it on a device page) and that zone flashes
white for three seconds so you can see which fan or stick it is. RAM sticks
that OpenRGB lists as "ENE DRAM" with an unnamed zone show as RAM 1 to RAM 4,
and NZXT channels show their channel number.

## Importing effects

Effects, Import effect takes a SignalRGB-style effect file: one `.html` page
that draws on a canvas (usually 320 × 200) and lists its settings in
`<meta property="…" type="number|hue|boolean|color|list|textfield">` tags.
Community effects usually sit in `Documents\WhirlwindFX\Effects`. ArkSense
keeps a copy in `%APPDATA%\ArkSense\effects`, turns each setting into a
slider, switch, colour picker, list or text box, and runs the page in a
sandboxed frame served with a policy that blocks every network and file
request. A small script samples the canvas from left to right along the sync
line about 25 times a second; the keyboard shows the average colour.

Effects that load scripts or images from the internet won't draw, and
effects built on SignalRGB's own engine features (screen capture, game
integrations) won't react, because those aren't there. Music effects get
ArkSense's loudness and bass as a rough stand-in. SignalRGB's built-in
effects belong to SignalRGB; import ones you made or that their authors share.

## Game mode (Counter-Strike 2)

While you play CS2, every light shows the match: green at 70 to 100 health,
yellow around 40 to 50, red and pulsing below 25, dim red when you're dead.
Getting hit flashes red, each shot is an orange burst, a flashbang turns
everything white and fades as your sight comes back, and standing in fire
flickers orange. The keyboard holds the health colour, because hits and shots
are too quick for its built-in effects. Outside a match your normal effect
comes back.

It uses Valve's Game State Integration, the official feed tournament overlays
use: Game mode, Set up CS2 writes `gamestate_integration_arksense.cfg` into
CS2's `game\csgo\cfg` folder (found through Steam's library list), and CS2
then posts its state to `127.0.0.1:3471`. ArkSense never reads or touches
the game. The file carries a random token so ArkSense only listens to CS2.
Restart CS2 after setting it up. The Try it buttons show each state without
the game. Other games aren't supported yet.

## Try it without any hardware

```
arksense.exe --demo
```

Pretend devices, a simulated keyboard (every Keyboard page control works on
it) and a simulated fan chip. Nothing is sent anywhere.

## First real run

1. **Quit Armoury Crate, its LightingService, and SignalRGB.** They grab the
   same USB devices and will fight ArkSense. In Services, stop "ASUS
   LightingService" (or uninstall Armoury Crate).
2. Start `arksense.exe`. Devices → it should list **ASUS Aura** and the
   **R85 HE** (keyboard on the cable; 2.4 GHz and Bluetooth can't take settings).
3. For each ARGB header, set the **LED count** of what's plugged in (the board
   can't report it). Too high is harmless; too low leaves LEDs dark.
4. Devices → WLED → enter the ESP32's IP address → Add.
5. Drag **Position** and **Width** so zones follow the order they sit in the case.
6. Fans: see below.

### Fans

Fan control is fanctl running inside ArkSense. It needs:

* **PawnIO** from <https://pawnio.eu>, and `LpcIO.bin` + `IntelMSR.bin` from
  <https://github.com/namazso/PawnIO.Modules/releases> in a `modules` folder next
  to `arksense.exe`.
* **Admin rights.** The Fans page has a "Restart as administrator" button.

Then on the Fans page:

1. Rename each header (for example "Radiator (3 fans)"). Headers reading 0 rpm
   are hidden until you show them.
2. Turn on **Fan curves from ArkSense**, open a header's **Curve**, pick the
   sensor it follows (any temperature on the Sensors page, the GPU included),
   drag the points or start from Quiet, Balanced or Performance.
3. Check which header is which, then turn on **I've checked which header is
   which**. Until then the curves are only simulated.

A fanctl config at `C:\ProgramData\fanctl\fanctl.toml` still works when
ArkSense's own curves are off.

Safety: pumps never below 50 %, fans never below 20 % unless allowed, every fan
to 100 % at the critical temperature, a fan whose sensor stops reading goes to
100 % after 3 seconds. Fans go back to the BIOS when ArkSense quits or crashes,
and a small watchdog copy of ArkSense puts them back if ArkSense is killed
outright. One gap: on log-off the fans stay as they were until the next start or
a reboot.

### Sensors, logging, alerts and the overlay

* **Sensors:** every reading, grouped by part, searchable. Click a name to
  rename it, hide what you don't need.
* **Logging:** Start logging writes a CSV (UTC time, seconds, one column per
  reading) to `%APPDATA%\ArkSense\logs` every 1, 2, 5 or 10 seconds. Untick a
  row's dot to leave it out.
* **Alerts:** set a limit on any reading. Going over it shows a Windows
  notification once, and it re-arms 3 degrees below.
* **Overlay:** pick readings with Overlay, then press Ctrl+Shift+O in a game. It
  is a normal always-on-top window that clicks pass through; nothing is injected
  into the game, so anti-cheat has nothing to object to. It shows over games in
  borderless or windowed mode, not exclusive full screen.

### Profiles

Save the lighting (and, if you like, the fan curves) as a profile, add the
games that should turn it on (cs2.exe and so on), and pick a default for the
rest of the time. With "Switch automatically" on, ArkSense checks every 2
seconds. Turning a profile on by hand sticks until a listed program starts or
quits.

### Start with Windows

On by default from the first start: ArkSense opens in the tray and puts your
last profile and lighting back. The tray menu has the switch, and quitting is
only from the tray. Turned on from a normal window it uses your user's Run key
(lighting from boot, fans after "Restart as admin"); turned on from an admin
window it uses a Task Scheduler entry that starts with admin rights, fans
included, without a UAC prompt.

## Building

Needs Rust 1.82+. Fan control comes from `fanctl/` in this repository (its
own workspace, used by path).

On Windows (MSVC toolchain):

```
cargo build --release
target\release\arksense.exe
```

Keep `WebView2Loader.dll` next to `arksense.exe` (the build puts it in the
same folder). The window itself is plain HTML/CSS/JS in
`crates/arklight-app/ui`, built into the exe; there is no npm step.

Cross-compiling from Linux, as the delivered exe was built:

```
rustup target add x86_64-pc-windows-gnu
sudo apt install mingw-w64
cargo build --release --target x86_64-pc-windows-gnu
```

Tests run anywhere: `cargo test --workspace`.

## What is untested

Everything that touches hardware was written from protocol documentation
only. In order of risk:

1. **R85 HE writes.** Every packet (lighting, keymap, macros, switch
   settings, per-key colours) is from Sharkfin's docs, and ArkSense refuses to
   write unless the keyboard identifies as board 3123 (or the R86 HE). None of
   it is confirmed on the keyboard except lighting. Things to know:
   * **Key positions are a guess.** Sharkfin itself only draws the R85 HE after
     checking it against the board. ArkSense draws a standard 75% layout with
     guessed matrix slots, but labels each key from what the keyboard reports,
     so a wrong guess shows up as a wrong label. Check the Keymap tab first.
   * **The millimetre scale is worked out** from the values the keyboard
     stores (0.1, 0.01 or 0.005 mm per step). If the Actuation numbers look
     odd on first open, don't save, and open an issue with what they show.
   * **Per-key colours** go to flash; ArkSense waits 10 s between uploads
     because fast repeats froze other boards until replugged.
   * Worst realistic case for a bad keymap or switch write: a key acting
     wrong until you put it back here or in Sharkfin's web app.
2. **Aura direct mode.** From OpenRGB's protocol notes. Runs on a Maximus XII
   Extreme; other boards are untested. Nothing is committed to flash, so a
   reboot always brings the BIOS lighting back.
3. **WLED DDP.** Standard protocol, WLED times out of realtime mode by itself.
   Untested against the ESP32 build.
4. **Music capture** (WASAPI loopback through cpal). Untested on Windows.
5. **Fans.** Same status as fanctl: compiled and unit-tested, never run on the board.
6. **The window on Windows.** Every page was rendered on Linux in demo mode
   (same Rust and same page, WebKit instead of WebView2). The Windows build
   was compiled but not opened: the custom title bar, tray icon, admin
   relaunch, Task Scheduler and single-instance parts are unrun.

7. **OpenRGB client.** Follows OpenRGB's documented network protocol. Runs
   with OpenRGB 1.1 for RAM; other device types are untested. If a device shows
   up wrong, OpenRGB's own app still works.
8. **Sensors from NVML, LibreHardwareMonitor and HWiNFO.** Parsers are
   unit-tested on sample data; none has read a live program yet. HWiNFO's
   shared memory layout is from its published description.
9. **R1 mouse.** Packets ported from a working Linux driver, unit-tested.
   On Windows, 0.4.2 sent them to the wrong HID entry ("Incorrect function");
   0.4.3 tries each of the R1's entries until one takes them. The R1 doesn't report settings back.
10. **NZXT controller.** Packets ported from nzxtcli. Runs on the 1e71:2011
    controller; other NZXT models are untested.
    If the controller never lists what is plugged in, ArkSense still drives it
    with 60 LEDs on every channel; turn off the empty channels on its device
    page and set the real LED counts.
    Windows may want the reports with or without a leading zero; ArkSense tries
    both and keeps the one that works. If the fans stay on NZXT CAM's colours,
    make sure CAM is fully closed and press Rescan. When ArkSense quits with
    "rainbow" set, the NZXT fans keep the last colour instead, because NZXT's
    built-in effects aren't ported.
11. **Installer, PawnIO install, OpenRGB download and run.** Built and
    compiled; never run on Windows. The OpenRGB checksum comes from the
    Chocolatey package for the same file; I couldn't download it myself to
    double-check.
12. **New sensors** (performance counters, MSR core temps, clocks and power,
    board voltages, AMD Overdrive 5). Compiled, never run.
13. **Button macros, alerts, overlay and profile switching.** Windows-only
    code (mouse hook, notifications, always-on-top window, process list) that
    compiles but hasn't run.

14. **Effects page, light bar speed offset, zone flash.** The effect maths is
    tested here and the page was checked in the demo; the keyboard mapping of
    the new effects and the 2-step light bar offset are untested on the R85 HE.

15. **CS2 Game mode.** The listener, the GSI parsing and the colours are
    tested here with real HTTP posts shaped like CS2's; it has never run
    against CS2 itself.

16. **Imported effects.** Tested here with a sample effect in the Linux
    build; WebView2 on Windows serves the sandboxed frame differently and
    hasn't been tried. Whether an effect keeps running smoothly while the
    window sits in the tray is also untested.

17. **Displays.** The drawing, rotation and burn-in care are unit-tested and
    the page was checked in demo mode. The WLED matrix driver hasn't run on a
    real panel. The NZXT Kraken LCD and ASUS LiveDash drivers are stubs.
18. **0.7.0 itself.** The driver move changed no packet code, but this build
    hasn't been installed on Windows yet.
19. **AULA WIN 60 HE MAX and Attack Shark X11 (0.7.3).** Both drivers are
    written from other people's MIT-licensed docs and code and have never run
    against the hardware in ArkSense. The keyboard is read before it is
    written to and the lighting is read back after each change. The mouse is
    only written to after its current settings were read and checked, so its
    sleep and click timings are kept.
20. **Update notice (0.7.3).** Unit-tested against sample GitHub answers;
    the real request runs through Windows' curl.exe.

Logs go to `%APPDATA%\ArkSense\arksense.log`; settings to `config.json` beside it.

## Layout

```
drivers/<id>/            one folder per hardware driver (see drivers/README.md)
crates/arklight-core     colours, effects, the sync line, screens, settings (no OS code)
crates/arklight-devices  the driver API, the generated driver list, keyboard ops, demo devices
crates/arklight-app      engine, fans and curves (fanctl), sensors and logging, profiles,
                         alerts, overlay, mouse buttons, music input, Tauri window
crates/arklight-app/ui   the window: index.html, styles.css, app.js, keys.js
docs/PLAN.md             feature map vs SignalRGB/Armoury Crate, architecture, next steps
fanctl/                  fan control (NCT6798D through PawnIO), CLI and tray app
installer/               MSI (wixl) and NSIS installers, PawnIO payload
```

## Contributing

Pull requests are welcome, above all new drivers. See
[CONTRIBUTING.md](CONTRIBUTING.md) and [drivers/README.md](drivers/README.md).

Licence: MIT (see LICENSE). See CREDITS.md for where the protocol facts come from.
