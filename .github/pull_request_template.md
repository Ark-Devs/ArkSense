## What this changes

<!-- One or two sentences. For a driver: which device, and what it can do. -->

## Hardware

- Device(s) and USB ids:
- Tested on real hardware? <!-- yes: say what you ran / no: say why -->

## Where the protocol facts come from

<!-- Public docs, your own USB captures, or an MIT/Apache/BSD project (credited in CREDITS.md). No GPL code. -->

## Checklist

- [ ] One driver or one fix per pull request
- [ ] New driver lives in its own folder under `drivers/` with a `driver.toml`
- [ ] `cargo test -p arklight-core -p arklight-devices -p arklight-app` passes
- [ ] `status` in `driver.toml` is honest (`working` only after a real test)
- [ ] No secrets, personal paths or personal details
