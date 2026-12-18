// HID usage names, browser key codes and the keymap picker's groups.
"use strict";

const USAGE = {};
const CODE_TO_USAGE = {};
function def(usage, label, code, group) {
  USAGE[usage] = { label, group };
  if (code) CODE_TO_USAGE[code] = usage;
}
"ABCDEFGHIJKLMNOPQRSTUVWXYZ".split("").forEach((c, i) => def(0x04 + i, c, "Key" + c, "Letters"));
"1234567890".split("").forEach((c, i) => def(0x1e + i, c, "Digit" + c, "Numbers"));
[
  [0x28, "Enter", "Enter", "Editing"], [0x29, "Esc", "Escape", "Editing"], [0x2a, "Backspace", "Backspace", "Editing"],
  [0x2b, "Tab", "Tab", "Editing"], [0x2c, "Space", "Space", "Editing"], [0x2d, "-", "Minus", "Symbols"],
  [0x2e, "=", "Equal", "Symbols"], [0x2f, "[", "BracketLeft", "Symbols"], [0x30, "]", "BracketRight", "Symbols"],
  [0x31, "\\", "Backslash", "Symbols"], [0x33, ";", "Semicolon", "Symbols"], [0x34, "'", "Quote", "Symbols"],
  [0x35, "`", "Backquote", "Symbols"], [0x36, ",", "Comma", "Symbols"], [0x37, ".", "Period", "Symbols"],
  [0x38, "/", "Slash", "Symbols"], [0x39, "Caps", "CapsLock", "Editing"],
  [0x46, "PrtSc", "PrintScreen", "Navigation"], [0x47, "ScrLk", "ScrollLock", "Navigation"], [0x48, "Pause", "Pause", "Navigation"],
  [0x49, "Ins", "Insert", "Navigation"], [0x4a, "Home", "Home", "Navigation"], [0x4b, "PgUp", "PageUp", "Navigation"],
  [0x4c, "Del", "Delete", "Navigation"], [0x4d, "End", "End", "Navigation"], [0x4e, "PgDn", "PageDown", "Navigation"],
  [0x4f, "→", "ArrowRight", "Navigation"], [0x50, "←", "ArrowLeft", "Navigation"], [0x51, "↓", "ArrowDown", "Navigation"],
  [0x52, "↑", "ArrowUp", "Navigation"], [0x65, "Menu", "ContextMenu", "Navigation"],
  [0xe0, "Ctrl", "ControlLeft", "Modifiers"], [0xe1, "Shift", "ShiftLeft", "Modifiers"], [0xe2, "Alt", "AltLeft", "Modifiers"],
  [0xe3, "Win", "MetaLeft", "Modifiers"], [0xe4, "R Ctrl", "ControlRight", "Modifiers"], [0xe5, "R Shift", "ShiftRight", "Modifiers"],
  [0xe6, "R Alt", "AltRight", "Modifiers"], [0xe7, "R Win", "MetaRight", "Modifiers"],
].forEach((a) => def(...a));
for (let i = 1; i <= 12; i++) def(0x39 + i, "F" + i, "F" + i, "Function");
for (let i = 13; i <= 24; i++) def(0x68 + i - 13, "F" + i, "F" + i, "Function");

const CONSUMER = {
  0xe9: "Vol +", 0xea: "Vol −", 0xe2: "Mute", 0xcd: "Play", 0xb5: "Next", 0xb6: "Prev", 0xb7: "Stop",
  0x6f: "Bright +", 0x70: "Bright −", 0x192: "Calc", 0x18a: "Mail", 0x223: "Browser",
};

/** Label for a 4-byte keymap entry. */
function entryLabel(e) {
  if (!e) return "";
  const [t, a, b, c] = e;
  if (t === 0 && a === 0 && b === 0 && c === 0) return "—";
  if (t === 0) {
    const u = USAGE[b];
    return u ? u.label : "0x" + b.toString(16);
  }
  if (t === 3) return CONSUMER[b | (c << 8)] || "Media";
  if (t === 9) return "M" + (b + 1);
  if (t === 10 && a === 1) return "Fn";
  if (t === 1) return "Mouse";
  return "Special";
}

function entryEq(a, b) {
  return a && b && a[0] === b[0] && a[1] === b[1] && a[2] === b[2] && a[3] === b[3];
}

/** What the picker offers, grouped. Each item: [label, entry]. */
function pickerGroups() {
  const groups = {};
  const add = (g, label, entry) => (groups[g] = groups[g] || []).push([label, entry]);
  Object.keys(USAGE).map(Number).sort((a, b) => a - b).forEach((u) => add(USAGE[u].group, USAGE[u].label, [0, 0, u, 0]));
  Object.entries(CONSUMER).forEach(([k, v]) => add("Media", v, [3, 0, Number(k) & 0xff, Number(k) >> 8]));
  add("Special", "Fn", [10, 1, 0, 0]);
  add("Special", "Disabled", [0, 0, 0, 0]);
  return groups;
}

/** The default label for a layout key's usage (0xF0 stands for Fn). */
function usageLabel(u) {
  if (u === 0xf0) return "Fn";
  return USAGE[u] ? USAGE[u].label : "";
}

window.KEYS = { USAGE, CODE_TO_USAGE, CONSUMER, entryLabel, entryEq, pickerGroups, usageLabel };
