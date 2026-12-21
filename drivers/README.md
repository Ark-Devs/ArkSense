# Drivers

Every piece of hardware ArkSense talks to has its own folder here. To add
support for a device, add one folder. You don't need to edit anything else:
the build finds the folder, checks it, and builds it in.

```
drivers/
  my-device/
    driver.toml      what the driver is, what it owns
    src/mod.rs       the code (more files next to it are fine: `mod protocol;`)
```

## What's here

| Folder | Provides | Status |
|---|---|---|
| `asus-aura-usb` | lights: ROG motherboard LEDs and ARGB headers | working |
| `royuan-keyboard` | lights, keyboard page: Attack Shark R85 HE | working |
| `nzxt-rgb-controller` | lights: NZXT RGB & Fan Controller, HUE 2, Smart Device V2 | working |
| `openrgb` | lights: everything OpenRGB knows (RAM, GPUs) | working |
| `wled` | lights: WLED controllers on the network | untested |
| `attack-shark-r1` | mouse page: Attack Shark R1 | untested |
| `attack-shark-x11` | lights: Attack Shark X11 mouse light, cable only | untested |
| `aula-win60he` | lights: AULA WIN 60 HE MAX keyboard, cable only | untested |
| `wled-matrix` | display: a WLED LED matrix as a screen | untested |
| `virtual-screen` | display: a test screen that only exists in the window | working |
| `nzxt-kraken-lcd` | display: NZXT Kraken pump LCD | **stub** |
| `asus-livedash` | display: ASUS ROG LiveDash OLED (Strix X299-E Gaming II, Maximus Z690 Extreme) | untested |

"Working" means it has run on real hardware (`tested_on` in its `driver.toml`
says which). "Untested" means it was written from a public protocol but nobody
has tried it on the device yet. A "stub" only notices the device; its
`stub_reason` says what's missing. Picking up a stub is a great first
contribution.

## Rules that keep drivers from clashing

The build stops with a clear message if any of these are broken:

1. **The folder name is the id.** Ids use `a-z`, `0-9` and single dashes,
   start with a letter, and are at most 48 characters. Two folders can't have
   the same name, so two drivers can't have the same id.
2. **Every device key starts with your `key_prefix` and a colon**, for example
   `aura:0b05:18f3`. Settings for zones and screens are stored under those keys,
   so a unique prefix means your settings never land on someone else's
   device. Prefixes must be unique (the default is the id). A device whose key
   doesn't start with its driver's prefix is left out at run time.
3. **A USB `vendor:product` id belongs to one driver.** List the ids you open in
   `usb`. Two drivers can't claim the same one, so two drivers never write to
   the same device at once.
4. **Your settings are yours.** Whatever you keep in the settings file lives
   under `drivers."<your-id>"` and is handed to your driver as
   `ctx.settings`. Drivers never see each other's settings.
5. Module names come from the id (`my-device` becomes `my_device`), so they
   can't clash either.

## driver.toml

```toml
id = "my-device"                 # same as the folder name
name = "Acme Glow Pump"          # shown in the app
description = "One line on what it does."
authors = ["your-github-name"]
status = "untested"              # working, untested, experimental or stub
tested_on = ""                   # for "working": what hardware it ran on
stub_reason = ""                 # for "stub": what's missing
provides = ["display"]           # lights, display, keyboard, mouse, fans
key_prefix = "acmepump"          # optional, defaults to the id
priority = 100                   # optional, lower runs first
usb = ["1234:abcd"]              # optional, the USB ids this driver opens

[screen]                         # optional, for displays with a fixed size
width = 240
height = 240
round = true
```

## src/mod.rs

Your module must have a `hooks()` function. Fill in what you support:

```rust
use crate::driver::{DisplayDevice, DisplayInfo, Hooks, Probe, ProbeCtx, Status};
use arklight_core::display::Frame;

pub fn hooks() -> Hooks {
    Hooks { displays: Some(probe), ..Default::default() }
}

fn probe(ctx: &ProbeCtx) -> Probe<Box<dyn DisplayDevice>> {
    let mut p: Probe<Box<dyn DisplayDevice>> = Probe::default();
    let Some(api) = ctx.hid else { return p };      // the USB HID device list
    for d in api.device_list().filter(|d| d.vendor_id() == 0x1234) {
        // open it, check it, then:
        // p.found.push(Box::new(MyScreen { ... }));
        // or explain a problem in plain words:
        // p.notes.push("Found the pump, but ...".into());
    }
    p
}
```

* **Lights:** implement `crate::LightDevice` (see `asus-aura-usb` for a
  streamed device and `royuan-keyboard` for one that runs its own effects)
  and return it from a `lights` hook. Zones you report join the sync line.
* **Displays:** implement `crate::driver::DisplayDevice`. You only have to
  show a `Frame` of `width x height` RGB pixels. ArkSense draws the content
  (clock, sensors, text, the lighting scene), handles rotation, brightness
  and burn-in care, and gives every screen the same Displays page. Look at
  `virtual-screen` (the smallest one) and `wled-matrix` (a real one).
* Mark OLED panels with `oled: true` in `DisplayInfo`: they start with
  burn-in care turned on.
* `release()` is called on exit. Hand the device back to its own firmware if
  it can do that.

The engine calls `push` (displays) about ten times a second, or less if you
set `max_fps` lower. Unchanged pictures are sent once a second.

## Protocols and licences

ArkSense is MIT licensed, so everything in a driver must be MIT-compatible:

* Write from public documentation, from your own USB captures (Wireshark with
  USBPcap on Windows), or port from MIT / Apache / BSD code with credit in
  `CREDITS.md` and the licence file in `third-party/` where it asks for one.
* **Don't copy code from GPL projects** (OpenRGB, liquidctl, Sharkfin,
  OpenMouse). Facts about the protocol (which byte means what) are fine to
  use; their code isn't.
* Say where your protocol facts came from at the top of `mod.rs`.

## Testing

* `cargo test -p arklight-devices` runs every driver's unit tests. Test your
  packet building against bytes you captured.
* `arksense --demo` runs without touching hardware. Turn on the test screen on
  the Displays page to see the screen pipeline without a device.
* Before you mark a driver "working", run it on the real hardware and fill in
  `tested_on`. If you can't, leave it "untested": that's honest, and someone
  with the device can confirm it later.

Then open a pull request: see [CONTRIBUTING.md](../CONTRIBUTING.md).
