# Contributing to ArkSense

Thanks for helping. Most contributions are new hardware drivers, and those are
built so that many people can add them without stepping on each other.

## How changes get in

`main` is protected: nobody pushes to it directly. Every change, including the
maintainer's, goes in through a pull request, and only the maintainer merges.

1. **Fork** the repository on GitHub and clone your fork.
2. **Make a branch** for one change: `git checkout -b driver/acme-glow-pump`.
3. **Make the change.** For a new device, that's one new folder under
   `drivers/` (see [drivers/README.md](drivers/README.md)). Try not to touch
   other drivers' folders in the same pull request.
4. **Check it builds and passes the tests** (below).
5. **Open a pull request against `main`** and fill in the template: what
   hardware it's for, what you tested it on, and where the protocol facts came
   from.

Keep each pull request to one driver or one fix. Small ones get reviewed and
merged faster.

## Building

You need Rust (stable) and, on Windows, the WebView2 runtime (already there
on Windows 11).

```
cargo test -p arklight-core -p arklight-devices -p arklight-app
cargo run -p arklight-app -- --demo
```

`--demo` uses pretend devices, so you can work on the app without hardware.
Fan control lives in `fanctl/` (its own workspace: `cd fanctl && cargo test`).

Release builds for Windows are cross-compiled from Linux with the
`x86_64-pc-windows-gnu` target and mingw-w64; the MSI is made by
`installer/msi/make_msi.py` (needs `wixl` from msitools).

## Rules for code

* **Licence:** ArkSense is MIT. Only add code you wrote, or code under MIT,
  Apache-2.0 or BSD with credit in `CREDITS.md`. Don't copy from GPL projects
  (OpenRGB, liquidctl, Sharkfin). Protocol facts are fine; code isn't.
* **Be honest about testing.** A driver is "working" only after it has run on
  the real device. Say what you couldn't test in the pull request.
* **Hardware safety first.** Never write to a device you haven't identified.
  Don't write to firmware, SPD or flash areas. Fans fall back to the BIOS when
  something goes wrong, never to off.
* **No secrets or personal details** in code, screenshots or logs.

## Reporting a bug

Open an issue with your ArkSense version, the hardware, what you expected and
what happened. The log is in `%APPDATA%\ArkSense\logs`.
