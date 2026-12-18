# fanctl: fan and pump control in Rust for the ROG Maximus XII Extreme

A small Windows app that runs your own temperature-based fan curves on the
ASUS ROG Maximus XII Extreme (Z490, i9-10900K), so you don't need Armoury
Crate / Fan Xpert.

* `fanctl.exe`: command line (detect, monitor, identify, set, run, restore).
* `fanctl-tray.exe`: runs your curves in the background with a tray icon.

> **Status: untested on real hardware.** It was written and compiled without
> access to the board. The register map comes from public open-source drivers,
> and the logic is unit-tested against a simulated chip, but nobody has run it on
> a Maximus XII Extreme yet. Follow the safe testing steps below, in order.

---

## What it can and can't control

| Header group | Chip | fanctl |
|---|---|---|
| 7 main channels (CPU fan, chassis fans, AIO pump, …) | Nuvoton **NCT6798D** Super I/O | **Yes**: read temps/RPM, set duty, run curves |
| Fan Extension Card II (via the NODE header) | Its own microcontroller, ASUS-only protocol | **No.** There is no public documentation or open-source driver for it. |
| Headers wired to the ASUS embedded controller (on related boards: CPU_OPT, W_PUMP+, flow/water sensors) | ASUS EC | **No.** This board isn't in the open-source EC sensor lists, and nobody has published how to control fans through it. |

Which physical header sits on which NCT6798D channel isn't published for the
Extreme. `fanctl identify` finds out (see below). On the closely related
Maximus XII Formula, LibreHardwareMonitor lists the order as:
CHA_FAN1, CPU_FAN, CHA_FAN2, CHA_FAN3, CHA_FAN4, W_PUMP, AIO_PUMP. Treat that as
a guess for the Extreme.

**Your radiator fans are on the Fan Extension Card II, so fanctl can't drive
them.** Two ways around it:

1. Set their curve in the BIOS: Monitor → Q-Fan Configuration. If it
   lists the extension card's EXT_FAN headers, the BIOS controls them with no
   software running.
2. Move the radiator fans to a board header (CPU_FAN, CPU_OPT or a CHA_FAN, with a
   PWM splitter if needed). Then fanctl can drive them from CPU temperature.

## How it works (and what it does to your PC)

* **Driver: PawnIO** (<https://pawnio.eu>). A signed, maintained kernel driver
  that only runs small signed modules. We use two official modules:
  * `LpcIO.bin`: talks to the Super I/O chip, and only to that chip's own ports.
  * `IntelMSR.bin`: we only read two CPU registers for the package temperature.

  This is what LibreHardwareMonitor and FanControl moved to.
* **Not WinRing0.** The old WinRing0 driver used by many fan tools is on
  Microsoft's vulnerable driver blocklist and Defender flags it, because any
  program can use it to read and write any hardware port. fanctl doesn't use it.
* Before every chip access fanctl takes the shared `Global\Access_ISABUS.HTP.Method`
  mutex, like HWiNFO, AIDA64 and LibreHardwareMonitor do. So running HWiNFO at the
  same time is fine.
* To control a channel, fanctl switches it from the BIOS's Smart Fan mode to
  manual (bits 7:4 of its fan-mode register) and writes a duty. It saves the
  original register values first, to `C:\ProgramData\fanctl\saved-state.json`.
* It never changes DC/PWM mode, the BIOS's own curve points, or anything else.
* No ASUS code was decompiled or copied. Register addresses come from the Linux
  `nct6775` driver and LibreHardwareMonitor.

## Safety rules built in

* **Back to BIOS on exit.** Exit, Ctrl+C, closing the window, log-off, shutdown
  and crashes all put every touched channel back to its BIOS settings.
* **Crash recovery.** If the process is killed outright, the saved settings stay
  on disk. The next start (or `fanctl restore`) puts them back. A reboot always
  resets everything to your BIOS settings too.
* **Pump floor.** A channel with `kind = "pump"` never goes below 50%, whatever
  the config says (default minimum 70%). Keep the AIO pump at a fixed 100%.
* **Fan floor.** Fans never go below 20% unless you set `allow_stop = true`.
* **Critical temperature.** If any curve sensor reaches `critical_temp_c`
  (default 88 °C), every controlled channel goes to 100%.
* **Lost sensor.** If a curve can't read its sensors for 3 polls, that channel
  goes to 100%.
* **Lost chip.** If the chip can't be read 3 times in a row, fans go back to the
  BIOS and fanctl stops.
* **Sleep/resume.** If the chip gets reset (or other software takes a channel
  back), fanctl takes it again and warns you if something keeps fighting it.
* **No writes until you say so.** `run` only simulates until you set
  `channels_checked = true` in the config.
* **Monitor-only on other chips.** On anything other than an NCT6798D, it reads
  but won't write.

**Known limits.**

* If the process is killed hard, fans stay at the last duty until the next
  start, `fanctl restore` or a reboot. The chip has no watchdog.
* ASUS firmware can also talk to this chip. Like every Windows fan tool, fanctl
  can't fully coordinate with the firmware. HWiNFO, LibreHardwareMonitor and
  FanControl work this way on ASUS boards, but a rare garbled read is possible.
  Each write is read back and retried once.
* Armoury Crate / AI Suite will fight fanctl for control. Uninstall them, or at
  least stop their fan services.

## What you need to install

1. **PawnIO.** Get the installer from <https://pawnio.eu> (official site;
   source at github.com/namazso/PawnIO.Setup). Install, and reboot if asked.
