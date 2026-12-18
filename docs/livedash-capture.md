# Recording what Armoury Crate sends to a LiveDash OLED

ArkSense can only drive a LiveDash once its protocol is known. ASUS hasn't
published it, and the screens on different boards speak different versions.
If your board's LiveDash isn't listed on the Displays page, a recording of
Armoury Crate talking to it is what lets someone write the driver. This takes
about 20 minutes.

Nothing here writes to your board. You only watch what Armoury Crate does.

## 1. Find the screen's USB id

1. Open ArkSense, go to **Displays**, press **Copy ASUS USB details**.
2. Save the text. It lists every ASUS USB device with its interfaces and report
   descriptors. The LiveDash is often named "OLED", "LiveDash" or
   "AURA LED Controller", with vendor id `0b05`.

## 2. Install the tools

* **Armoury Crate** from ASUS, with the LiveDash module. Quit ArkSense while
  you record, so only Armoury Crate talks to the board.
* **Wireshark** (wireshark.org). In its installer, tick **USBPcap**. Restart
  Windows afterwards.

## 3. Record

1. Start Wireshark as administrator. Pick the **USBPcap** interface that lists
   your ASUS devices (there's usually one per USB controller; try USBPcap1
   first, and the others if nothing ASUS shows up).
2. Start the capture, then in Armoury Crate's LiveDash page do these, one at a
   time, waiting about 5 seconds between each. Write down the time of each
   step:
   * pick **Hardware monitor**, then change which reading it shows;
   * pick **Text** (or "Custom banner"), type `ABC`, apply; then type `12345`,
     apply;
   * pick **Image or animation**, upload a small all-white image, apply; then
     an all-black one, apply;
   * change **brightness** and **rotation** if your board has them;
   * turn the screen **off**, then back on.
3. Stop the capture and save it as `livedash.pcapng` (File, Save As).

## 4. Narrow it down (optional)

In Wireshark, type `usb.idVendor == 0x0b05` in the filter bar to find your
board's device address in the descriptor packets, then filter on
`usb.device_address == N` (with that number). Packets that start with `ec`
after the report header are the board's own commands; that's what the driver
needs.

## 5. Share it

Open an issue on the ArkSense repository with: your board's name, the text
from step 1, the list of steps with their times, and the `.pcapng` file
(zip it if GitHub won't take it). The recording only holds USB traffic, but
open it and check before sharing if you want to be sure.

## What a driver writer looks for

* Which interface carries the commands (HID reports, or a separate bulk
  endpoint for pictures, as on the Z690 Extreme).
* The report id (ASUS uses `0xEC` on every LiveDash documented so far) and the
  opcode after it for: mode select, text, picture data, brightness, rotation.
* The picture format: size, bits per pixel and byte order (the X299-E II uses
  128 x 32, 1 bit per pixel in 8-column pages; the Z690 Extreme takes a GIF).

The two versions already supported are described at the top of
`drivers/asus-livedash/src/mod.rs`.
