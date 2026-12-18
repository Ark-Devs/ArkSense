Signed PawnIO modules LpcIO.bin, IntelMSR.bin and the Smbus*.bin files from the official
PawnIO.Modules release 0.2.11 (https://github.com/namazso/PawnIO.Modules/releases/tag/0.2.11),
unmodified. They are licensed under the GNU LGPL 2.1 (COPYING in this folder);
their source is at https://github.com/namazso/PawnIO.Modules.
ArkSense loads LpcIO.bin for the fan and sensor chip and IntelMSR.bin for CPU
temperatures, clocks and power. The Smbus*.bin files are copied into the
built-in OpenRGB's folder if its own copy lacks them: OpenRGB reads RAM
lighting over SMBus with them.
