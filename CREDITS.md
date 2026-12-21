# Credits

ArkSense's device drivers are independent implementations written from
public protocol documentation, except the R1 mouse and NZXT packets, ported
from MIT and MIT-or-Apache projects (below). ArkSense itself is MIT licensed.

* **Sharkfin** by JR Lanteigne, <https://github.com/dniminenn/sharkfin>
  (GPL-3.0-or-later). The ROYUAN keyboard protocol (`docs/PROTOCOL.md`) and
  board list (`docs/BOARDS.md`): R85 HE ids, the gen2 command family, the
  LEDPARAM / SLEDPARAM layouts, checksums, LED flags, write pacing, and the
  warning that per-key uploads stall the endpoint. 
* **OpenRGB**, <https://gitlab.com/CalcProgrammer1/OpenRGB> (GPL-2.0). The ASUS
  Aura USB controller protocol: USB ids, config table offsets, effect and
  direct-mode packets, and the AULA3-AR32 channel numbering quirk.
* **WLED**, <https://kno.wled.ge>: the JSON API and realtime DDP input.
* **OpenRGB's SDK network protocol** (OpenRGB is GPL-2.0): ArkSense is a client
  of the documented protocol; no OpenRGB code is included.
* **LibreHardwareMonitor**, <https://github.com/LibreHardwareMonitor/LibreHardwareMonitor>
  (MPL-2.0): ArkSense reads the JSON its own web server publishes.
* **HWiNFO**, <https://www.hwinfo.com>: ArkSense reads the shared memory block
  HWiNFO publishes when you turn that on.
* **NVIDIA NVML**: loaded from the installed driver at run time.
* **attack-shark-r1** by jlucaso1, <https://github.com/jlucaso1/attack-shark-r1>
  (MIT OR Apache-2.0; ArkSense uses it under MIT): the R1 mouse's DPI table,
  report layouts and checksums are ported from it.
* **nzxtcli** 0.1.1, <https://docs.rs/crate/nzxtcli/0.1.1> (MIT): the NZXT
  controller driver is ported from it: product ids, the accessory table, the
  channel query and the direct colour and apply packets. Its id for the
  H9 Elite's controller matches what LibreHardwareMonitor issue #1305
  reports (1e71:2011). Its MIT notice is in
  `third-party/nzxtcli-LICENSE-MIT.txt`.
* **sharkctl** by Xer0bit, <https://github.com/Xer0bit/sharkctl> (MIT): notes on
  Attack Shark mouse report sizes, used to cross-check.
* **OpenMouse**, <https://github.com/OpenMouse-Project/openmouse> (AGPL-3.0):
  looked at, nothing used; it didn't list the R1, and AGPL code can't go into an
  MIT app.
* **fanctl** (part of this repository, in `fanctl/`, MIT): all fan control.
  Its register map credits the Linux `nct6775` driver and LibreHardwareMonitor.
* **PawnIO** by namazso, <https://pawnio.eu> (GPL-2.0-or-later with an
  exception for programs that use it only through its device interface, as
  ArkSense does): the signed driver for fans and sensors. The installer ships
  the unmodified PawnIO 2.1.0 setup, taken from LibreHardwareMonitor's
  repository, with its licence and a source link (`redist\README.txt`).
* **PawnIO.Modules** 0.2.11 (LGPL-2.1): the signed `LpcIO.bin` and
  `IntelMSR.bin`, unmodified, with their licence (`modules\README.txt`).
* **OpenRGB** 1.1, <https://codeberg.org/OpenRGB/OpenRGB> (GPL-2.0): not
  bundled. ArkSense downloads the official Windows build, checks its SHA-256
  (from the Chocolatey openrgb.portable 1.1.0 package) and runs it as a separate
  program it talks to over OpenRGB's network protocol.
* **LibreHardwareMonitor** board table (MPL-2.0): the NCT6798D voltage
  register list (0x480 to 0x48E, 8 mV steps) and the ROG Maximus XII Formula's
  voltage names and divider factors, used as facts.
* **openlivedash** by a13ssandr0, <https://github.com/a13ssandr0/openlivedash>
  (no licence given, so no code used): the ROG Strix X299-E Gaming II LiveDash
  protocol facts from its `PROTOCOL.md` (report 0xEC, opcodes 51 and 60, the
  128 x 32 page layout).
* **Polylux** by vladulus, <https://github.com/vladulus/polylux> (MIT): the
  ROG Maximus Z690 Extreme LiveDash text commands (`EC 51 09`, `EC 53`).
* **aula-win60he-tool** by PrimeBuild-pc,
  <https://github.com/PrimeBuild-pc/aula-win60he-tool> (MIT), and the
  `@sparklinkplayjoy/sdk-keyboard` package it uses (MIT): the AULA WIN 60 HE
  MAX USB ids, the KB2 packet frame and checksum, the SYNC packet and the
  lighting command layout, used as facts. No code copied.
* **attack-shark-x11-driver** by HarukaYamamoto0,
  <https://github.com/HarukaYamamoto0/attack-shark-x11-driver> (MIT): the
  Attack Shark X11's USB ids, interfaces, the user preferences report (0x05)
  and the read handshake (0xA0), from its docs. No code copied.
* **NSIS**, <https://nsis.sourceforge.io> (zlib licence): the installer.

A note on licences: protocol facts (which byte means what) aren't covered by
the GPL, which is why ArkSense can be MIT. If you ever copy actual
code from Sharkfin or OpenRGB, the result has to be GPL-compatible.

* **Tauri**, <https://tauri.app> (MIT/Apache-2.0): the window, using Windows' WebView2,
  plus its notification and global-shortcut plugins (MIT/Apache-2.0).
* **Sora** (The Sora Project Authors) and **Space Mono** (The Space Mono Project
  Authors), both SIL Open Font License 1.1, licences in `crates/arklight-app/ui/fonts`.
  The same type as the Ark-Devs site.

- **msitools / wixl** (LGPL-2.1+), used only to build the MSI; nothing of it ships. The MSI's dialogs come from wixl's copy of the WiX UI (Microsoft Reciprocal License).