2. **PawnIO modules.** From the official release page,
   <https://github.com/namazso/PawnIO.Modules/releases>, download the signed
   modules and put **`LpcIO.bin`** and **`IntelMSR.bin`** in a `modules` folder
   next to `fanctl.exe`. (Without IntelMSR.bin you just don't get the
   `cpu_package` sensor; the board's CPU sensor still works.)
3. **Administrator rights.** PawnIO only talks to admin processes. Run
   `fanctl.exe` from an admin terminal. `fanctl-tray.exe` asks for admin itself.

One note if you play games with strict anti-cheat: some (FACEIT was reported)
have blocked PawnIO's driver signer. If a game complains, stop fanctl, or
uninstall PawnIO while playing that game.

## Safe testing, step by step

Do these in order, with HWiNFO open on the side to compare readings.

```text
:: Admin terminal, in the folder with fanctl.exe
fanctl detect            :: read-only: should say "Nuvoton NCT6798D hardware monitor at 0x290" or similar
fanctl monitor           :: read-only: temps, RPM, duty for channels 1-7. Compare with HWiNFO.
```

If `detect` fails or `monitor` shows nonsense, stop and send the output.

```text
fanctl identify          :: each channel goes to 50% then 100% for 6 s, then back to BIOS
fanctl identify --channel 2 --seconds 10    :: one channel, longer
```

Write down which header each channel is, then:

```text
fanctl init-config       :: creates C:\ProgramData\fanctl\fanctl.toml
notepad C:\ProgramData\fanctl\fanctl.toml
```

* Fix each `index` and `name`.
* Set the pump channel to `kind = "pump"`, `mode = "fixed"`, `fixed_duty = 100`.
* Pick sensors from the names `fanctl monitor` prints. `cpu_package` is the
  CPU's own reading and the best choice for CPU and radiator fans.

```text
fanctl run --dry-run     :: shows what it would set, writes nothing
```

When that looks right, set `channels_checked = true`, then:

```text
fanctl run               :: real control. Ctrl+C hands everything back to the BIOS.
```

Watch it for 10 minutes. Then run a CPU stress test (Cinebench or OCCT) and
check that the fans speed up and temperatures stay sane. Then try Ctrl+C and
check in HWiNFO that the fans go back to their BIOS behaviour.

If anything looks wrong: press Ctrl+C, or run `fanctl restore`, or reboot.

## Everyday use: the tray app

Run `fanctl-tray.exe`. It uses `C:\ProgramData\fanctl\fanctl.toml`. Its menu
has: live status (click for details), Pause (hands fans to the BIOS), Reload
config, Open config folder, and Exit (hands fans back to the BIOS). Log:
`C:\ProgramData\fanctl\fanctl.log`.

**Start at log-on.** Apps that need admin can't start from the Startup folder
without a prompt. Right-click `install-autostart.cmd` → Run as administrator.
It creates a Task Scheduler task that starts the tray app at log-on with
highest privileges. `remove-autostart.cmd` removes it.

## Config reference

See `fanctl.example.toml`. Per channel:

| key | meaning |
|---|---|
| `index` | NCT6798D channel 1–7 |
| `name` | your label |
| `kind` | `"fan"` or `"pump"` |
| `mode` | `"bios"` (don't touch), `"fixed"`, or `"curve"` |
| `sensors` | sensor names; the hottest one drives the curve |
| `curve` | `[[temp, duty], ...]`, 2–16 points, temperatures rising, duty never falling |
| `fixed_duty` | for `mode = "fixed"` |
| `min_duty` | floor (fans: default 25, never below 20; pumps: default 70, never below 50) |
| `hysteresis_c` | only slow down after the temperature drops this much (default 3) |
| `max_step_up` / `max_step_down` | largest change per poll in % (default 15 / 3) |
| `allow_stop` | let a fan go below 20% |

Global: `channels_checked`, `poll_interval_ms` (default 1000),
`critical_temp_c` (default 88 in the example), `sensor_fail_ticks` (default 3).

## Building from source

Windows (MSVC toolchain):

```text
cargo build --release
```

Cross-compiling from Linux (this is how the included .exe files were built):

```text
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64
cargo build --release --target x86_64-pc-windows-gnu
```

Tests run anywhere: `cargo test --workspace`. Try the CLI without the board:
`fanctl --mock monitor --once`.

## Layout

```text
crates/fanctl-core   curve engine, config, safety rules, saved-state file, mock chip (no OS code)
crates/fanctl-hw     Windows layer: PawnIO client, ISA mutex, Super I/O detection,
                     NCT6798D driver, CPU temperature, session (restore on exit), control loop
crates/fanctl-cli    fanctl.exe
crates/fanctl-tray   fanctl-tray.exe
```

## Sources

* Linux kernel `drivers/hwmon/nct6775-core.c` and `nct6775-platform.c`
  (register map, chip IDs, I/O access).
* Linux kernel `drivers/hwmon/asus-ec-sensors.c` (the Maximus XII Extreme isn't
  in its EC board list).
* LibreHardwareMonitor (NCT6798D channel layout, Maximus XII Formula header
  names, PawnIO client protocol).
* PawnIO.Modules `LpcIO.p` and `IntelMSR.p` (which ports and MSRs the modules
  allow).
