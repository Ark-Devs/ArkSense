// ArkSense window. Plain JS, no build step: Rust does the work, this draws it.
"use strict";

const T = window.__TAURI__;
const invoke = (cmd, args) => (T ? T.core.invoke(cmd, args) : Promise.reject("no backend"));
const appWin = T ? T.window.getCurrentWindow() : null;
const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const hex = (c) => "#" + [c.r, c.g, c.b].map((x) => x.toString(16).padStart(2, "0")).join("");
const fromHex = (h) => ({ r: parseInt(h.slice(1, 3), 16), g: parseInt(h.slice(3, 5), 16), b: parseInt(h.slice(5, 7), 16) });

// ------------------------------------------------------------------ icons
const I = {
  home: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"/></svg>',
  scene: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/></svg>',
  keyboard: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><rect x="2" y="5" width="20" height="14" rx="3"/><path d="M6 9h.01M10 9h.01M14 9h.01M18 9h.01M6 12.5h.01M10 12.5h.01M14 12.5h.01M18 12.5h.01M8 16h8"/></svg>',
  board: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><rect x="3" y="3" width="18" height="18" rx="2.5"/><rect x="7" y="7" width="6" height="6" rx="1"/><path d="M16 7v.01M16 10v.01M7 16h10"/></svg>',
  fan: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="1.6"/><path d="M12 10.4C12 6 13 3 15.5 3c2 0 2.6 2.4 1 4.2-1.3 1.5-3.2 2.6-4.5 3.2M13.6 12c4.4 0 7.4 1 7.4 3.5 0 2-2.4 2.6-4.2 1-1.5-1.3-2.6-3.2-3.2-4.5M12 13.6c0 4.4-1 7.4-3.5 7.4-2 0-2.6-2.4-1-4.2 1.3-1.5 3.2-2.6 4.5-3.2M10.4 12C6 12 3 11 3 8.5c0-2 2.4-2.6 4.2-1 1.5 1.3 2.6 3.2 3.2 4.5"/></svg>',
  wifi: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M2 8.8a15 15 0 0 1 20 0M5 12.2a10.5 10.5 0 0 1 14 0M8.5 15.6a5.5 5.5 0 0 1 7 0M12 19h.01"/></svg>',
  gear: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/></svg>',
  thermo: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M14 14.8V5a2 2 0 1 0-4 0v9.8a4 4 0 1 0 4 0z"/></svg>',
  bolt: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M13 2 4 14h7l-1 8 9-12h-7z"/></svg>',
  refresh: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M21 12a9 9 0 1 1-2.6-6.4M21 3v6h-6"/></svg>',
  chip: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/></svg>',
  mouse: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 7v4"/></svg>',
  layers: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="m12 3 9 5-9 5-9-5z"/><path d="m3 13 9 5 9-5"/></svg>',
  pulse: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12h4l3-8 4 16 3-8h4"/></svg>',
  target: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3"/><path d="M12 2v4M12 18v4M2 12h4M18 12h4"/></svg>',
  sparkle: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M12 3c.6 4.2 2.8 6.4 7 7-4.2.6-6.4 2.8-7 7-.6-4.2-2.8-6.4-7-7 4.2-.6 6.4-2.8 7-7z"/><path d="M19 15c.3 1.6 1.1 2.4 2.7 2.7-1.6.3-2.4 1.1-2.7 2.7-.3-1.6-1.1-2.4-2.7-2.7 1.6-.3 2.4-1.1 2.7-2.7z"/></svg>',
  screen: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/></svg>',
  save: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5"/></svg>',
};
const devIcon = (kind) => ({ Keyboard: I.keyboard, Motherboard: I.board, Network: I.wifi, OpenRgb: I.chip, Nzxt: I.fan, Mouse: I.mouse })[kind] || I.bolt;
const devSub = (kind) => ({ Keyboard: "Keyboard", Network: "WLED, network", OpenRgb: "Through OpenRGB", Nzxt: "NZXT fans", Motherboard: "Motherboard", Mouse: "Mouse light" })[kind] || "";

// ------------------------------------------------------------------ effects (mirrors arklight-core)
// The effect library. `c` lists the settings an effect uses; `def` is how it
// looks the first time you pick it; `lab` renames a setting for that effect.
const FX = [
  { k: "static", n: "Static", d: "One solid colour", cat: "basic", c: ["color"], def: { color: "#6c5cff" } },
  { k: "breathing", n: "Breathing", d: "A slow fade in and out", cat: "basic", c: ["color", "speed"], def: { color: "#00d1ff", speed: 0.4 } },
  { k: "spectrum", n: "Spectrum", d: "Every light cycles the colour wheel together", cat: "basic", c: ["speed"] },
  { k: "rainbow_wave", n: "Rainbow wave", d: "A rainbow flowing across the whole PC", cat: "basic", c: ["speed", "size"] },
  { k: "gradient", n: "Gradient flow", d: "Your two colours sliding across the PC", cat: "basic", c: ["color", "color2", "speed", "size"], def: { color: "#6c5cff", color2: "#00e0c0" }, lab: { color2: "Second colour" } },
  { k: "aurora", n: "Aurora", d: "Slow drifting curtains of two colours", cat: "calm", c: ["color", "color2", "speed", "size"], def: { color: "#00ff9c", color2: "#7a3cff", speed: 0.35 }, lab: { color: "First colour", color2: "Second colour", size: "Detail" } },
  { k: "ocean", n: "Ocean", d: "Rolling waves of blue and teal", cat: "calm", c: ["color", "color2", "speed", "size"], def: { color: "#0050ff", color2: "#00e0c8", speed: 0.35 }, lab: { color: "Deep water", color2: "Shallow water" } },
  { k: "candle", n: "Candle", d: "Warm, gentle candle flicker", cat: "calm", c: ["color", "color2", "speed"], def: { color: "#ff6a00", color2: "#ffb347", speed: 0.4 }, lab: { color: "Flame", color2: "Glow" } },
  { k: "twinkle", n: "Starfield", d: "Stars blinking over a dark sky", cat: "calm", c: ["rainbow", "color", "color2", "speed", "size", "density"], def: { color: "#e8eeff", color2: "#1a2bff", speed: 0.4, density: 0.4 }, lab: { color: "Stars", color2: "Sky", density: "How many stars", size: "Detail" } },
  { k: "matrix", n: "Matrix rain", d: "Green code trickling down every light", cat: "lively", c: ["color", "speed", "size", "density"], def: { color: "#00ff41" }, lab: { density: "Rain", size: "Detail" } },
  { k: "fire", n: "Fire", d: "Flickering flames from deep red to yellow", cat: "lively", c: ["color", "color2", "speed", "size"], def: { color: "#ff2000", color2: "#ffb000", speed: 0.55 }, lab: { color: "Flame", color2: "Tips", size: "Detail" } },
  { k: "meteor", n: "Meteor", d: "A bright streak with a sparkling tail", cat: "lively", c: ["rainbow", "color", "speed", "density"], def: { color: "#00d1ff", density: 0.4 }, lab: { density: "Tail length" } },
  { k: "ripple", n: "Ripple", d: "Rings that spread out from random spots", cat: "lively", c: ["rainbow", "color", "speed", "density"], def: { color: "#7c6cff", rainbow: true }, lab: { density: "Ring width" } },
  { k: "scanner", n: "Scanner", d: "A light sweeping back and forth", cat: "lively", c: ["color", "speed", "density"], def: { color: "#ff1a1a", density: 0.3 }, lab: { density: "Width" } },
  { k: "heartbeat", n: "Heartbeat", d: "A double pulse from the middle out", cat: "lively", c: ["color", "speed"], def: { color: "#ff1744", speed: 0.3 }, lab: { speed: "Heart rate" } },
  { k: "audio_pulse", n: "Music", d: "Pulses with whatever is playing", cat: "music", c: ["color", "audio"], def: { color: "#7c6cff" } },
  { k: "music_rainbow", n: "Music rainbow", d: "A rainbow bar that grows with the volume", cat: "music", c: ["size", "audio"] },
  { k: "beat_flash", n: "Beat flash", d: "The whole PC flashes on every kick drum", cat: "music", c: ["rainbow", "color", "audio"], def: { color: "#ff2d55", rainbow: true } },
  { k: "temperature", n: "CPU temperature", d: "Cool when idle, hot under load", cat: "reactive", c: ["color", "color2", "temp"], def: { color: "#00d1ff", color2: "#ff2d55" }, lab: { color: "Cool colour", color2: "Hot colour" } },
  { k: "off", n: "Off", d: "Every light dark", cat: "basic", c: [] },
];
const FX_CATS = [["all", "All"], ["fav", "Starred"], ["basic", "Basic"], ["calm", "Calm"], ["lively", "Lively"], ["music", "Music"], ["reactive", "Reacts to the PC"], ["imported", "Imported"]];
const catName = (c) => (FX_CATS.find((x) => x[0] === c) || ["", ""])[1];
// Imported effect files, shown like the built-in ones.
function impInfo(id) {
  const m = (S.cfg?.imported || []).find((x) => x.id === id);
  if (!m) return { k: "custom", id, n: "Imported effect", d: "This effect file was removed", cat: "imported", c: [] };
  return { k: "custom", id, n: m.name, d: m.description || (m.publisher ? "By " + m.publisher : "An effect file you imported"), cat: "imported", c: ["imported"] };
}
const fxInfo = (k) => (k === "custom" ? impInfo(S.cfg.effect.custom) : FX.find((x) => x.k === k) || FX[0]);
const EFFECTS = FX.map((x) => [x.k, x.n, x.d]);
const FX_BASE = { color: "#6c5cff", color2: "#00e0c0", speed: 0.5, brightness: 0.85, wave_size: 1, temp_low_c: 40, temp_high_c: 80, density: 0.5, rainbow: false };
function fxDefaults(k) {
  const d = { ...FX_BASE, ...(fxInfo(k).def || {}), kind: k };
  for (const c of ["color", "color2"]) if (typeof d[c] === "string") d[c] = fromHex(d[c]);
  return d;
}
// How an effect looks when picked: the live one, what you last gave it, or its defaults.
function fxLook(k) {
  if (S.cfg.effect.kind === k) return S.cfg.effect;
  return (S.cfg.effect_memory || {})[k] || fxDefaults(k);
}
function applyImported(id) {
  const cur = S.cfg.effect;
  if (cur.kind === "custom" && cur.custom === id) return;
  S.cfg.effect_memory = S.cfg.effect_memory || {};
  if (cur.kind !== "custom") S.cfg.effect_memory[cur.kind] = JSON.parse(JSON.stringify(cur));
  S.cfg.effect = { ...fxDefaults("static"), kind: "custom", custom: id, brightness: cur.brightness };
  S.customCols = [];
  saveCfg(true);
}
function setImpValue(m, p, v) {
  m.values = m.values || {};
  m.values[p.property] = String(v);
  const f = $("#fxhost");
  if (f && f.contentWindow) f.contentWindow.postMessage({ ark: "set", name: p.property, value: impTyped(p, v) }, "*");
  saveCfg();
}

// Reads an effect file's title and <meta property=…> settings.
function parseEffect(text, fileName) {
  const doc = new DOMParser().parseFromString(text, "text/html");
  const metaAttr = (a) => doc.querySelector(`meta[${a}]`)?.getAttribute(a) || "";
  const num = (v) => (v == null || v === "" || isNaN(Number(v)) ? null : Number(v));
  const props = [...doc.querySelectorAll("meta[property]")].map((m) => ({
    property: m.getAttribute("property"),
    label: m.getAttribute("label") || m.getAttribute("property"),
    kind: (m.getAttribute("type") || "textfield").toLowerCase().replace("combobox", "list"),
    min: num(m.getAttribute("min")), max: num(m.getAttribute("max")),
    default: m.getAttribute("default") ?? "",
    values: (m.getAttribute("values") || "").split(",").map((x) => x.trim()).filter(Boolean),
  })).filter((p) => /^[A-Za-z_$][\w$]*$/.test(p.property));
  return {
    name: (doc.querySelector("title")?.textContent || fileName.replace(/\.html?$/i, "")).trim().slice(0, 60),
    description: metaAttr("description").slice(0, 160),
    publisher: metaAttr("publisher").slice(0, 60),
    props,
  };
}
async function importFile(file) {
  if (!file) return;
  if (file.size > 2 * 1024 * 1024) return toast("That file is over 2 MB, which is too big for an effect.", true);
  const text = await file.text();
  const info = parseEffect(text, file.name);
  try {
    const id = await invoke("import_effect", { name: info.name, html: text });
    S.cfg.imported = (S.cfg.imported || []).filter((x) => x.id !== id);
    S.cfg.imported.push({ id, ...info, values: {} });
    S.importOpen = false;
    S.fxcat = "imported";
    toast(`Imported "${info.name}"${info.props.length ? `, with ${info.props.length} setting${info.props.length === 1 ? "" : "s"}` : ""}`);
    applyImported(id);
  } catch (e) { toast(String(e), true); }
}

// The imported effect runs in a hidden, sandboxed frame while it's chosen.
function syncFxHost() {
  const e = S.cfg?.effect;
  let f = $("#fxhost");
  const want = e && e.kind === "custom" && e.custom ? e.custom : null;
  if (!want) { if (f) f.remove(); return; }
  if (f && f.dataset.id === want) return;
  if (f) f.remove();
  const m = (S.cfg.imported || []).find((x) => x.id === want);
  if (!m) return;
  const vals = {};
  for (const p of m.props) vals[p.property] = impTyped(p, impValue(m, p));
  const base = navigator.userAgent.includes("Windows") ? "http://arkfx.localhost/" : "arkfx://localhost/";
  f = document.createElement("iframe");
  f.id = "fxhost";
  f.dataset.id = want;
  f.setAttribute("sandbox", "allow-scripts");
  f.setAttribute("referrerpolicy", "no-referrer");
  f.style.cssText = "position:fixed;left:-10000px;top:0;width:320px;height:200px;border:0;pointer-events:none;opacity:0";
  f.src = base + want + "?p=" + encodeURIComponent(JSON.stringify(vals));
  document.body.appendChild(f);
}
window.addEventListener("message", (ev) => {
  const f = $("#fxhost");
  if (!f || ev.source !== f.contentWindow) return;
  const d = ev.data;
  if (!d || d.ark !== "frame" || !Array.isArray(d.cols) || d.cols.length > 768) return;
  const cols = d.cols.map((x) => clamp(Number(x) | 0, 0, 255));
  S.customCols = [];
  for (let i = 0; i + 2 < cols.length; i += 3) S.customCols.push([cols[i], cols[i + 1], cols[i + 2]]);
  invoke("custom_frame", { cols }).catch(() => {});
});
document.addEventListener("change", (ev) => { if (ev.target.id === "fxfile") importFile(ev.target.files[0]); });

function applyEffect(k) {
  const cur = S.cfg.effect;
  if (cur.kind === k) return;
  S.cfg.effect_memory = S.cfg.effect_memory || {};
  S.cfg.effect_memory[cur.kind] = JSON.parse(JSON.stringify(cur));
  const next = JSON.parse(JSON.stringify(S.cfg.effect_memory[k] || fxDefaults(k)));
  next.kind = k;
  next.brightness = cur.brightness; // brightness is the PC's, not the effect's
  S.cfg.effect = next;
  saveCfg(true);
}
const QUICK_FX = ["static", "breathing", "rainbow_wave", "gradient", "aurora", "matrix", "fire", "audio_pulse"];
function quickFx() {
  const favs = (S.cfg.effect_favs || []).filter((k) => FX.some((x) => x.k === k));
  const list = favs.length ? [...favs] : [...QUICK_FX];
  if (!list.includes(S.cfg.effect.kind)) list.unshift(S.cfg.effect.kind);
  return list.map(fxInfo);
}

function hsv(h, s, v) {
  h = ((h % 1) + 1) % 1 * 6;
  const i = Math.floor(h), f = h - i, p = v * (1 - s), q = v * (1 - s * f), t = v * (1 - s * (1 - f));
  const [r, g, b] = [[v, t, p], [q, v, p], [p, v, t], [p, q, v], [t, p, v], [v, p, q]][i % 6];
  return [r * 255, g * 255, b * 255];
}
const rgb = (c) => [c.r, c.g, c.b];
const mix = (a, b, t) => a.map((x, i) => x + (b[i] - x) * clamp(t, 0, 1));
const scale = (a, k) => a.map((x) => x * clamp(k, 0, 1));

// Same numbers as arklight-core's hash(), so previews match the lights.
function fxHash(a, b) {
  let h = Math.imul(a | 0, 0x9e3779b1) ^ Math.imul(b | 0, 0x85ebca77);
  h ^= h >>> 15; h = Math.imul(h, 0x2c1b3c6d); h ^= h >>> 12; h = Math.imul(h, 0x297a2d39); h ^= h >>> 15;
  return (h >>> 8) / 16777216;
}
const smooth01 = (x) => { x = clamp(x, 0, 1); return x * x * (3 - 2 * x); };
function noise2(x, y, seed) {
  const xi = Math.floor(x), yi = Math.floor(y), fx = smooth01(x - xi), fy = smooth01(y - yi), sd = Math.imul(seed, 0x632be5ab);
  const at = (dx, dy) => fxHash(((xi + dx) | 0) ^ sd, (yi + dy) | 0);
  const top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx, bot = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
  return top + (bot - top) * fy;
}
const frac = (x) => ((x % 1) + 1) % 1;
function fakeBeat(inp) {
  const b = Math.pow(Math.max(0, Math.sin(inp.t * Math.PI * 4)), 6);
  return { ...inp, bass: b, level: 0.35 + 0.3 * Math.sin(inp.t * 1.7) + 0.3 * b };
}
const WHITE = [255, 255, 255];

function sample(e, inp, pos) {
  const rate = 0.03 + Math.pow(clamp(e.speed, 0, 1), 1.5) * 0.6;
  const t = inp.t;
  const den = e.density ?? 0.5, ws = Math.max(0.1, e.wave_size);
  const cells = Math.round(40 * Math.max(0.25, e.wave_size));
  const col = rgb(e.color), col2 = rgb(e.color2);
  let c;
  switch (e.kind) {
    case "off": c = [0, 0, 0]; break;
    case "static": c = rgb(e.color); break;
    case "breathing": { const ph = Math.sin(t * rate * Math.PI * 2) * 0.5 + 0.5; c = scale(rgb(e.color), 0.08 + 0.92 * ph * ph); break; }
    case "spectrum": c = hsv(t * rate * 0.5, 1, 1); break;
    case "rainbow_wave": c = hsv(pos * Math.max(0.1, e.wave_size) - t * rate, 1, 1); break;
    case "gradient": {
      let x = (pos * Math.max(0.1, e.wave_size) - t * rate) % 1; if (x < 0) x += 1;
      c = mix(rgb(e.color), rgb(e.color2), x < 0.5 ? x * 2 : 2 - x * 2); break;
    }
    case "audio_pulse": {
      const reach = clamp(inp.bass, 0, 1), d = Math.abs(pos - 0.5) * 2, glow = 0.06 + 0.25 * clamp(inp.level, 0, 1);
      c = scale(rgb(e.color), reach > 0.01 && d <= reach ? Math.max(1 - (d / reach) * 0.4, glow) : glow); break;
    }
    case "temperature": {
      c = inp.cpu == null ? rgb(e.color) : mix(rgb(e.color), rgb(e.color2), (inp.cpu - e.temp_low_c) / Math.max(1, e.temp_high_c - e.temp_low_c));
      break;
    }
    case "matrix": {
      const i = Math.floor(pos * cells), ph = t * rate * 4 * (0.6 + fxHash(i, 1) * 0.8) + fxHash(i, 2), k = Math.floor(ph), f = ph - k;
      c = fxHash(i, k ^ 0x51) < 0.2 + den * 0.7 ? (f < 0.06 ? mix(col, WHITE, 0.6) : scale(col, 0.03 + 0.97 * Math.pow(1 - f, 3))) : scale(col, 0.03);
      break;
    }
    case "fire": {
      const x = pos * cells;
      let heat = noise2(x * 0.5, t * (0.6 + rate * 6), 3) * 0.65 + noise2(x * 1.7, t * (1.2 + rate * 11) + 30, 4) * 0.35;
      heat = Math.pow(clamp(heat, 0, 1), 1.3);
      c = heat < 0.4 ? mix([0, 0, 0], col, heat / 0.4) : heat < 0.8 ? mix(col, col2, (heat - 0.4) / 0.4) : mix(col2, [255, 240, 200], ((heat - 0.8) / 0.2) * 0.6);
      break;
    }
    case "aurora": {
      const x = pos * cells, a = noise2(x * 0.15, t * rate * 1.5, 5), b = noise2(x * 0.3 + 7, t * rate * 2.3, 6);
      c = scale(mix(col, col2, smooth01(a)), 0.2 + 0.8 * smooth01(b));
      break;
    }
    case "ripple": {
      const now = t * rate * 3;
      let best = [0, 0, 0], bv = 0;
      for (let j = 0; j < 3; j++) {
        const k = Math.floor(now) - j, age = now - k, id = k | 0;
        const w = 0.03 + den * 0.06, d = (Math.abs(pos - fxHash(id, 7)) - age * 0.25) / w;
        const v = Math.exp(-d * d) * Math.pow(Math.max(0, 1 - age / 3), 2);
        if (v > bv) { bv = v; best = e.rainbow ? hsv(fxHash(id, 8), 1, 1) : col; }
      }
      c = scale(best, 0.03 + 0.97 * bv);
      break;
    }
    case "twinkle": {
      const i = Math.floor(pos * cells), sky = scale(col2, 0.08);
      if (fxHash(i, 11) < 0.15 + den * 0.7) {
        const ph = t * rate * (1.5 + fxHash(i, 12)) + fxHash(i, 13), sv = Math.sin(ph * Math.PI * 2) * 0.5 + 0.5;
        c = mix(sky, e.rainbow ? hsv(fxHash(i, 14), 0.8, 1) : col, Math.pow(sv, 6));
      } else c = sky;
      break;
    }
    case "meteor": {
      const head = frac(t * rate * 0.8), d = frac(head - pos), tail = 0.12 + den * 0.35, base = e.rainbow ? hsv(head, 1, 1) : col;
      if (d < 0.012) c = mix(base, WHITE, 0.5);
      else if (d < tail) c = scale(base, Math.pow(1 - d / tail, 2) * (0.55 + 0.45 * fxHash(Math.floor(pos * cells), Math.floor(t * 20))));
      else c = [0, 0, 0];
      break;
    }
    case "candle": {
      const n1 = noise2(pos * 3, t * (2 + rate * 8), 9), n2 = noise2(pos * 3 + 11, t * (5 + rate * 15), 10);
      c = scale(mix(col, col2, n2 * 0.6), 0.5 + 0.32 * n1 + 0.18 * n2);
      break;
    }
    case "ocean": {
      const w1 = Math.sin((pos * ws * 2 - t * rate) * Math.PI * 2), w2 = Math.sin((pos * ws * 3.3 + t * rate * 0.7) * Math.PI * 2 + 1.3);
      const m = (w1 + w2) * 0.25 + 0.5;
      c = scale(mix(col, col2, m), 0.45 + 0.55 * m);
      break;
    }
    case "heartbeat": {
      const bpm = 50 + clamp(e.speed, 0, 1) * 90, ph = frac((t * bpm) / 60 - Math.abs(pos - 0.5) * 0.15);
      const g = (cc, w) => { const d = (ph - cc) / w; return Math.exp(-d * d); };
      c = scale(col, Math.max(Math.max(g(0.08, 0.045), 0.7 * g(0.3, 0.045)), 0.06));
      break;
    }
    case "scanner": {
      const p = (((t * rate * 1.2) % 2) + 2) % 2, x = p < 1 ? p : 2 - p, w = 0.04 + den * 0.12;
      c = scale(col, 0.03 + 0.97 * Math.pow(Math.max(0, 1 - Math.abs(pos - x) / w), 1.5));
      break;
    }
    case "music_rainbow": {
      const reach = clamp(inp.level * 1.4, 0, 1), d = Math.abs(pos - 0.5) * 2, h = hsv(pos * ws + t * 0.05, 1, 1);
      c = reach > 0.01 && d <= reach ? scale(h, 1 - (d / reach) * 0.3) : scale(h, 0.04 + 0.2 * clamp(inp.bass, 0, 1));
      break;
    }
    case "custom": {
      const f = S.customCols || [];
      if (!f.length) { c = [0, 0, 0]; break; }
      const x = Math.max(0, clamp(pos, 0, 1) * f.length - 0.5), i = Math.min(f.length - 1, Math.floor(x)), j = Math.min(f.length - 1, i + 1);
      c = mix(f[i], f[j], x - Math.floor(x));
      break;
    }
    case "beat_flash": {
      c = scale(e.rainbow ? hsv(t * 0.08, 1, 1) : col, 0.05 + 0.95 * Math.pow(clamp(inp.bass, 0, 1), 1.5));
      break;
    }
    default: c = [0, 0, 0];
  }
  return scale(c, e.brightness);
}

// ------------------------------------------------------------------ state
const S = {
  st: null, cfg: null, page: "home", t0: performance.now(), temps: [], toastTimer: 0,
  layout: [], autostart: null,
  kb: { loaded: false, loading: false, tab: "lighting", sel: new Set(), staged: {}, sw: {}, rt: {}, paint: null, painting: false, brush: { r: 124, g: 108, b: 255 }, cat: "Letters", msel: 0, macros: {}, mdraft: null, recording: false, mmode: 0 },
};
const inputs = () => ({
  t: (performance.now() - S.t0) / 1000,
  level: S.st?.audio.level || 0, bass: S.st?.audio.bass || 0, cpu: S.st?.cpu_temp ?? null,
});

function toast(msg, bad) {
  let el = $(".toast");
  if (!el) { el = document.createElement("div"); document.body.appendChild(el); }
  el.className = "toast" + (bad ? " bad" : "");
  el.textContent = msg;
  clearTimeout(S.toastTimer);
  S.toastTimer = setTimeout(() => el.remove(), 4200);
}

let cfgTimer = 0;
function saveCfg(rerender) {
  setAccent();
  clearTimeout(cfgTimer);
  cfgTimer = setTimeout(() => invoke("set_config", { config: S.cfg }).catch((e) => toast(String(e), true)), 120);
  if (rerender) render();
}

function setAccent() {
  // The UI no longer follows the scene colour: Ark style keeps the chrome monochrome.
}

// ------------------------------------------------------------------ shell
function devices() { return S.st?.engine.devices || []; }
function keyboardDev() { return devices().find((d) => d.has_keyboard_page); }
function missingDevs() { return S.st?.engine.missing || []; }
function pageMissing(kind) {
  const m = missingDevs().find((x) => x.kind === kind);
  if (!m) return pageHome();
  const nz = kind === "Nzxt" ? `<div class="card"><h3>What to check</h3><div class="muted small" style="line-height:1.7">
      1. Quit NZXT CAM fully, including its tray icon. It holds the controller while it runs.<br>
      2. In SignalRGB, turn off the NZXT controller or quit SignalRGB.<br>
      3. Press Rescan.</div></div>` : "";
  return `<div class="page-head"><div><h1>${esc(m.name)}</h1><p>Seen, but not in use.</p></div></div>${missingCard(m)}${nz}`;
}
function missingCard(m) {
  return `<div class="banner warn"><div class="grow"><b>${esc(m.name)} isn't connected</b><div class="muted">${esc(m.reason)}</div></div><button class="btn" data-a="rescan">Rescan</button></div>`;
}

function renderShell() {
  const devs = devices();
  const okCount = devs.filter((d) => !d.error).length;
  const e = S.st?.engine;
  const navItem = (id, icon, label, sub, dot) =>
    `<div class="nav ${sub ? "dev " : ""}${S.page === id ? "on" : ""}" data-a="go" data-p="${esc(id)}">${icon}<span class="grow">${esc(label)}${sub ? `<div class="sub">${esc(sub)}</div>` : ""}</span>${dot ? `<span class="dot ${dot}"></span>` : ""}</div>`;
  let devNav = devs.map((d) => navItem(d.has_keyboard_page ? "keyboard" : "dev:" + d.key, devIcon(d.kind), d.name.replace(" (demo)", "").replace(/\s*\(.*\)$/, ""), devSub(d.kind), d.error ? "bad" : "")).join("");
  // Devices ArkSense looks for but didn't find stay in the list, greyed, so a
  // missing keyboard says why instead of just not being there.
  devNav += missingDevs().map((m) => navItem(m.kind === "Keyboard" ? "keyboard" : "missing:" + m.kind, devIcon(m.kind), m.name, "Not found", "warn")).join("");
  if (!devNav) devNav = `<div class="nav faint" style="cursor:default">${I.bolt}<span class="grow">No devices yet</span></div>`;
  $("#side").innerHTML = `
    ${navItem("home", I.home, "Overview")}
    ${navItem("scene", I.scene, "Lighting")}
    ${navItem("effects", I.sparkle, "Effects")}
    ${navItem("game", I.target, "Game mode", null, S.st?.game?.active ? "live" : "")}
    <h6>Devices</h6>${devNav}
    ${navItem("mouse", I.mouse, "Mouse", S.mouseFound ? S.mouseFound.name.replace(" (demo)", "") : "Buttons and macros")}
    <h6>System</h6>
    ${navItem("fans", I.fan, "Fans & cooling")}
    ${navItem("sensors", I.pulse, "Sensors")}
    ${navItem("displays", I.screen, "Displays", null, (S.disp?.screens || []).some((x) => x.error) ? "bad" : "")}
    ${navItem("scan", I.chip, "Hardware scan")}
    ${navItem("profiles", I.layers, "Profiles")}
    ${navItem("settings", I.gear, "Settings")}
    <div class="foot">ArkSense ${esc(S.st?.version || "")}${S.st?.demo ? "<br>Demo mode" : ""}<br>${S.st?.elevated ? "Running as admin" : "Fans need admin"}</div>`;
  $("#pill").innerHTML = `<span class="dot ${okCount ? "live" : "warn"}"></span>${okCount} device${okCount === 1 ? "" : "s"}<span class="sep-dot"></span>${(e?.fps || 0).toFixed(0)} fps<span class="sep-dot"></span>${(e?.frame_ms || 0).toFixed(1)} ms`;
  const names = { scan: "Hardware scan", home: "Overview", scene: "Lighting", effects: "Effects", game: "Game mode", fans: "Fans & cooling", sensors: "Sensors", profiles: "Profiles", mouse: "Mouse", settings: "Settings", displays: "Displays", keyboard: keyboardDev()?.name.replace(" (demo)", "") || "Keyboard" };
  const dev = S.page.startsWith("dev:") ? devs.find((d) => "dev:" + d.key === S.page) : null;
  const miss = S.page.startsWith("missing:") ? missingDevs().find((m) => "missing:" + m.kind === S.page) : null;
  $("#crumb").innerHTML = `<b>${esc(dev ? dev.name.replace(" (demo)", "") : miss ? miss.name : names[S.page] || "")}</b>`;
}

function render() {
  renderShell();
  const p = S.page;
  let html;
  if (p === "home") html = pageHome();
  else if (p === "scene") html = pageScene();
  else if (p === "effects") html = pageEffects();
  else if (p === "game") html = pageGame();
  else if (p === "keyboard") html = pageKeyboard();
  else if (p === "fans") html = pageFans();
  else if (p === "settings") html = pageSettings();
  else if (p === "sensors") html = pageSensors();
  else if (p === "displays") html = pageDisplays();
  else if (p === "scan") html = pageScan();
  else if (p === "profiles") html = pageProfiles();
  else if (p === "mouse") html = pageMouse();
  else if (p.startsWith("dev:")) html = pageDevice(p.slice(4));
  else if (p.startsWith("missing:")) html = pageMissing(p.slice(8));
  else html = pageHome();
  const main = $("#main");
  const scroll = main.scrollTop;
  main.innerHTML = `<div class="page">${html}</div>`;
  main.scrollTop = scroll;
  $$("input[type=range]", main).forEach(fillRange);
  if (p === "effects") filterFx();
  if (p === "keyboard") afterKeyboard();
}

function fillRange(el) {
  const p = ((el.value - el.min) / (el.max - el.min)) * 100;
  el.style.setProperty("--p", p + "%");
}

// ------------------------------------------------------------------ widgets
const toggle = (on, a, extra = "") => `<button class="toggle ${on ? "on" : ""}" data-a="${a}" ${extra}></button>`;
const slider = (label, id, val, min, max, step, shown) =>
  `<div class="field"><label>${esc(label)}</label><input type="range" data-in="${id}" min="${min}" max="${max}" step="${step}" value="${val}"><span class="val" data-v="${id}">${shown}</span></div>`;
const SWATCHES = ["#ff2d55", "#ff8a00", "#ffd600", "#2be87a", "#00d1ff", "#7c6cff", "#d946ef", "#ffffff"];
function colorPicker(id, c) {
  const h = hex(c);
  return `<div class="colorrow"><div class="cur" style="background:${h};--c:${h}"></div><div class="swatches">${SWATCHES.map((s) => `<button class="sw ${s === h ? "on" : ""}" style="background:${s}" data-a="swatch" data-id="${id}" data-c="${s}"></button>`).join("")}<label class="picker"><input type="color" data-in="${id}" value="${h}"></label></div></div>`;
}
const strip = (src, cls = "") => `<canvas class="strip ${cls}" data-live="${esc(src)}"></canvas>`;

// Other lighting programs fight over the same controllers, which shows as flicker.
function conflictBanner() {
  const c = (S.st.conflicts || []).filter((n) => !(n === "OpenRGB" && S.cfg.openrgb.enabled));
  // ArkSense's own hidden OpenRGB is expected; say nothing about it.
  const orgb = (S.st.conflicts || []).includes("OpenRGB") && S.cfg.openrgb.enabled && !S.cfg.openrgb.builtin;
  if (!c.length && !orgb) return "";
  const names = c.join(", ").replace(/, ([^,]*)$/, " and $1");
  return `<div class="banner bad conflict"><div class="grow"><b>${c.length ? `${esc(names)} ${c.length === 1 ? "is" : "are"} running` : "OpenRGB is running"}</b><div class="muted">${c.length
    ? "Two programs writing to the same lights make them flicker between both programs' colours. Quit " + (c.length === 1 ? "it" : "them") + " fully, including the tray icon, or turn off the devices ArkSense drives in " + (c.length === 1 ? "it" : "each of them") + ". For Armoury Crate, also stop the ASUS LightingService service."
    : "That's fine for the devices ArkSense uses through it. In OpenRGB, leave the ASUS Aura board and the keyboard alone, because ArkSense drives those itself."}</div></div></div>`;
}

// A newer ArkSense on GitHub. The button opens the release page; nothing is downloaded by itself.
function updateBanner() {
  const u = S.update;
  if (!u || !u.newer || S.updateHidden === u.latest) return "";
  return `<div class="banner info"><div class="grow"><b>ArkSense ${esc(u.latest)} is out</b><div class="muted">You have ${esc(u.current)}. Download the new installer from the release page and run it; your settings stay.</div></div><button class="btn primary" data-a="openrelease">Open release page</button><button class="btn ghost" data-a="hideupdate">Not now</button></div>`;
}
async function checkUpdates(force) {
  try { S.update = await invoke("update_check", { force: !!force }); } catch (e) { S.update = null; }
  if (S.page === "home" || S.page === "settings") render();
}

// ------------------------------------------------------------------ pages: overview
function pageHome() {
  const e = S.cfg.effect;
  const eng = S.st.engine;
  const leds = eng.devices.filter((d) => d.control === "Stream" && !d.error).flatMap((d) => d.zones).reduce((n, z) => n + z.leds, 0);
  const name = fxInfo(e.kind).n;
  const rows = eng.devices.map((d) => `
    <div class="devrow" data-a="go" data-p="${d.has_keyboard_page ? "keyboard" : "dev:" + esc(d.key)}">
      ${devIcon(d.kind)}
      <div><div class="name">${esc(d.name.replace(" (demo)", ""))}</div><div class="meta">${d.control === "Stream" ? "Live sync" : "Its own effects, matched to the scene"}</div></div>
      <span class="dot ${d.error ? "bad" : "good"}" title="${d.error ? "Stopped" : "Connected"}"></span>
      ${strip(d.has_keyboard_page ? "kb" : "dev:" + d.key)}
    </div>`).join("");
  const cpu = S.st.cpu_temp;
  const fanv = S.st.fans;
  const rpms = fanv.channels.filter((c) => c.rpm).map((c) => c.rpm);
  const status = eng.devices.length ? `<span class="dot live"></span>Syncing ${eng.devices.length} device${eng.devices.length === 1 ? "" : "s"}, ${leds} LEDs` : eng.scanning ? `<span class="dot"></span>Looking for devices` : `<span class="dot"></span>No devices yet, showing a preview`;
  return `${conflictBanner()}${updateBanner()}
  <div class="hero">
    <div class="status">${status}</div>
    <canvas class="matrix" data-live="matrix" data-text="${esc(name)}"></canvas>
    <div class="chips">${quickFx().map((x) => `<span class="chip ${x.k === e.kind ? "on" : ""}" data-a="fx" data-k="${x.k}">${x.n}</span>`).join("")}<span class="chip" data-a="go" data-p="effects">More effects</span></div>
  </div>
  <div class="overview-split">
    <div class="card devlist"><h3>Devices</h3>${rows}${missingDevs().map((m) => `
    <div class="devrow missing" data-a="go" data-p="${m.kind === "Keyboard" ? "keyboard" : "missing:" + esc(m.kind)}">
      ${devIcon(m.kind)}
      <div><div class="name">${esc(m.name)}</div><div class="meta">${esc(m.reason)}</div></div>
      <span class="dot warn" title="Not found"></span>
    </div>`).join("")}${rows || missingDevs().length ? "" : `<div class="empty"><b>No lighting devices found</b>The board and keyboard are found over USB. Add the ESP32 in Settings.</div>`}</div>
    <div class="card stats">
      <div class="cols">
        <div class="stat"><div class="k">CPU</div><div class="v">${cpu != null ? cpu.toFixed(0) : "--"}<small>°C</small></div></div>
        <div class="vr"></div>
        <div class="stat"><div class="k">Fans</div><div class="v">${rpms.length ? Math.round(rpms.reduce((a, b) => a + b, 0) / rpms.length) : "--"}<small>rpm</small></div><div class="d">${esc(fanSummary(fanv))}</div></div>
        <div class="vr"></div>
        <div class="stat"><div class="k">Engine</div><div class="v">${(eng.frame_ms || 0).toFixed(1)}<small>ms</small></div><div class="d">${(eng.fps || 0).toFixed(0)} frames a second</div></div>
      </div>
      <canvas class="spark" data-live="spark:cpu" title="CPU temperature, last two minutes"></canvas>
    </div>
  </div>`;
}

function fanSummary(f) {
  const k = f.status.kind;
  if (k === "Running") return f.paused ? "Handed back to the BIOS" : f.dry_run ? "Simulating your curves" : "Running your curves";
  return { NeedsAdmin: "Needs admin rights", MonitorOnly: "Reading only, the BIOS runs them", Disabled: "Turned off", Starting: "Starting…", Unavailable: "Fan chip not available", Stopped: "Stopped" }[k] || k;
}

// ------------------------------------------------------------------ pages: lighting scene
// The settings for the live effect, on both the Effects and Lighting pages.
function importedControls(e) {
  const m = (S.cfg.imported || []).find((x) => x.id === e.custom);
  if (!m) return `<div class="muted small">This effect file was removed. Pick another effect.</div>`;
  let h = "";
  for (const p of m.props) {
    const v = impValue(m, p), id = "imp:" + p.property;
    if (p.kind === "boolean") h += `<div class="field"><label>${esc(p.label)}</label>${toggle(Number(v) === 1, "impbool", `data-p="${esc(p.property)}"`)}<span></span></div>`;
    else if (p.kind === "number" || p.kind === "hue") {
      const lo = p.min ?? 0, hi = p.max ?? (p.kind === "hue" ? 360 : 100);
      h += slider(p.label, id, Number(v), lo, hi, 1, String(v));
    } else if (p.kind === "color") h += `<div class="stack" style="margin-top:10px"><div class="muted small">${esc(p.label)}</div>${colorPicker(id, fromHex(/^#[0-9a-f]{6}$/i.test(v) ? v : "#ffffff"))}</div>`;
    else if (p.kind === "list") h += `<div class="field"><label>${esc(p.label)}</label><select class="text" data-in="${esc(id)}">${p.values.map((o) => `<option ${o === v ? "selected" : ""}>${esc(o)}</option>`).join("")}</select><span></span></div>`;
    else h += `<div class="field"><label>${esc(p.label)}</label><input class="text" data-in="${esc(id)}" value="${esc(v)}"><span></span></div>`;
  }
  h += `<div class="sep"></div>` + slider("Brightness", "brightness", Math.round(e.brightness * 100), 0, 100, 1, Math.round(e.brightness * 100) + "%");
  h += `<div class="faint small" style="margin-top:8px">ArkSense samples the effect's canvas from left to right along the sync line. The keyboard shows its average colour.</div>`;
  return h;
}
const impValue = (m, p) => (m.values && m.values[p.property] != null ? m.values[p.property] : p.default);
const impTyped = (p, v) => (["number", "hue", "boolean"].includes(p.kind) ? Number(v) : String(v));

function effectControls(e) {
  if (e.kind === "custom") return importedControls(e);
  const f = fxInfo(e.kind), has = (x) => f.c.includes(x), lab = (x, d) => (f.lab && f.lab[x]) || d;
  let h = "";
  if (has("rainbow")) h += `<div class="field"><label>Rainbow colours</label>${toggle(e.rainbow, "fxrainbow")}<span></span></div>`;
  if (has("color") && !(has("rainbow") && e.rainbow)) h += `<div class="stack"><div class="muted small">${lab("color", "Colour")}</div>${colorPicker("color", e.color)}</div>`;
  if (has("color2")) h += `<div class="stack" style="margin-top:16px"><div class="muted small">${lab("color2", "Second colour")}</div>${colorPicker("color2", e.color2)}</div>`;
  if (h) h += `<div class="sep"></div>`;
  h += slider("Brightness", "brightness", Math.round(e.brightness * 100), 0, 100, 1, Math.round(e.brightness * 100) + "%");
  if (e.kind === "heartbeat") h += slider(lab("speed", "Speed"), "speed", Math.round(e.speed * 100), 0, 100, 1, Math.round(50 + e.speed * 90) + " bpm");
  else if (has("speed")) h += slider(lab("speed", "Speed"), "speed", Math.round(e.speed * 100), 0, 100, 1, Math.round(e.speed * 100) + "%");
  if (has("size")) h += slider(lab("size", "Wave size"), "wave_size", e.wave_size, 0.25, 4, 0.05, e.wave_size.toFixed(2) + "×");
  if (has("density")) h += slider(lab("density", "Amount"), "density", Math.round((e.density ?? 0.5) * 100), 0, 100, 1, Math.round((e.density ?? 0.5) * 100) + "%");
  if (has("temp")) {
    h += slider("Cool at", "temp_low_c", e.temp_low_c, 20, 70, 1, e.temp_low_c + "°");
    h += slider("Hot at", "temp_high_c", e.temp_high_c, 50, 100, 1, e.temp_high_c + "°");
    h += `<div class="muted small" style="margin-top:8px">${S.st.cpu_temp != null ? `CPU is at ${S.st.cpu_temp.toFixed(0)} °C now.` : "No CPU reading yet: it comes from the fan chip, which needs admin rights."}</div>`;
  }
  if (has("audio")) h += `<div class="field"><label>Input</label><canvas class="strip tall" data-live="audio"></canvas><span class="val num" data-live-text="audio">—</span></div><div class="muted small">Listens to Windows' playback only while a Music effect is chosen. The keyboard holds a steady colour.</div>`;
  return h;
}

// ------------------------------------------------------------------ pages: game mode
function pageGame() {
  const g = S.cfg.game, v = S.st.game || {};
  const c = g.colors;
  const row = (id, label, col) => `<div class="stack" style="margin-top:12px"><div class="muted small">${label}</div>${colorPicker("game:" + id, col)}</div>`;
  const tests = [["full", "Full health"], ["half", "Half health"], ["low", "Low health"], ["hit", "Get hit"], ["shoot", "Shoot"], ["flash", "Flashbang"], ["fire", "Stand in fire"]];
  return `
  <div class="page-head"><div><h1>Game mode</h1><p>While you play Counter-Strike 2, every light shows your health, your shots and flashbangs.</p></div></div>
  <div class="grid" style="grid-template-columns: 1.35fr 1fr; align-items:start">
    <div class="stack">
      <div class="card"><h3>Counter-Strike 2<span class="right">${toggle(g.enabled, "gameon")}</span></h3>
        <div class="row" style="gap:8px;margin-bottom:6px"><span class="dot ${v.active ? "live" : ""}"></span><b>${esc(v.status || "Waiting for CS2")}</b>${v.health != null ? `<span class="faint small" style="margin-left:auto">Health ${Math.round(v.health * 100)}</span>` : ""}</div>
        <canvas class="fxprev big" data-live="game"></canvas>
        <div class="faint small">CS2 sends its state through Valve's official Game State Integration, the same way tournament overlays get it. ArkSense never reads or touches the game, so there is nothing for the anti-cheat to flag.</div>
      </div>
      <div class="card"><h3>Set up CS2</h3>
        <div class="muted small" style="margin-bottom:12px">${v.cfg_installed ? `Done: CS2 has ArkSense's file at ${esc(v.cfg_installed)}.` : "ArkSense puts one small file in CS2's cfg folder so the game knows where to send its state."} Restart CS2 after this.</div>
        <button class="btn primary" data-a="cs2setup">${v.cfg_installed ? "Write the file again" : "Add ArkSense to CS2"}</button>
        ${g.enabled ? "" : '<div class="faint small" style="margin-top:10px">Game mode is off, so the lights ignore CS2.</div>'}
      </div>
      <div class="card"><h3>Try it</h3>
        <div class="muted small" style="margin-bottom:10px">Each button shows that moment on every light for a few seconds.</div>
        <div class="chips" style="margin:0">${tests.map(([k, n]) => `<span class="chip" data-a="gametest" data-k="${k}">${n}</span>`).join("")}</div>
      </div>
    </div>
    <div class="card"><h3>What the lights do</h3>
      <div class="muted small">Health 70 to 100 shows the first colour, about 40 to 50 the second, and below 25 the third, pulsing. Getting hit flashes red. Each shot is an orange burst. When you die, the lights go dim red until the next round.</div>
      ${row("full", "Healthy", c.full)}${row("mid", "Half health", c.mid)}${row("low", "Low health", c.low)}${row("hit", "Hit flash", c.hit)}${row("fire", "Shots and fire", c.fire)}
      <div class="sep"></div>
      <div class="field"><label>Flashbangs turn every light white</label>${toggle(g.flash, "gameflash")}<span></span></div>
      <div class="field"><label>Standing in fire flickers orange</label>${toggle(g.fire, "gamefire")}<span></span></div>
      <div class="faint small" style="margin-top:8px">The keyboard holds the health colour. Hits, shots and flashes are too quick for its built-in effects.</div>
    </div>
  </div>`;
}

// ------------------------------------------------------------------ pages: displays
// Screens: pump LCDs, board OLEDs, LED matrices. Drivers find them; Rust draws
// what each shows, and the preview here is the same picture.
async function loadDisplays() {
  try { S.disp = await invoke("displays_state"); S.dispErr = null; } catch (e) { S.dispErr = String(e); }
}
const STATUS_TEXT = { Working: ["Working", "good"], Untested: ["Untested on hardware", "warn"], Experimental: ["Experimental", "warn"], Stub: ["Not supported yet", "bad"] };
const statusTag = (st) => { const [t, d] = STATUS_TEXT[st] || [st, ""]; return `<span class="row small" style="gap:6px"><span class="dot ${d}"></span>${esc(t)}</span>`; };
function dispSettings(key) {
  return S.cfg.displays?.[key] || S.disp?.settings?.[key] || null;
}
function dispSet(key, fn, rerender = true) {
  S.cfg.displays = S.cfg.displays || {};
  const cur = dispSettings(key);
  if (!cur) return;
  S.cfg.displays[key] = { ...cur };
  fn(S.cfg.displays[key]);
  saveCfg(rerender);
}
function drvSettings(id) { return (S.cfg.drivers || {})[id] || {}; }
function drvSet(id, fn) {
  S.cfg.drivers = S.cfg.drivers || {};
  const cur = { ...drvSettings(id) };
  fn(cur);
  S.cfg.drivers[id] = cur;
  saveCfg(true);
  setTimeout(loadDisplays, 900);
  setTimeout(() => loadDisplays().then(() => S.page === "displays" && render()), 2500);
}
function pageDisplays() {
  if (!S.disp) {
    if (S.dispErr) return `<div class="page-head"><div><h1>Displays</h1></div></div><div class="card"><div class="empty"><b>Couldn't read the screen list</b>${esc(S.dispErr)}</div></div>`;
    loadDisplays().then(() => S.page === "displays" && render());
    return `<div class="empty"><b>Looking for screens…</b></div>`;
  }
  if (!S.sens) loadSensors();
  const screens = S.disp.screens || [];
  if (!screens.find((x) => x.key === S.dsel)) S.dsel = screens[0]?.key;
  const cur = screens.find((x) => x.key === S.dsel);
  const shown = (x) => ({ clock: "Clock", sensor: "Sensor", text: "Text", scene: "Lighting", off: "Off" })[dispSettings(x.key)?.content] || "";
  const list = screens.length
    ? screens.map((x) => `<div class="card ${x.key === S.dsel ? "on" : ""}" data-a="dsel" data-k="${esc(x.key)}" style="cursor:pointer;${x.key === S.dsel ? "box-shadow: inset 0 0 0 1px var(--muted)" : ""}">
        <h3>${esc(x.name)}<span class="right faint small">${esc(shown(x))}</span></h3>
        <div class="muted small">${esc(x.info.detail)}</div>
        <div class="row" style="margin-top:8px;gap:16px">${statusTag(x.info.status)}${x.info.oled ? '<span class="faint small">OLED</span>' : ""}</div>
        ${x.error ? `<div class="small" style="color:var(--red);margin-top:6px">${esc(x.error)}</div>` : ""}
      </div>`).join("")
    : `<div class="card"><div class="empty" style="padding:28px 10px"><b>No screens found</b>Add a test screen or a WLED matrix below, or plug in a screen ArkSense has a driver for.</div></div>`;
  const drivers = (S.disp.drivers || []).filter((d) => d.provides.includes("display"));
  const v = drvSettings("virtual-screen"), wm = drvSettings("wled-matrix").hosts || [];
  return `
  <div class="page-head"><div><h1>Displays</h1><p>Pump screens, motherboard OLEDs and LED matrices: choose what each one shows.</p></div>
    <div class="right"><button class="btn" data-a="drescan">${I.refresh}Look again</button></div></div>
  <div class="grid" style="grid-template-columns: 1fr 1.35fr; align-items:start">
    <div class="stack">${list}
      <div class="card"><h3>Add a screen</h3>
        <div class="field"><label>Test screen<div class="faint small">Only shown here, for trying layouts</div></label>${toggle(!!v.enabled, "dvirtual")}<span></span></div>
        ${v.enabled ? `<div class="chips" style="margin:6px 0 10px">${[["160x128", "160 × 128"], ["240x240r", "240 round"], ["128x64", "128 × 64"], ["640x640r", "640 round"]].map(([k, n]) => {
          const on = `${v.width || 160}x${v.height || 128}${v.round ? "r" : ""}` === k;
          return `<span class="chip ${on ? "on" : ""}" data-a="dvsize" data-k="${k}">${n}</span>`;
        }).join("")}</div>` : ""}
        <div class="sep"></div>
        <div class="muted small" style="margin-bottom:8px">WLED LED matrix: set it up as 2D in WLED first, then add its address.</div>
        <div class="row" style="gap:8px"><input class="text" id="wmhost" placeholder="192.168.1.40" style="flex:1"><button class="btn" data-a="dwmadd">Add</button></div>
        ${wm.map((h) => `<div class="row small" style="margin-top:8px;gap:8px"><span class="grow">${esc(h)}</span><span class="chip" data-a="dwmrm" data-h="${esc(h)}">Remove</span></div>`).join("")}
      </div>
    </div>
    <div class="stack">${cur ? dispEditor(cur) : ""}
      <div class="card"><h3>Screen drivers</h3>
        ${drivers.map((d) => `<div style="margin-bottom:12px"><div class="row" style="gap:10px"><b class="grow">${esc(d.name)}</b>${statusTag(d.status)}</div>
          <div class="muted small">${esc(d.stub_reason || d.description)}</div></div>`).join("")}
        ${(S.disp.notes || []).map((n) => `<div class="banner info" style="margin-top:8px"><div class="muted small">${esc(n)}</div></div>`).join("")}
        <div class="sep"></div>
        <div class="muted small" style="margin-bottom:8px">Screen not listed? Copy your ASUS USB details (read only, nothing is sent to the board) and share them with the ArkSense issue for your board.</div>
        <button class="btn" data-a="asususb">Copy ASUS USB details</button>
        ${S.asusReport ? `<textarea class="text" readonly style="width:100%;height:180px;margin-top:10px;padding:10px;font-family:var(--mono, monospace);font-size:11px">${esc(S.asusReport)}</textarea>` : ""}
        <div class="faint small" style="margin-top:10px">Anyone can add a driver: one folder under drivers/ in the ArkSense repository. See drivers/README.md, and docs/livedash-capture.md for recording what Armoury Crate sends.</div>
      </div>
    </div>
  </div>`;
}
function dispEditor(x) {
  const s = dispSettings(x.key);
  if (!s) return "";
  const k = x.key;
  const contents = [["clock", "Clock"], ["sensor", "Sensor"], ["text", "Text"], ["scene", "Lighting scene"], ["off", "Off"]];
  const readings = S.sens?.readings || [];
  let opts = "";
  if (s.content === "clock") opts = `
    <div class="field"><label>24-hour clock</label>${toggle(s.h24, "dtog", 'data-f="h24"')}<span></span></div>
    <div class="field"><label>Show seconds</label>${toggle(s.show_seconds, "dtog", 'data-f="show_seconds"')}<span></span></div>`;
  else if (s.content === "sensor") opts = `
    <select class="text" style="width:100%;margin-top:4px" data-in="dsensor"><option value="">Pick a reading…</option>${readings.map((r) => `<option value="${esc(r.id)}" ${r.id === s.sensor ? "selected" : ""}>${esc((S.cfg.sensors?.[r.id]?.label) || r.label)} · ${esc(r.device)}</option>`).join("")}</select>
    ${readings.length ? "" : '<div class="faint small" style="margin-top:6px">No readings yet. The Sensors page shows what ArkSense can read.</div>'}`;
  else if (s.content === "text") opts = `<input class="text" style="width:100%;margin-top:4px" data-in="dtext" value="${esc(s.text)}" placeholder="Your text">
    <div class="faint small" style="margin-top:6px">Letters show as capitals. Text too long for the screen scrolls.</div>`;
  else if (s.content === "scene") opts = `<div class="faint small">The screen shows the same effect as your lights.</div>`;
  const big = x.info.width >= x.info.height;
  return `<div class="card"><h3>${esc(x.name)}<span class="right">${toggle(s.enabled, "dtog", 'data-f="enabled"')}</span></h3>
      <div style="display:flex;justify-content:center;padding:14px;background:#000;border-radius:14px;margin-bottom:14px">
        <canvas data-live="screen:${esc(k)}" style="image-rendering:pixelated;${big ? "width:100%;max-width:420px" : "height:260px"};${x.info.round ? "border-radius:50%" : ""};aspect-ratio:${x.info.width}/${x.info.height}"></canvas>
      </div>
      ${x.info.text_only ? '<div class="faint small" style="margin-bottom:10px">This screen draws its own letters from a label and a value, so it looks a little different from this preview.</div>' : ""}
      ${x.info.status === "Untested" ? '<div class="banner warn" style="margin-bottom:12px"><div class="muted small">This screen\'s driver hasn\'t been tried on the real hardware yet. If the picture looks wrong, say so in an issue on GitHub.</div></div>' : ""}
      <div class="muted small">Shows</div>
      <div class="chips" style="margin:6px 0 12px">${contents.map(([c, n]) => `<span class="chip ${s.content === c ? "on" : ""}" data-a="dcontent" data-c="${c}">${n}</span>`).join("")}</div>
      ${opts}
      ${s.content !== "off" && s.content !== "scene" ? `<div class="stack" style="margin-top:12px"><div class="muted small">Colour</div>${colorPicker("disp:color", s.color)}<div class="muted small" style="margin-top:8px">Background</div>${colorPicker("disp:background", s.background)}</div>` : ""}
      <div class="sep"></div>
      ${slider("Brightness", "dbright", Math.round(s.brightness * 100), 5, 100, 1, Math.round(s.brightness * 100) + "%")}
      <div class="muted small" style="margin-top:10px">Turn the picture</div>
      <div class="chips" style="margin:6px 0 0">${[0, 90, 180, 270].map((d) => `<span class="chip ${s.rotation === d ? "on" : ""}" data-a="drot" data-d="${d}">${d}°</span>`).join("")}</div>
    </div>
    <div class="card"><h3>Burn-in care</h3>
      <div class="muted small" style="margin-bottom:10px">${x.info.oled ? "OLED screens wear where the same picture stays for hours. These slow down new wear; they can't remove burn-in a screen already has." : "Mostly for OLED screens, where a still picture wears the same pixels."}</div>
      <div class="field"><label>Pixel shift<div class="faint small">Moves it a little each minute</div></label>${toggle(s.pixel_shift, "dtog", 'data-f="pixel_shift"')}<span></span></div>
      <div class="field"><label>Drift<div class="faint small">Content glides around</div></label>${toggle(s.drift, "dtog", 'data-f="drift"')}<span></span></div>
      ${slider("Sleep when idle", "dsleep", s.sleep_after_min, 0, 60, 1, s.sleep_after_min ? s.sleep_after_min + " min" : "Never")}
    </div>`;
}

// ------------------------------------------------------------------ pages: effects library
function pageEffects() {
  const e = S.cfg.effect, f = fxInfo(e.kind), favs = S.cfg.effect_favs || [];
  const cat = S.fxcat || "all";
  const list = FX.filter((x) => cat === "all" || (cat === "fav" ? favs.includes(x.k) : x.cat === cat));
  const imps = (S.cfg.imported || []).filter(() => cat === "all" || cat === "imported").map((m) => impInfo(m.id));
  const live = devices().filter((d) => !d.error).length;
  const kb = keyboardDev();
  const cards = list.map((x) => `
    <div class="fxcard ${x.k === e.kind ? "on" : ""}" data-a="fx" data-k="${x.k}" data-q="${esc((x.n + " " + x.d + " " + catName(x.cat)).toLowerCase())}">
      <canvas class="fxprev" data-live="fx:${x.k}"></canvas>
      <div class="row" style="align-items:flex-start"><div class="grow"><div class="n">${x.n}</div><div class="d">${x.d}</div></div><button class="star ${favs.includes(x.k) ? "on" : ""}" data-a="fxfav" data-k="${x.k}" title="${favs.includes(x.k) ? "Unstar" : "Star"}">${favs.includes(x.k) ? "★" : "☆"}</button></div>
      <div class="tag">${catName(x.cat)}</div>
    </div>`).join("") + imps.map((x) => `
    <div class="fxcard ${e.kind === "custom" && e.custom === x.id ? "on" : ""}" data-a="fximp" data-id="${esc(x.id)}" data-q="${esc((x.n + " " + x.d + " imported").toLowerCase())}">
      <canvas class="fxprev" data-live="imp:${esc(x.id)}"></canvas>
      <div class="row" style="align-items:flex-start"><div class="grow"><div class="n">${esc(x.n)}</div><div class="d">${esc(x.d)}</div></div><button class="star" data-a="impdel" data-id="${esc(x.id)}" title="Remove this effect">✕</button></div>
      <div class="tag">Imported</div>
    </div>`).join("");
  return `
  <div class="page-head"><div><h1>Effects</h1><p>${live ? `Every effect plays on all ${live} synced device${live === 1 ? "" : "s"} at once.` : "Every effect plays on all your synced devices at once."} Each one remembers its own colours and speed.</p></div></div>
  ${conflictBanner()}
  <div class="grid" style="grid-template-columns: 1.35fr 1fr; align-items:start">
    <div class="card fxnow"><h3>Playing now<span class="right"><button class="star ${favs.includes(e.kind) ? "on" : ""}" data-a="fxfav" data-k="${e.kind}">${favs.includes(e.kind) ? "★ Starred" : "☆ Star"}</button></span></h3>
      <div class="fxname">${esc(f.n)}</div><div class="muted small">${esc(f.d)}</div>
      <canvas class="fxprev big" data-live="fxcur"></canvas>
      ${kb && S.cfg.keyboard.enabled ? `<div class="faint small">${esc(kb.name.replace(" (demo)", ""))} can't stream colours, so it plays its closest built-in effect, and its light bar follows.</div>` : ""}
      <div class="row" style="margin-top:14px"><button class="btn" data-a="fxreset">Reset ${esc(f.n)}</button><button class="btn ghost" data-a="go" data-p="scene">Sync line and scenes</button></div>
    </div>
    <div class="card"><h3>Settings<span class="right">${esc(f.n)}</span></h3>${effectControls(e)}</div>
  </div>
  <div class="fxbar">
    <div class="chips" style="margin:0">${FX_CATS.map(([k, n]) => `<span class="chip ${k === cat ? "on" : ""}" data-a="fxcat" data-k="${k}">${n}${k === "fav" && favs.length ? " " + favs.length : ""}</span>`).join("")}</div>
    <input class="text" data-in="fxsearch" placeholder="Search effects" value="${esc(S.fxq || "")}">
    <button class="btn" data-a="impopen">Import effect</button>
  </div>
  ${S.importOpen ? `<div class="card" style="margin-bottom:12px"><h3>Import an effect<span class="right"><button class="btn ghost sm" data-a="impopen">Close</button></span></h3>
    <div class="muted small">Pick a SignalRGB-style effect file (.html). Community effects usually sit in Documents\\WhirlwindFX\\Effects. It runs in a locked-down frame with no internet and no access to your files, so effects that load scripts or images from the web won't draw.</div>
    <div class="faint small" style="margin-top:8px">SignalRGB's own built-in effects belong to SignalRGB. Import effects you made or that their authors share.</div>
    <label class="btn primary" style="margin-top:12px;display:inline-flex">Choose file<input type="file" id="fxfile" accept=".html,.htm" hidden></label>
  </div>` : ""}
  <div class="fxgrid">${cards || `<div class="faint small" style="padding:8px 2px">${cat === "fav" ? "Star an effect to keep it here and on the Lighting page." : "Nothing here yet."}</div>`}</div>
  <div class="fxnone faint small" hidden>No effect matches that search.</div>`;
}
function filterFx() {
  const q = (S.fxq || "").trim().toLowerCase();
  let shown = 0;
  $$(".fxcard").forEach((c) => { const ok = !q || c.dataset.q.includes(q); c.hidden = !ok; if (ok) shown++; });
  const none = $(".fxnone");
  if (none) none.hidden = !!shown || !q;
}

// An effect preview: one dot per light over a soft glow of the same colours.
function drawFx(cv, cols) {
  const f = fitCanvas(cv);
  if (!f) return;
  const { g, W, H } = f;
  g.clearRect(0, 0, W, H);
  const n = cols.length, pitch = W / n, r = Math.min(pitch * 0.34, H * 0.16);
  const grd = g.createLinearGradient(0, 0, W, 0);
  cols.forEach((c, i) => grd.addColorStop(n > 1 ? i / (n - 1) : 0, `rgba(${c[0] | 0},${c[1] | 0},${c[2] | 0},0.45)`));
  if ("filter" in g) g.filter = `blur(${Math.max(4, Math.round(H * 0.2))}px)`;
  g.fillStyle = grd;
  g.fillRect(0, H * 0.28, W, H * 0.44);
  if ("filter" in g) g.filter = "none";
  for (let i = 0; i < n; i++) {
    const c = cols[i], lit = Math.max(c[0], c[1], c[2]) > 12;
    g.fillStyle = lit ? `rgb(${c[0] | 0},${c[1] | 0},${c[2] | 0})` : "#262626";
    g.beginPath();
    g.arc(pitch * (i + 0.5), H / 2, r, 0, Math.PI * 2);
    g.fill();
  }
}

function pageScene() {
  const e = S.cfg.effect;
  const fx = quickFx().map((x) => `<div class="effect ${x.k === e.kind ? "on" : ""}" data-a="fx" data-k="${x.k}"><div class="n">${x.n}</div><div class="d">${x.d}</div>${strip("fx:" + x.k)}</div>`).join("");
  const controls = effectControls(e);

  const zones = devices().filter((d) => d.control === "Stream" && !d.error).flatMap((d) => d.zones.map((z) => ({ ...z, dev: d.name.replace(" (demo)", "") })));
  // Chips go where you dropped them. Ones you haven't placed yet get the first
  // row where they don't cover another chip.
  // What you just dragged is in S.cfg.zones before the engine reports it back,
  // so read that first; otherwise a dropped chip jumps back for a moment.
  const setOf = (z) => ({ ...z.settings, ...(S.cfg.zones[z.key] || {}) });
  const enabled = zones.filter((z) => setOf(z).enabled);
  const count = {}, seen = {};
  enabled.forEach((z) => (count[z.name] = (count[z.name] || 0) + 1));
  const label = (z) => (count[z.name] > 1 ? `${z.name} ${(seen[z.name] = (seen[z.name] || 0) + 1)}` : z.name);
  const placed = enabled.map((z) => {
    const st = setOf(z);
    const span = clamp(Number(st.span) || 0.1, 0.02, 1);
    const start = clamp(Number(st.start) || 0, 0, 1 - span);
    const r = Number(st.row);
    const row = Number.isFinite(r) && r >= 0 ? r : -1;
    return { z, span, start, row, label: label(z) };
  });
  // Chips you haven't moved yet get the first free row; moved ones stay put.
  const taken = [];
  const free = (lane, p) => !(taken[lane] || []).some(([a, b]) => p.start < b - 0.001 && p.start + p.span > a + 0.001);
  placed.filter((p) => p.row >= 0).forEach((p) => { const l = Math.round(p.row); taken[l] = [...(taken[l] || []), [p.start, p.start + p.span]]; });
  placed.filter((p) => p.row < 0).sort((a, b) => a.start - b.start).forEach((p) => {
    let lane = 0;
    while (!free(lane, p)) lane++;
    p.row = lane;
    taken[lane] = [...(taken[lane] || []), [p.start, p.start + p.span]];
  });
  // Room for one more row at the bottom to drop into.
  S.trackLanes = Math.ceil(Math.max(1, ...placed.map((p) => p.row + 1))) + 1;
  const chips = placed.map(({ z, span, start, row, label }) => `<div class="zone-chip" data-drag="${esc(z.key)}" style="left:calc(12px + (100% - 24px) * ${start});width:calc((100% - 24px) * ${span});top:${12 + row * 36}px;background:var(--zg-${cssId(z.key)}, #333)" title="${esc(z.dev)} · ${esc(z.name)}. Drag to move, drag an edge to resize, double-click to flash it."><span class="grip l" data-grip="l"></span>${esc(label)}<span class="grip r" data-grip="r"></span></div>`).join("");
  const presets = Object.keys(S.cfg.presets || {});
  return `
  <div class="page-head"><div><h1>Lighting</h1><p>One scene across every light in the PC.</p></div></div>
  ${conflictBanner()}
  <div class="grid" style="grid-template-columns: 1.35fr 1fr; align-items:start">
    <div class="card"><h3>Effects<span class="right"><button class="btn ghost sm" data-a="go" data-p="effects">All ${FX.length} effects</button></span></h3><div class="effects">${fx}</div>${(S.cfg.effect_favs || []).length ? "" : '<div class="faint small" style="margin-top:10px">Star effects in the library to pin them here.</div>'}</div>
    <div class="stack">
      <div class="card"><h3>Look<span class="right">${esc(fxInfo(e.kind).n)}</span></h3>${controls}</div>
      <div class="card"><h3>Scenes</h3>
        <div class="chips" style="margin-top:0">${presets.map((n) => `<span class="chip" data-a="preset" data-n="${esc(n)}">${esc(n)}</span>`).join("") || '<span class="faint small">Save the look as a scene to come back to it.</span>'}</div>
        <div class="row" style="margin-top:12px"><input class="text grow" id="presetName" placeholder="Name this scene"><button class="btn" data-a="savePreset">Save</button></div>
      </div>
    </div>
  </div>
  <div style="height:14px"></div>
  <div class="card"><h3>Sync line<span class="right">Drag a zone anywhere, drag its edges to resize, double-click to flash it</span></h3>
    <div class="faint small" style="margin:-4px 0 10px">A shorter zone squeezes the effect, so waves cross it faster. A longer one stretches it, so they cross slower.</div>
    <canvas class="strip tall" data-live="line"></canvas>
    <div class="track" id="track" style="height:${28 + (S.trackLanes || 1) * 36}px">${chips || '<div class="faint small" style="padding:22px">Streaming zones appear here once a board or WLED controller is found.</div>'}<div class="ruler"></div></div>
  </div>`;
}
const cssId = (k) => k.replace(/[^a-z0-9]/gi, "_");

// ------------------------------------------------------------------ pages: generic device (Aura, WLED)
function pageDevice(key) {
  const d = devices().find((x) => x.key === key);
  if (!d) return `<div class="empty"><b>Device not found</b>It may have been unplugged.</div>`;
  const zones = d.zones.map((z) => {
    const s = S.cfg.zones[z.key] || z.settings;
    return `<div class="card">
      <h3>${esc(z.name)}<span class="right">${d.control === "Stream" ? `<button class="btn ghost sm" data-a="identify" data-k="${esc(z.key)}" style="margin-right:10px">Flash it</button>` : ""}${toggle(s.enabled, "zone-en", `data-z="${esc(z.key)}"`)}</span></h3>
      ${strip("zone:" + z.key, "tall")}
      <div style="height:12px"></div>
      ${z.resizable ? slider("LED count", "zleds:" + z.key, s.leds || z.leds, 1, 200, 1, s.leds || z.leds) : `<div class="field"><label>LEDs</label><span class="muted">${z.leds} (read from the device)</span><span></span></div>`}
      ${slider("Position", "zstart:" + z.key, Math.round(s.start * 100), 0, 100, 1, Math.round(s.start * 100) + "%")}
      ${slider("Width", "zspan:" + z.key, Math.round(s.span * 100), 2, 100, 1, Math.round(s.span * 100) + "%")}
      <div class="field"><label>Reverse</label>${toggle(s.reverse, "zone-rev", `data-z="${esc(z.key)}"`)}<span></span></div>
    </div>`;
  }).join("");
  return `
  <div class="page-head"><div class="row"><div class="tile" style="padding:0;cursor:default"><div class="ico" style="width:44px;height:44px">${devIcon(d.kind)}</div></div><div><h1>${esc(d.name.replace(" (demo)", ""))}</h1><p>${esc(d.detail)}</p></div></div>
    <div class="right"><span class="status-pill"><span class="dot ${d.error ? "bad" : "good"}"></span>${d.error ? "Stopped" : "Live sync"}</span></div></div>
  ${conflictBanner()}
  ${d.error ? `<div class="banner bad" style="margin-bottom:14px"><div><b>Stopped</b><div class="muted">${esc(d.error)}. Retrying every 10 seconds.</div></div></div>` : ""}
  ${d.kind === "Motherboard" ? `<div class="banner info" style="margin-bottom:14px"><div><b>ARGB headers can't report their length</b><div class="muted">Set each header's LED count to what is plugged in. Too high is harmless; too low leaves LEDs dark. Close Armoury Crate's LightingService first or it will fight ArkSense.</div></div></div>` : ""}
  ${d.kind === "Nzxt" ? `<div class="banner info" style="margin-bottom:14px"><div><b>One app at a time on this controller</b><div class="muted">ArkSense read what is plugged into each channel from the controller itself. Quit NZXT CAM and turn this controller off in SignalRGB, or the fans will flicker between the apps. ArkSense only does its lighting. Fan speed on this controller stays where it is now.</div></div></div>` : ""}
  <div class="grid g2">${zones}</div>`;
}

// ------------------------------------------------------------------ pages: fans
function gauge(pct, label, sub) {
  const r = 38, c = 2 * Math.PI * r, off = c * (1 - clamp(pct, 0, 100) / 100);
  return `<div class="gauge"><svg width="92" height="92"><circle cx="46" cy="46" r="${r}" stroke="#262626" stroke-width="6" fill="none"/><circle cx="46" cy="46" r="${r}" stroke="var(--ink)" stroke-width="6" fill="none" stroke-linecap="round" stroke-dasharray="${c}" stroke-dashoffset="${off}"/></svg><div class="lbl"><div><b class="num">${label}</b><span>${sub}</span></div></div></div>`;
}
// Fan headers: your names and which ones show. A header with nothing plugged in reads 0 rpm and
// stays hidden until you choose otherwise. Display only: nothing here changes fan control.
const fanPrefs = (c) => (S.cfg.fan_channels || {})[String(c.index)] || {};
const fanLabel = (c) => fanPrefs(c).label || c.name.replace(/\?$/, "") || "Channel " + c.index;
const fanHidden = (c) => { const h = fanPrefs(c).hidden; return h != null ? h : !c.rpm; };
function setFanPrefs(index, fn) {
  S.cfg.fan_channels = S.cfg.fan_channels || {};
  const k = String(index);
  const p = { label: null, hidden: null, ...(S.cfg.fan_channels[k] || {}) };
  fn(p);
  S.cfg.fan_channels[k] = p;
  saveCfg();
}

function pageFans() {
  const f = S.st.fans;
  const k = f.status.kind;
  let banner = "";
  if (k === "NeedsAdmin") banner = `<div class="banner"><div class="grow"><b>Fan control needs admin rights</b><div class="muted">The PawnIO driver only answers to administrator processes. Lighting keeps working either way.</div></div><button class="btn primary" data-a="admin">Restart as admin</button></div>`;
  else if (k === "Unavailable") banner = `<div class="banner bad"><div><b>Fan chip not available</b><div class="muted">${esc(f.status.detail)}${/Nuvoton|Super I\/O/i.test(f.status.detail || "") ? " Fan control works on boards with a Nuvoton NCT6797D, NCT6798D or NCT6799D chip, which many ASUS boards have. Gigabyte boards use an ITE chip that ArkSense can't drive yet. Their fan speeds still show on the Sensors page." : ""}</div></div></div>`;
  else if (k === "MonitorOnly") banner = `<div class="banner info"><div><b>Reading only</b><div class="muted">${S.cfg.fan_control.enabled ? "Your curves aren't running yet: give each curve a sensor, or check the message below." : "The BIOS runs the fans. Turn on Fan curves from ArkSense below to set your own."}</div></div></div>`;
  else if (k === "Running" && f.dry_run) banner = `<div class="banner"><div><b>Simulating</b><div class="muted">Nothing is written to the fan chip until channels_checked = true in the fanctl config.</div></div></div>`;
  else if (k === "Disabled") banner = `<div class="banner info"><div><b>Fan control is off</b><div class="muted">Turn it on in Settings; it starts with the next launch.</div></div></div>`;
  const nice = { cpu_package: "CPU package", CPUTIN: "CPU socket", SYSTIN: "Motherboard" };
  const temps = f.temps.map(([n, t]) => `<div class="card"><h3>${I.thermo} ${esc(nice[n] || n)}</h3><div class="big num" style="color:${t >= 85 ? "var(--bad)" : t >= 70 ? "var(--warn)" : "var(--text)"}">${t.toFixed(0)}<small>°C</small></div>${n === "cpu_package" ? '<canvas class="spark" data-live="spark:cpu"></canvas>' : ""}</div>`).join("");
  const shown = f.channels.filter((c) => !fanHidden(c));
  const hidden = f.channels.filter((c) => fanHidden(c));
  const chans = shown.map((c) => {
    const editing = S.fanEdit === c.index;
    const title = editing
      ? `<input class="text" style="height:32px;width:100%" data-in="fanlabel:${c.index}" value="${esc(fanPrefs(c).label || "")}" placeholder="${esc(c.name.replace(/\?$/, ""))}" data-fanedit>`
      : `<div style="font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${esc(fanLabel(c))}</div>`;
    return `<div class="card fan">${gauge(c.duty, c.duty.toFixed(0) + "%", "duty")}<div class="grow">${title}<div class="faint small">${esc(c.name.replace(/\?$/, ""))}, channel ${c.index}</div><div class="num" style="margin-top:10px;font-size:17px">${c.rpm ? c.rpm + " rpm" : "0 rpm"}</div><div class="muted small">${c.target != null ? `Target ${c.target.toFixed(0)}% · ${esc(c.reason)}` : "BIOS control"}</div>
      <div class="fanacts">${editing ? `<button class="btn primary sm" data-a="fandone">Done</button>` : `<button class="btn ghost sm" data-a="fancurve" data-i="${c.index}">Curve</button><button class="btn ghost sm" data-a="fanrename" data-i="${c.index}">Rename</button><button class="btn ghost sm" data-a="fanhide" data-i="${c.index}">Hide</button>`}</div></div></div>`;
  }).join("");
  const hiddenRow = hidden.length ? `<div class="hiddenrow"><span class="muted">${hidden.length} hidden</span>${hidden.map((c) => `<button class="chip" data-a="fanshow" data-i="${c.index}" title="Show this header">${esc(fanLabel(c))}<span class="num faint" style="margin-left:8px">${c.rpm || 0} rpm</span></button>`).join("")}<span class="faint small">Headers reading 0 rpm stay hidden until you show them.</span></div>` : "";
  return `
  <div class="page-head"><div><h1>Fans & cooling</h1><p>Temperature curves on the board's fan chip, with fanctl's safety rules.</p></div>
    <div class="right">${k === "Running" ? `<span class="muted small">Hand fans back to the BIOS</span>${toggle(S.st.fans_paused, "fanpause")}` : ""}</div></div>
  ${banner ? banner + '<div style="height:14px"></div>' : ""}
  ${f.chip ? `<div class="faint small" style="margin:-6px 0 12px">${esc(f.chip)}</div>` : ""}
  ${temps ? `<div class="grid g3">${temps}</div><div style="height:14px"></div>` : ""}
  ${curveControlCard()}
  ${chans ? `<div class="grid fangrid">${chans}</div>` : ""}
  ${hiddenRow}
  ${S.curveCh ? curveEditor(S.curveCh) : ""}
  ${(f.warnings || []).map((w) => `<div class="banner" style="margin-top:14px"><div class="muted">${esc(w)}</div></div>`).join("")}
  <div class="card" style="margin-top:14px"><h3>Safety rules</h3><div class="muted" style="line-height:1.7">Pumps never below 50% · fans never below 20% unless allowed · every fan to 100% at the critical temperature · a lost sensor sends its fan to 100% · fans go back to the BIOS on exit, crash or log-off. Close Armoury Crate and AI Suite, or they will keep taking the fans back.</div></div>`;
}

function fanSettingsCard() {
  const chans = S.st.fans.channels || [];
  if (!chans.length) return "";
  const rows = chans.map((c) => `<div class="srow"><div class="t" style="flex:0 0 auto;width:96px"><b class="num" style="font-weight:400">${esc(c.name.replace(/\?$/, ""))}</b><span class="num">${c.rpm || 0} rpm</span></div><input class="text grow" data-in="fanlabel:${c.index}" value="${esc(fanPrefs(c).label || "")}" placeholder="Name, e.g. Radiator (3 fans)">${toggle(!fanHidden(c), "fanvis", `data-i="${c.index}" title="Show on the Fans page"`)}</div>`).join("");
  return `<div class="card rows"><h3 style="margin-top:14px">Fan headers<span class="right">Name them and pick which ones show</span></h3>${rows}</div>`;
}

// ------------------------------------------------------------------ fan curves
const fc = () => S.cfg.fan_control;
const curveFor = (i) => {
  const k = String(i);
  fc().channels[k] = fc().channels[k] || { mode: "bios", pump: false, sensors: [], points: [[30, 25], [50, 40], [70, 70], [85, 100]], hysteresis_c: 3, fixed_duty: 50, min_duty: null, allow_stop: false };
  return fc().channels[k];
};
const CURVE_PRESETS = {
  Quiet: [[30, 20], [55, 30], [70, 55], [85, 100]],
  Balanced: [[30, 25], [50, 40], [70, 70], [85, 100]],
  Performance: [[30, 40], [45, 60], [60, 85], [75, 100]],
};
function tempReadings() {
  return (S.sens?.readings || []).filter((r) => r.kind === "temperature");
}
function readingName(id) {
  const r = (S.sens?.readings || []).find((x) => x.id === id);
  return r ? `${sensLabel(r)} (${r.device})` : id;
}
function curveControlCard() {
  const c = fc();
  return `<div class="card curvectl">
    <div class="row">
      <div class="grow"><b>Fan curves from ArkSense</b><div class="faint small">Any sensor can drive any header, the GPU included. ${esc(S.st.fan_source ? "Now running: " + S.st.fan_source + "." : "")}</div></div>
      ${toggle(c.enabled, "fcen")}
    </div>
    ${c.enabled ? `<div class="sep"></div>
    <div class="row"><div class="grow"><b>I've checked which header is which</b><div class="faint small">Until you turn this on, curves are only simulated and nothing is written to the fans. Check that each name matches the fan that slows down when its header drops.</div></div>${toggle(c.headers_checked, "fcchk")}</div>
    <div style="height:10px"></div>${slider("Critical temperature", "fccrit", c.critical_temp_c, 60, 105, 1, c.critical_temp_c + " °C")}
    <div class="faint small">At this temperature every controlled fan goes to 100%. A fan whose sensor stops reading goes to 100% after 3 seconds. Pumps never go below 50%.</div>` : ""}
  </div>`;
}
function curveSvg(i) {
  const c = curveFor(i);
  const W = 560, H = 260, L = 44, B = 30, T = 12, R = 14;
  const x = (t) => L + ((t - 20) / 90) * (W - L - R);
  const y = (d) => T + (1 - d / 100) * (H - T - B);
  let grid = "";
  for (let t = 20; t <= 110; t += 10) grid += `<line x1="${x(t)}" x2="${x(t)}" y1="${T}" y2="${H - B}" stroke="#1f1f1f"/><text x="${x(t)}" y="${H - 10}" fill="#646464" font-size="10" font-family="Space Mono" text-anchor="middle">${t}°</text>`;
  for (let d = 0; d <= 100; d += 25) grid += `<line x1="${L}" x2="${W - R}" y1="${y(d)}" y2="${y(d)}" stroke="#1f1f1f"/><text x="${L - 8}" y="${y(d) + 3}" fill="#646464" font-size="10" font-family="Space Mono" text-anchor="end">${d}%</text>`;
  const pts = c.points;
  const path = [[20, pts[0][1]], ...pts, [110, pts[pts.length - 1][1]]].map(([t, d], k) => `${k ? "L" : "M"}${x(t).toFixed(1)},${y(d).toFixed(1)}`).join("");
  const cur = c.sensors.map((id) => (S.sens?.readings || []).find((r) => r.id === id)?.value).filter((v) => v != null);
  const now = cur.length ? Math.max(...cur) : null;
  let nowMark = "";
  if (now != null) {
    const t = clamp(now, 20, 110);
    let d = pts[0][1];
    for (let k = 0; k < pts.length; k++) if (t >= pts[k][0]) d = k + 1 < pts.length && t < pts[k + 1][0] ? pts[k][1] + ((t - pts[k][0]) / (pts[k + 1][0] - pts[k][0])) * (pts[k + 1][1] - pts[k][1]) : pts[k][1];
    nowMark = `<line x1="${x(t)}" x2="${x(t)}" y1="${T}" y2="${H - B}" stroke="#e10600" stroke-dasharray="2 3"/><circle cx="${x(t)}" cy="${y(d)}" r="4" fill="#e10600"/><text x="${x(t) + 6}" y="${T + 10}" fill="#e10600" font-size="10" font-family="Space Mono">${now.toFixed(0)}°</text>`;
  }
  const dots = pts.map(([t, d], k) => `<circle cx="${x(t)}" cy="${y(d)}" r="7" fill="#f4f4f4" stroke="#000" stroke-width="3" data-pt="${k}" style="cursor:grab"><title>${t.toFixed(0)}° → ${d.toFixed(0)}%</title></circle>`).join("");
  return `<svg id="curveSvg" viewBox="0 0 ${W} ${H}" width="100%" style="max-width:${W}px;display:block;touch-action:none" data-i="${i}">${grid}<path d="${path}" fill="none" stroke="#f4f4f4" stroke-width="2"/>${nowMark}${dots}</svg>`;
}
function curveEditor(i) {
  const ch = S.st.fans.channels.find((c) => c.index === i);
  const c = curveFor(i);
  const seg = (a, cur, opts) => `<div class="seg">${opts.map(([v, l]) => `<button class="${v === cur ? "on" : ""}" data-a="${a}" data-v="${v}">${l}</button>`).join("")}</div>`;
  const temps = tempReadings();
  const opts = temps.map((r) => `<option value="${esc(r.id)}">${esc(sensLabel(r))}, ${esc(r.device)} (${r.value.toFixed(0)} °C)</option>`).join("");
  const chosen = c.sensors.map((id) => `<span class="chip on" data-a="fcunsensor" data-id="${esc(id)}" title="Remove">${esc(readingName(id))} ×</span>`).join("");
  const floor = c.pump ? 50 : c.allow_stop ? 0 : 20;
  return `<div class="card curveed">
    <h3>Curve for ${esc(ch ? fanLabel(ch) : "header " + i)}<span class="right"><button class="btn ghost sm" data-a="fcclose">Close</button></span></h3>
    <div class="row" style="flex-wrap:wrap;gap:10px">${seg("fcmode", c.mode, [["bios", "BIOS"], ["fixed", "Fixed"], ["curve", "Curve"]])}${seg("fcpump", c.pump ? "1" : "0", [["0", "Fan"], ["1", "Pump"]])}</div>
    ${c.mode === "curve" ? `
      <div class="curvegrid">
        <div>${curveSvg(i)}<div class="faint small" style="margin-top:8px">Drag a point to move it. Double-click the graph to add one, right-click a point to remove it.</div></div>
        <div class="stack">
          <div><div class="muted small" style="margin-bottom:8px">Follows the hottest of</div><div class="chips">${chosen || '<span class="faint small">No sensor yet: pick one below.</span>'}</div>
            <select class="text" style="width:100%;margin-top:10px" data-in="fcsensor"><option value="">Add a sensor…</option>${opts}</select>
            ${temps.length ? "" : '<div class="faint small" style="margin-top:6px">No temperatures yet. Turn on a source on the Sensors page.</div>'}</div>
          <div class="chips">${Object.keys(CURVE_PRESETS).map((n) => `<span class="chip" data-a="fcpreset" data-v="${n}">${n}</span>`).join("")}</div>
          ${slider("Hysteresis", "fchyst", c.hysteresis_c, 0, 10, 0.5, c.hysteresis_c + " °C")}
          <div class="faint small">Fans only slow down once the temperature drops this far, so they don't keep speeding up and down.</div>
          ${slider("Lowest speed", "fcmin", c.min_duty ?? (c.pump ? 70 : 25), floor, 100, 1, (c.min_duty ?? (c.pump ? 70 : 25)) + "%")}
        </div>
      </div>` : c.mode === "fixed" ? `<div style="margin-top:16px">${slider("Speed", "fcfixed", c.fixed_duty, c.pump ? 50 : 20, 100, 1, c.fixed_duty + "%")}</div>` : `<div class="muted" style="margin-top:14px">The BIOS keeps this header, as set in its Q-Fan settings.</div>`}
  </div>`;
}
function redrawCurve() {
  const el = $("#curveSvg");
  if (el) el.outerHTML = curveSvg(Number(el.dataset.i));
}

// ------------------------------------------------------------------ pages: sensors
const KIND_NAMES = { temperature: "Temperature", fan: "Fan", load: "Load", clock: "Clock", power: "Power", voltage: "Voltage", current: "Current", data: "Data", other: "Other" };
const sensPrefs = (id) => (S.cfg.sensors || {})[id] || {};
const sensLabel = (r) => sensPrefs(r.id).label || r.label;
const sensHidden = (r) => !!sensPrefs(r.id).hidden;
const sensLogged = (r) => sensPrefs(r.id).log !== false;
const alertFor = (id) => (S.cfg.alerts || []).find((a) => a.sensor === id);
function setSensPrefs(id, fn) {
  S.cfg.sensors = S.cfg.sensors || {};
  const p = { label: null, hidden: null, log: null, ...(S.cfg.sensors[id] || {}) };
  fn(p);
  S.cfg.sensors[id] = p;
  saveCfg();
}
async function loadSensors() {
  try { S.sens = await invoke("sensors_state"); S.sensStamp = Date.now(); } catch (e) { /* not ready */ }
}
const fmtVal = (v, unit) => {
  const d = Math.abs(v) >= 100 || unit === "RPM" || unit === "MHz" ? 0 : Math.abs(v) >= 10 ? 1 : 2;
  return `${v.toFixed(d)}<small>${esc(unit)}</small>`;
};
function pageSensors() {
  if (!S.sens) { loadSensors().then(() => S.page === "sensors" && render()); return `<div class="empty"><b>Reading sensors…</b></div>`; }
  const q = (S.sensQuery || "").toLowerCase();
  const all = S.sens.readings;
  const hiddenCount = all.filter(sensHidden).length;
  const rows = all.filter((r) => (S.showHidden || !sensHidden(r)) && (!q || `${sensLabel(r)} ${r.label} ${r.device} ${r.kind} ${r.source}`.toLowerCase().includes(q)));
  const groups = [];
  for (const r of rows) {
    const k = r.source + "\u0000" + r.device;
    let g = groups.find((x) => x.k === k);
    if (!g) groups.push((g = { k, source: r.source, device: r.device, items: [] }));
    g.items.push(r);
  }
  const lg = S.sens.log;
  const interval = S.cfg.sensor_log_interval_s || 1;
  const logIds = all.filter((r) => !sensHidden(r) && sensLogged(r)).map((r) => r.id);
  const logBar = `<div class="card logbar">
    <div class="row">
      <button class="btn ${lg.active ? "" : "primary"}" data-a="slog">${lg.active ? '<span class="rec"></span> Stop logging' : "Start logging"}</button>
      <div class="seg">${[1, 2, 5, 10].map((v) => `<button class="${v === interval ? "on" : ""}" data-a="slogint" data-v="${v}" ${lg.active ? "disabled" : ""}>${v} s</button>`).join("")}</div>
      <span class="grow muted small">${lg.active ? `Writing ${lg.columns} readings, ${lg.rows} rows so far` : `${logIds.length} readings will be logged. Untick a row's dot to leave it out.`}</span>
      <button class="btn ghost" data-a="slogdir">Open folder</button>
    </div>
    ${lg.path ? `<div class="num faint small" style="margin-top:10px;user-select:text">${esc(lg.path)}</div>` : ""}
  </div>`;
  const srcs = S.sens.sources.map((x) => `<span class="srcchip" title="${esc(x.detail)}"><span class="dot ${x.ok ? "good" : ""}"></span>${esc(x.name)}<span class="faint">${x.ok ? esc(x.detail) : "off"}</span></span>`).join("");
  const offHelp = S.sens.sources.filter((x) => !x.ok).map((x) => `<div class="faint small"><b style="color:var(--muted);font-weight:600">${esc(x.name)}:</b> ${esc(x.detail)}</div>`).join("");
  const cards = groups.map((g) => `<div class="card sgroup"><h3>${esc(g.device || g.source)}<span class="right">${esc(g.source)}</span></h3>
    ${g.items.map((r) => {
      const editing = S.sensEdit === r.id;
      const name = editing ? `<input class="text" style="height:30px" data-in="slabel:${esc(r.id)}" value="${esc(sensPrefs(r.id).label || "")}" placeholder="${esc(r.label)}" data-sensedit>` : `<span class="sname" data-a="sedit" data-id="${esc(r.id)}" title="Click to rename">${esc(sensLabel(r))}</span>`;
      return `<div class="srow2 ${sensHidden(r) ? "dim" : ""}">
        <button class="logdot ${sensLogged(r) ? "on" : ""}" data-a="slogone" data-id="${esc(r.id)}" title="${sensLogged(r) ? "In the log" : "Left out of the log"}"></button>
        <span class="skind">${KIND_NAMES[r.kind] || r.kind}</span>${name}
        <canvas class="hist" data-live="hist:${esc(r.id)}"></canvas>
        <span class="sval num">${fmtVal(r.value, r.unit)}</span>
        <span class="smm num faint">${r.min.toFixed(r.min >= 100 ? 0 : 1)} / ${r.max.toFixed(r.max >= 100 ? 0 : 1)}</span>
        <button class="pin ${S.cfg.overlay.sensors.includes(r.id) ? "on" : ""}" data-a="spin" data-id="${esc(r.id)}" title="Show in the in-game overlay">${S.cfg.overlay.sensors.includes(r.id) ? "In overlay" : "Overlay"}</button>
        ${S.alertEdit === r.id ? `<input class="text alertin" type="number" data-in="alert:${esc(r.id)}" value="${alertFor(r.id)?.above ?? ""}" placeholder="Limit" data-alertedit>` : `<button class="pin ${alertFor(r.id) ? "on" : ""}" data-a="salert" data-id="${esc(r.id)}" title="Warn me above a limit">${alertFor(r.id) ? "Alert " + alertFor(r.id).above : "Alert"}</button>`}
        <button class="btn ghost sm" data-a="shide" data-id="${esc(r.id)}">${sensHidden(r) ? "Show" : "Hide"}</button>
      </div>`;
    }).join("")}</div>`).join("");
  return `
  <div class="page-head"><div><h1>Sensors</h1><p>Every temperature, fan, load, clock, power and voltage reading ArkSense can find.</p></div>
    <div class="right"><input class="text" style="width:260px" id="sensQ" data-in="sensq" placeholder="Search sensors" value="${esc(S.sensQuery || "")}"></div></div>
  ${logBar}
  <div class="srcs">${srcs}${hiddenCount ? `<button class="btn ghost sm" data-a="sshowhidden">${S.showHidden ? "Hide" : "Show"} ${hiddenCount} hidden</button>` : ""}</div>
  ${offHelp ? `<div class="offhelp">${offHelp}</div>` : ""}
  <div class="sgrid">${cards || `<div class="card empty"><b>${q ? "Nothing matches that search" : "No readings yet"}</b>${q ? "Try a part name, like CPU or GPU." : "Turn on one of the sources above."}</div>`}</div>`;
}

// ------------------------------------------------------------------ pages: profiles
function addProgram(name, value) {
  const v = String(value || "").trim().toLowerCase();
  if (!v) return;
  const p = S.cfg.profiles.find((x) => x.name === name);
  if (p && !p.programs.includes(v)) p.programs.push(v);
  S.progFor = null;
  saveCfg(true);
}
function pageProfiles() {
  const c = S.cfg;
  const active = S.st.active_profile;
  const cards = c.profiles.map((p) => {
    const fx = EFFECTS.find((x) => x[0] === p.effect.kind)?.[1] || p.effect.kind;
    const picking = S.progFor === p.name;
    return `<div class="card prof ${p.name === active ? "on" : ""}">
      <div class="row"><div class="grow"><div class="pname">${esc(p.name)}${p.name === active ? '<span class="dot live" style="margin-left:10px"></span>' : ""}</div>
        <div class="faint small">${esc(fx)} lighting, ${p.fan_control ? "its own fan curves" : "fans left as they are"}${c.default_profile === p.name ? ", used when no listed program runs" : ""}</div></div>
        <button class="btn ${p.name === active ? "" : "primary"}" data-a="profon" data-n="${esc(p.name)}">${p.name === active ? "On now" : "Turn on"}</button></div>
      <div class="sep"></div>
      <div class="muted small" style="margin-bottom:8px">Turns on when any of these run</div>
      <div class="chips">${p.programs.map((x) => `<span class="chip on" data-a="progrm" data-n="${esc(p.name)}" data-v="${esc(x)}" title="Remove">${esc(x)} ×</span>`).join("")}
        ${picking ? "" : `<button class="btn ghost sm" data-a="progpick" data-n="${esc(p.name)}">Add a program</button>`}</div>
      ${picking ? `<div class="row" style="margin-top:10px"><input class="text grow" data-prog="${esc(p.name)}" list="progs" placeholder="Program file, e.g. cs2.exe, then Enter"><datalist id="progs">${(S.progList || []).map((x) => `<option value="${esc(x)}">`).join("")}</datalist></div><div class="faint small" style="margin-top:6px">The list suggests programs running now.</div>` : ""}
      <div class="row" style="margin-top:14px"><button class="btn ghost sm" data-a="profupdate" data-n="${esc(p.name)}">Save current setup into it</button>
        ${c.default_profile === p.name ? "" : `<button class="btn ghost sm" data-a="profdefault" data-n="${esc(p.name)}">Use as default</button>`}
        <div class="grow"></div><button class="btn danger sm" data-a="profdel" data-n="${esc(p.name)}">Delete</button></div>
    </div>`;
  }).join("");
  return `
  <div class="page-head"><div><h1>Profiles</h1><p>Your lighting and fan curves together. A profile can turn on by itself when a game starts.</p></div>
    <div class="right"><span class="muted small">Switch automatically</span>${toggle(c.profile_auto, "profauto")}</div></div>
  <div class="card" style="margin-bottom:12px"><div class="row"><input class="text grow" id="profName" placeholder="Name, e.g. Quiet work or Gaming"><span class="muted small">Include fan curves</span><button class="toggle ${c.fan_control.enabled ? "on" : ""}" id="profFans" data-a="proffans"></button><button class="btn primary" data-a="profsave">Save current setup</button></div>
    <div class="faint small" style="margin-top:10px">Saves the lighting you have on now${c.fan_control.enabled ? " and your fan curves" : ""} as a profile. Saving with a name that exists updates it.</div></div>
  <div class="grid g2" style="align-items:start">${cards || `<div class="card empty" style="grid-column:1/-1"><b>No profiles yet</b>Set up the lighting and fans you want, then save them here.</div>`}</div>`;
}

// ------------------------------------------------------------------ pages: mouse
const MOUSE_BUTTONS = [["back", "Back side button"], ["forward", "Forward side button"], ["middle", "Middle button"]];
function stepsText(steps) {
  return steps.map((x) => `${x.down ? "↓" : "↑"} ${x.name || "key " + x.vk}`).join("  ");
}
function pageMouse() {
  const m = S.cfg.mouse;
  const f = S.mouseFound;
  const stages = m.dpis.map((d, i) => `<div class="stage ${m.active_stage === i + 1 ? "on" : ""}">
      <button class="stagepick" data-a="mstage" data-v="${i + 1}" title="Use this stage">${i + 1}</button>
      <input class="text num" type="number" min="100" max="18000" step="100" data-in="mdpi:${i}" value="${d}">
    </div>`).join("");
  const r1 = `<div class="card">
    <h3>${esc(f ? f.name.replace(" (demo)", "") : "Attack Shark R1")}<span class="right">${f ? (f.wired ? "Cable" : "2.4 GHz receiver") + (S.st.demo ? ", demo" : "") : "Not connected"}</span></h3>
    ${f && f.receiver_shared ? `<div class="banner warn" style="margin-bottom:14px"><div><b>These settings are for the Attack Shark R1</b><div class="muted">The R1 and the X11 use the same receiver, so ArkSense can't tell which mouse is on it. If yours is an X11, don't send these: plug the X11 in with its cable and its light shows up as its own device.</div></div></div>` : ""}
    <div class="muted small" style="margin-bottom:8px">DPI stages: the mouse's DPI button steps through them. Pick the one it starts on.</div>
    <div class="stages">${stages}</div>
    <div class="sep"></div>
    <div class="field"><label>Polling rate</label><div class="seg">${[125, 250, 500, 1000].map((v) => `<button class="${v === m.polling_hz ? "on" : ""}" data-a="mpoll" data-v="${v}">${v} Hz</button>`).join("")}</div><span></span></div>
    ${slider("Debounce", "mdeb", m.debounce_ms, 4, 50, 2, m.debounce_ms + " ms")}
    ${slider("Sleep after", "msleep", m.sleep_s, 0.5, 30, 0.5, m.sleep_s + " s")}
    ${slider("Deep sleep after", "mdeep", m.deep_sleep_min, 1, 60, 1, m.deep_sleep_min + " min")}
    <div class="srow"><div class="t"><b>Angle snapping</b><span>Straightens small wobbles in lines. Most players leave it off.</span></div>${toggle(m.angle_snap, "msnap")}</div>
    <div class="srow"><div class="t"><b>Ripple control</b><span>Smooths sensor jitter at very high DPI, with a little delay.</span></div>${toggle(m.ripple_control, "mripple")}</div>
    <div class="row" style="margin-top:14px"><button class="btn primary" data-a="mapply" ${f ? "" : "disabled"}>${I.save} Send to mouse</button><span class="faint small grow">The R1 doesn't report its settings back, so this page shows what ArkSense last sent. Lift-off distance isn't known for the R1 yet.</span></div>
  </div>`;
  const binds = MOUSE_BUTTONS.map(([k, label]) => {
    const steps = m.buttons[k] || [];
    const rec = S.mrec === k;
    return `<div class="srow"><div class="t"><b>${label}</b><span class="${steps.length ? "num" : ""}">${rec ? "Recording: press the keys, then Stop" : steps.length ? esc(stepsText(steps)) : "Does its usual job"}</span></div>
      <button class="btn ${rec ? "recording" : ""}" data-a="mrecbtn" data-v="${k}"><span class="rec"></span>${rec ? "Stop" : steps.length ? "Record again" : "Record"}</button>
      ${steps.length && !rec ? `<button class="btn ghost" data-a="mclearbtn" data-v="${k}">Clear</button>` : ""}</div>`;
  }).join("");
  const lit = devices().filter((x) => x.kind === "Mouse");
  const litCards = lit.map((x) => `<div class="card"><h3>${esc(x.name)}<span class="right">Light</span></h3><div class="muted small" style="line-height:1.7">${esc(x.detail || "")}<br>Its light follows your scene on the Lighting page, using the mouse's own effects.</div><div class="row" style="margin-top:12px"><button class="btn" data-a="go" data-p="dev:${esc(x.key)}">Open its light settings</button></div></div>`).join("");
  const mm = missingDevs().filter((x) => x.kind === "Mouse").map(missingCard).join("");
  const left = f ? r1 : `<div class="stack">${mm}${litCards}${litCards || mm ? "" : `<div class="card"><h3>Mouse settings</h3><div class="muted small" style="line-height:1.7">DPI and polling: Attack Shark R1, on its cable or receiver.<br>Light: Attack Shark X11, on its USB cable.<br>Other mice can light up through OpenRGB, if OpenRGB supports them. Button macros on the right work on any mouse.</div></div>`}</div>`;
  return `
  <div class="page-head"><div><h1>Mouse</h1><p>Settings for mice ArkSense has its own driver for, and key macros on the buttons of any mouse.</p></div></div>
  <div class="grid g2" style="align-items:start">
    ${left}
    <div class="card rows"><h3 style="margin-top:14px">Buttons and macros<span class="right">Any mouse</span></h3>
      ${binds}
      <div class="faint small" style="padding:4px 0 16px;line-height:1.6">A bound button plays its keys instead of its usual job, while ArkSense runs. Some online games don't allow macros, so check the game's rules before using one there.</div>
    </div>
  </div>`;
}

// ------------------------------------------------------------------ pages: settings
function pageSettings() {
  const c = S.cfg;
  const row = (t, d, ctl) => `<div class="srow"><div class="t"><b>${t}</b><span>${d}</span></div>${ctl}</div>`;
  const seg = (a, cur, opts) => `<div class="seg">${opts.map(([v, l]) => `<button class="${v === cur ? "on" : ""}" data-a="${a}" data-v="${v}">${l}</button>`).join("")}</div>`;
  const wled = (c.wled || []).map((w, i) => row(esc(w.host), "WLED controller", `<div class="row">${toggle(w.enabled, "wled-en", `data-i="${i}"`)}<button class="btn ghost" data-a="wled-rm" data-i="${i}">Remove</button></div>`)).join("");
  return `
  <div class="page-head"><div><h1>Settings</h1><p>Everything is saved as you change it.</p></div></div>
  <div class="grid g2" style="align-items:start">
    <div class="stack">
      <div class="card rows"><h3 style="margin-top:14px">General</h3>
        ${row("Start with Windows", "Opens in the tray at log-on and puts your last lighting back. Turn it on from an admin window to include fans.", toggle(S.autostart, "autostart"))}
        ${row("Start hidden", "Open to the tray, not the window.", toggle(c.start_minimized, "cfg", 'data-k="start_minimized"'))}
        ${row("Fan control", "Runs fanctl inside ArkSense. Takes effect next start.", toggle(c.fans_enabled, "cfg", 'data-k="fans_enabled"'))}
        ${row("Check for updates", S.update && S.update.error ? "Couldn't check just now: " + S.update.error : S.update && S.update.latest ? (S.update.newer ? "ArkSense " + S.update.latest + " is out." : "You have the newest version (" + S.update.current + ").") : "Looks on GitHub for a newer ArkSense now and then. Nothing is downloaded by itself.", toggle(c.check_updates, "cfg", 'data-k="check_updates"'))}
      </div>
      <div class="card rows"><h3 style="margin-top:14px">When ArkSense quits</h3>
        ${row("Lights", "What each device shows after ArkSense closes.", seg("exit", c.on_exit, [["hardware_rainbow", "Own effects"], ["keep_color", "Keep colour"], ["off", "Off"]]))}
      </div>
    </div>
    <div class="stack">
      <div class="card rows"><h3 style="margin-top:14px">Performance</h3>
        <div class="srow" style="display:block">${slider("Frame rate", "fps", c.fps, 10, 60, 1, c.fps + " fps")}<div class="faint small" style="margin-top:6px">30 fps looks smooth on fans and strips; lower it to use even less CPU.</div></div>
        <div class="srow" style="display:block">${slider("Keyboard updates", "kbgap", c.keyboard.min_write_interval_ms / 1000, 1, 30, 1, c.keyboard.min_write_interval_ms / 1000 + " s")}<div class="faint small" style="margin-top:6px">Shortest gap between keyboard colour changes for live scenes like CPU temperature.</div></div>
      </div>
      <div class="card rows"><h3 style="margin-top:14px">WLED controllers</h3>
        ${wled}
        <div class="srow"><input class="text grow" id="wledHost" placeholder="ESP32 IP address, e.g. 192.168.1.60"><button class="btn" data-a="wled-add">Add</button></div>
      </div>
      ${setupCard()}
      ${fanSettingsCard()}
      <div class="card rows"><h3 style="margin-top:14px">In-game overlay</h3>
        <div class="srow"><div class="t"><b>Show or hide</b><span>Press <span class="num">${esc(S.cfg.overlay.hotkey)}</span> in any game. It's a normal always-on-top window, nothing is injected into the game. Works with games in borderless or windowed mode.</span></div><button class="btn" data-a="ovshow">Show now</button></div>
        <div class="srow"><div class="t"><b>Corner</b><span>${S.cfg.overlay.sensors.length} readings chosen. Pick them with Overlay on the Sensors page.</span></div>
          <div class="seg">${[["top-left", "Top left"], ["top-right", "Top right"], ["bottom-left", "Bottom left"], ["bottom-right", "Bottom right"]].map(([v, l]) => `<button class="${v === S.cfg.overlay.corner ? "on" : ""}" data-a="ovcorner" data-v="${v}">${l}</button>`).join("")}</div></div>
      </div>
      <div class="card"><h3>About</h3><div class="muted" style="line-height:1.7">ArkSense ${esc(S.st.version)} · Rust core, system WebView window.<br>Keyboard protocol from Sharkfin's public docs, Aura protocol from OpenRGB's. No code copied; see CREDITS.md.</div>
        <div class="row" style="margin-top:12px"><button class="btn" data-a="rescan">${I.refresh} Scan for devices</button></div></div>
    </div>
  </div>`;
}

// Setup: PawnIO for fans and sensors, and the built-in OpenRGB.
function setupCard() {
  const st = S.setup?.status;
  if (!st) { loadSetup(); return `<div class="card"><h3>Setup</h3><div class="faint small">Checking…</div></div>`; }
  const row = (t, d, ctl) => `<div class="srow"><div class="t"><b>${t}</b><span>${d}</span></div>${ctl}</div>`;
  const busy = S.setupBusy;
  const pawn = { Installed: "Installed.", NeedsAdmin: "Installed. Fans and board sensors need ArkSense running as admin.", Missing: "Not installed. Fan control and the CPU and board sensors need it.", Unknown: "Couldn't tell." }[st.pawnio] || st.pawnio;
  const pawnBtn = st.pawnio === "Missing" && st.pawnio_setup_bundled ? `<button class="btn primary" data-a="setupinst" data-c="pawnio" ${busy ? "disabled" : ""}>Install</button>` : `<span class="dot ${st.pawnio === "Missing" ? "warn" : "live"}"></span>`;
  const orgbLine = !st.openrgb_installed ? `Not downloaded. Lights RAM and the many brands ArkSense has no driver for.` : S.setup.builtin_running ? `OpenRGB ${esc(st.openrgb_version)} is running in the background.` : st.openrgb_running ? `Another OpenRGB is already running; ArkSense uses that one.` : `Downloaded. It starts with ArkSense.`;
  const orgbBtn = !st.openrgb_installed ? `<button class="btn primary" data-a="setupinst" data-c="openrgb" ${busy ? "disabled" : ""}>Download</button>` : toggle(S.cfg.openrgb.builtin, "orgb-builtin");
  return `<div class="card rows"><h3 style="margin-top:14px">Setup<span class="right">Drivers and add-ons</span></h3>
    ${row("PawnIO driver", pawn, pawnBtn)}
    ${row("PawnIO modules", st.modules ? "LpcIO and IntelMSR are in place." : "Missing from the modules folder beside arksense.exe. Reinstall ArkSense.", `<span class="dot ${st.modules ? "live" : "warn"}"></span>`)}
    ${row("Built-in OpenRGB", orgbLine, orgbBtn)}
    ${row("Use OpenRGB's devices", "RAM, graphics cards, coolers and mice ArkSense has no driver for.", toggle(S.cfg.openrgb.enabled, "orgb-en"))}
    <div class="srow" style="display:block"><div class="row"><span class="dot ${/^Connected/.test(S.st.engine.openrgb || "") ? "live" : ""}"></span><span class="grow small">${esc(S.st.engine.openrgb || "Not checked yet.")}</span><button class="btn" data-a="rescan">${I.refresh} Check again</button></div></div>
    ${S.setup.message ? `<div class="faint small" style="padding:10px 0 4px">${esc(S.setup.message)}</div>` : ""}
    ${st.elevated ? "" : `<div class="faint small" style="padding:10px 0 4px">Fan control, the CPU and board sensors and RAM lighting need ArkSense running as admin. Use Restart as admin on the Fans page.</div>`}
    ${st.openrgb_installed ? `<div class="srow"><div class="t"><b>RAM not lighting up?</b><span>OpenRGB reads RAM over SMBus, which needs admin, PawnIO, and Armoury Crate's LightingService stopped. Its log says why when it can't.</span></div><button class="btn ghost" data-a="orgblogs">Open OpenRGB's log</button></div>` : ""}
  </div>`;
}
async function loadSetup() {
  S.setup = await invoke("setup_status").catch(() => null);
  if (S.page === "settings") render();
}

// Hardware scan: everything with lights, and what drives it.
const SCAN_GROUPS = [["arksense", "Driven by ArkSense", "live"], ["openrgb", "Driven through OpenRGB", "live"], ["maybe", "OpenRGB may support these", "warn"], ["unsupported", "Not supported yet", ""]];
function pageScan() {
  if (!S.scan) { invoke("hardware_scan").then((v) => { S.scan = v; render(); }).catch(() => { S.scan = []; render(); }); }
  const list = S.scan || [];
  const groups = SCAN_GROUPS.map(([k, title, dot]) => {
    const items = list.filter((f) => f.status === k);
    if (!items.length) return "";
    return `<div class="card rows"><h3 style="margin-top:14px">${title}<span class="right">${items.length}</span></h3>${items.map((f, i) => `<div class="srow"><span class="dot ${dot}"></span><div class="t grow"><b>${esc(f.name)}</b><span>${esc([f.vendor, f.usb_id, f.note].filter(Boolean).join(" · "))}</span></div>${k === "unsupported" || k === "maybe" ? `<button class="btn ghost" data-a="scancopy" data-i="${list.indexOf(f)}">Copy details</button>` : ""}</div>`).join("")}</div>`;
  }).join("");
  const orgbOff = list.some((f) => f.status === "maybe");
  return `<div class="page-head"><div><h1>Hardware scan</h1><p>Everything that may have lights, and what drives it.</p></div><div class="right"><button class="btn" data-a="rescanhw">${I.refresh} Scan again</button></div></div>
  ${orgbOff ? `<div class="banner info" style="margin-bottom:14px"><div class="grow"><b>Some of these may work through OpenRGB</b><div class="muted">Download the built-in OpenRGB in Settings, Setup. ArkSense runs it in the background and checks again.</div></div><button class="btn" data-a="go" data-p="settings">Open Setup</button></div>` : ""}
  ${S.scan ? groups || `<div class="empty"><b>Nothing with lights was found</b>Plug devices in by USB and press Scan again.</div>` : `<div class="empty"><b>Scanning…</b></div>`}`;
}

// ------------------------------------------------------------------ keyboard page
const KB_MODES = [
  [1, "Static"], [2, "Breathing"], [3, "Spectrum"], [4, "Wave", ["Right", "Left", "Down", "Up"]], [5, "Ripple"], [6, "Starlight"],
  [7, "Flow", ["Zigzag", "Spiral"]], [8, "Reactive"], [9, "Layers"], [10, "Sine"], [11, "Spring", ["Out", "In"]], [12, "Neon", ["Right", "Left"]],
  [14, "Radiant"], [15, "Loop", ["CCW", "CW"]], [16, "Colour grid"], [17, "Snowfall"], [18, "Meteor"], [19, "Silent snow"], [13, "Per-key"],
];
const SIDE_MODES = [[0, "Off"], [1, "Static"], [2, "Breathing"], [3, "Neon"], [4, "Wave"], [5, "Snake"]];
const FIELDS = { actuation: "Actuation", release: "Release", rt_press: "RtPress", rt_release: "RtRelease", bottom_dz: "BottomDeadZone" };
const RANGES = { actuation: [0.1, 3.4], release: [0.1, 3.4], rt_press: [0.05, 2], rt_release: [0.05, 2], bottom_dz: [0, 1] };

async function kbCall(req) {
  try { return await invoke("kb", { req }); } catch (e) { toast(String(e), true); throw e; }
}

async function loadKeyboard() {
  const K = S.kb;
  if (K.loading) return;
  K.loading = true;
  try {
    if (!S.layout.length) S.layout = await invoke("kb_layout");
    K.info = await kbCall({ op: "info" });
    K.keymap = await kbCall({ op: "keymap" });
    K.switches = await kbCall({ op: "switches" });
    const l = await kbCall({ op: "get_lighting" });
    K.light = l.main; K.side = l.side;
    K.loaded = true; K.error = null;
  } catch (e) { K.error = String(e); }
  K.loading = false;
  if (S.page === "keyboard") render();
}

function keyUnit() {
  const main = $("#main");
  const avail = (main ? main.clientWidth : 1080) - 56 - 352 - 44 - 32;
  return clamp(Math.floor(avail / 16.25), 36, 60);
}

function pageKeyboard() {
  const K = S.kb;
  const d = keyboardDev();
  if (!d) {
    const m = missingDevs().find((x) => x.kind === "Keyboard");
    const others = devices().filter((x) => x.kind === "Keyboard");
    const otherCards = others.map((x) => `<div class="card"><h3>${esc(x.name)}<span class="right">Lighting only</span></h3><div class="muted small" style="line-height:1.7">${esc(x.detail || "")}<br>Its lighting follows your scene on the Lighting page. Keymap, macros and switch settings aren't available for this keyboard yet.</div><div class="row" style="margin-top:12px"><button class="btn" data-a="go" data-p="dev:${esc(x.key)}">Open its light settings</button></div></div>`).join("");
    const help = others.length ? "" : `<div class="card"><h3>What works here</h3><div class="muted small" style="line-height:1.7">
      Full page (lighting, keymap, macros, switches): ROYUAN keyboards such as the Attack Shark R85 HE and R86 HE.<br>
      Lighting only: AULA WIN 60 HE MAX.<br>
      Other keyboards can still light up through OpenRGB, if OpenRGB supports them.<br>
      Use the USB cable: the 2.4 GHz receiver and Bluetooth don't carry the lighting controls. Quit the keyboard maker's app so it isn't holding the keyboard, then press Rescan.</div></div>`;
    return `<div class="page-head"><div><h1>Keyboard</h1><p>Settings for keyboards ArkSense has its own driver for.</p></div></div>
    ${m ? missingCard(m) : ""}${otherCards}${help}`;
  }
  if (!K.loaded) { loadKeyboard(); return `<div class="empty"><b>${K.error ? "Couldn't read the keyboard" : "Reading the keyboard…"}</b>${esc(K.error || "Keymap, switch settings and lighting.")}</div>`; }
  const info = K.info;
  const tabs = [["lighting", "Lighting"], ["keymap", "Keymap"], ["macros", "Macros"], ["actuation", "Actuation"]];
  const u = keyUnit();
  const w = Math.max(...S.layout.map((k) => k.x + k.w)), h = Math.max(...S.layout.map((k) => k.y + 1));
  const keys = S.layout.map((k) => keyHtml(k, u)).join("");
  return `
  <div class="page-head"><div class="row"><div class="tile" style="padding:0;cursor:default"><div class="ico" style="width:44px;height:44px">${I.keyboard}</div></div><div><h1>${esc(info.name)}</h1><p>${info.simulated ? "Demo keyboard · nothing is sent" : `Board ${info.board_id} · firmware ${esc(info.firmware)} · USB cable`}</p></div></div>
    <div class="right"><span class="muted small">Profile</span><div class="seg">${[0, 1, 2, 3].map((p) => `<button class="${p === info.profile ? "on" : ""}" data-a="profile" data-v="${p}">${p + 1}</button>`).join("")}</div></div></div>
  <div class="row" style="margin-bottom:14px"><div class="seg">${tabs.map(([k, n]) => `<button class="${K.tab === k ? "on" : ""}" data-a="kbtab" data-v="${k}">${n}</button>`).join("")}</div><div class="grow"></div>${kbToolbar()}</div>
  <div class="kb-layout">
    <div>
      <div class="card kb-stage">
        <div class="board" style="width:${w * u + 32}px"><div class="keys" style="width:${w * u}px;height:${h * u}px">${keys}</div><div class="edge" data-live="edge"></div></div>
        ${kbLegend()}
      </div>
      ${K.tab === "macros" ? macroEditor() : ""}
    </div>
    <div class="inspector">${kbInspector()}</div>
  </div>`;
}

function curEntry(slot) { return S.kb.staged[slot] || S.kb.keymap[slot]; }
function swVal(field, slot) {
  const st = S.kb.sw[field];
  return st && st[slot] != null ? st[slot] : S.kb.switches[field][slot];
}
function rtOn(slot) { return S.kb.rt[slot] != null ? S.kb.rt[slot] : (S.kb.switches.mode[slot] & 0x80) !== 0; }
const mm = (counts) => counts * S.kb.info.mm_per_count;
const counts = (m) => Math.round(m / S.kb.info.mm_per_count);

function keyHtml(k, u) {
  const K = S.kb, g = 4;
  const sel = K.sel.has(k.slot);
  let lg = esc(KEYS.entryLabel(curEntry(k.slot)) || KEYS.usageLabel(k.usage));
  let sub = "", cls = "", glow = "";
  if (K.tab === "keymap") {
    const def = KEYS.usageLabel(k.usage), now = KEYS.entryLabel(curEntry(k.slot));
    if (def && now !== def) sub = esc(def);
    if (K.staged[k.slot]) cls += " changed";
  } else if (K.tab === "actuation") {
    const a = mm(swVal("actuation", k.slot));
    sub = a.toFixed(2) + (rtOn(k.slot) ? " · RT" : "");
    const heat = 1 - clamp((a - 0.1) / 3.3, 0, 1);
    glow = `background:rgba(${accentRgb()},${0.08 + heat * 0.55})`;
    const changed = Object.values(K.sw).some((m) => m[k.slot] != null) || K.rt[k.slot] != null;
    if (changed) cls += " changed";
  } else if (K.tab === "macros") {
    const e = curEntry(k.slot);
    if (e && e[0] === 9) glow = `background:rgba(${accentRgb()},.5)`;
  }
  lg = lg.replace(/^R /, "");
  if (lg.length > 6) lg = `<span style="font-size:${u < 44 ? 8.5 : 9.5}px">${lg}</span>`;
  else if (lg.length > 3 && u < 44) lg = `<span style="font-size:9.5px">${lg}</span>`;
  return `<div class="key ${sel ? "sel" : ""}${cls}" data-slot="${k.slot}" style="left:${k.x * u}px;top:${k.y * u}px;width:${k.w * u - g}px;height:${u - g}px"><div class="glow" ${glow ? `style="${glow}"` : `data-kglow="${k.slot}"`}></div><span class="lg">${lg}</span><span class="sub">${sub}</span></div>`;
}
function accentRgb() { return "244,244,244"; }

function kbToolbar() {
  const K = S.kb;
  if (K.tab === "actuation") return `<span class="faint small">Select keys</span><button class="btn ghost" data-a="selq" data-v="all">All</button><button class="btn ghost" data-a="selq" data-v="wasd">WASD</button><button class="btn ghost" data-a="selq" data-v="letters">Letters</button><button class="btn ghost" data-a="selq" data-v="none">None</button>`;
  if (K.tab === "lighting") return `<span class="faint small">${K.painting ? "Click keys to paint them" : ""}</span>`;
  return "";
}

function kbLegend() {
  const K = S.kb;
  if (K.tab === "actuation") {
    const sc = K.info.scale_guessed ? ` · scale ${K.info.mm_per_count} mm per step, worked out from the values read` : "";
    return `<div class="kb-tools"><div class="legend-scale">Deep <i style="background:linear-gradient(90deg, rgba(${accentRgb()},.1), rgba(${accentRgb()},.65))"></i> Shallow</div><div class="grow"></div><span class="faint small">Values in millimetres${sc}</span></div>`;
  }
  if (K.tab === "keymap") return `<div class="kb-tools"><span class="faint small">Labels show what each key does on profile ${K.info.profile + 1}. Small print shows the key's usual job when you've changed it.</span></div>`;
  if (K.tab === "macros") return `<div class="kb-tools"><span class="faint small">Keys that play a macro are highlighted. The number in each step below is the wait after it, in milliseconds.</span></div>`;
  return `<div class="kb-tools"><span class="faint small">${K.light.mode === 13 ? "Showing your per-key colours" : S.cfg.keyboard.enabled ? "Following your PC scene" : "Preview of the keyboard's own effect"}</span></div>`;
}

function kbInspector() {
  const K = S.kb;
  if (K.tab === "lighting") return inspLighting();
  if (K.tab === "keymap") return inspKeymap();
  if (K.tab === "macros") return inspMacro();
  return inspActuation();
}

// The bar's own modes are fewer than the keys': static, breathing, neon
// (rainbow) and wave line up; anything else becomes rainbow or still colour.
function barLikeKeys(L) {
  const m = { 1: 1, 2: 2, 3: 3, 4: 4 }[L.mode] ?? (L.rainbow ? 3 : 1);
  const off = S.cfg.keyboard.light_bar.follow_speed_offset ?? -2;
  return { mode: m, rainbow: m === 3 || L.rainbow, option: 0, speed: m === 4 ? clamp(L.speed + off, 0, 4) : L.speed };
}
const offsetText = (v) => (v === 0 ? "Same as keys" : v < 0 ? `${-v} slower` : `${v} faster`);

// The light bar along the top of the R85 HE. The keyboard calls it the side
// light; it only plays built-in effects, so it gets its own look or follows
// the scene's closest one.
function lightBarCard() {
  // Only while the keyboard follows the scene; set by hand, the Keys card below sets the bar too.
  if (!S.kb.side || !S.cfg.keyboard.enabled) return "";
  const kb = S.cfg.keyboard, b = kb.light_bar, on = kb.side_light;
  const d = keyboardDev();
  const rep = (d?.detail || "").match(/Light bar reports (.*)$/);
  const own = on && !b.follow_scene;
  return `<div class="card"><h3>Light bar<span class="right">${toggle(on, "baron")}</span></h3>
    <div class="faint small">${on ? "The strip along the top of the keyboard." : "Left alone: it keeps whatever it was showing."}</div>
    ${on ? `<div class="field" style="margin-top:12px"><label>Match the keys</label>${toggle(b.follow_scene, "barfollow")}<span></span></div><div class="faint small">${b.follow_scene ? "The bar plays the same effect as the keys." : "Set the bar by hand below."}</div>${b.follow_scene ? `<div style="height:8px"></div>${slider("Bar wave speed", "baroffset", b.follow_speed_offset ?? -2, -4, 2, 1, offsetText(b.follow_speed_offset ?? -2))}<div class="faint small">Only for wave effects: the bar's wave runs faster than the keys' at the same setting, so it starts 2 steps slower. Other effects use the keys' speed.</div>` : ""}` : ""}
    ${own ? `<div class="seg" style="flex-wrap:wrap;margin-top:6px">${SIDE_MODES.map(([v, n]) => `<button class="${v === b.mode ? "on" : ""}" data-a="barmode" data-v="${v}">${n}</button>`).join("")}</div>
      <div style="height:10px"></div>${b.mode === 3 || b.mode === 0 ? "" : colorPicker("barcolor", b.color)}
      <div style="height:8px"></div>${slider("Brightness", "barbright", b.brightness, 0, 4, 1, b.brightness + "/4")}${slider("Speed", "barspeed", b.speed, 0, 4, 1, b.speed + "/4")}` : ""}
    ${on && rep ? `<div class="faint small" style="margin-top:10px">The keyboard says the bar is set to ${esc(rep[1])}. If the bar shows something else, tell me what it shows.</div>` : ""}
  </div>`;
}

function inspLighting() {
  const K = S.kb, L = K.light, sd = K.side;
  const mode = KB_MODES.find((m) => m[0] === L.mode) || KB_MODES[0];
  const follow = S.cfg.keyboard.enabled;
  const paint = K.painting;
  return `
  <div class="card"><h3>Follow the PC scene<span class="right">${toggle(follow, "kbfollow")}</span></h3><div class="faint small">${follow ? "The keyboard plays its closest built-in effect to your Lighting scene. Turn this off to set it by hand." : "Set by hand below."}</div></div>
  ${lightBarCard()}
  <div class="card" style="${follow ? "opacity:.45;pointer-events:none" : ""}"><h3>Keys</h3>
    <select class="text" style="width:100%" data-in="kbmode">${KB_MODES.map(([v, n]) => `<option value="${v}" ${v === L.mode ? "selected" : ""}>${n}</option>`).join("")}</select>
    ${mode[2] ? `<div class="seg" style="margin-top:10px">${mode[2].map((o, i) => `<button class="${i === L.option ? "on" : ""}" data-a="kbopt" data-v="${i}">${o}</button>`).join("")}</div>` : ""}
    <div style="height:12px"></div>
    <div class="field"><label>Rainbow</label>${toggle(L.rainbow, "kbrainbow")}<span></span></div>
    ${L.rainbow ? "" : colorPicker("kbcolor", L.color)}
    <div style="height:8px"></div>
    ${slider("Brightness", "kbbright", L.brightness, 0, 4, 1, L.brightness + "/4")}
    ${slider("Speed", "kbspeed", L.speed, 0, 4, 1, L.speed + "/4")}
    ${sd ? `<div class="sep"></div><div class="row" style="margin-bottom:10px"><b class="grow" style="font-weight:600">Light bar</b><span class="faint small" style="margin-right:10px">Match the keys</span>${toggle(K.barSame !== false, "barsame")}</div>${K.barSame !== false ? "" : `<div class="seg" style="flex-wrap:wrap">${SIDE_MODES.map(([v, n]) => `<button class="${v === sd.mode ? "on" : ""}" data-a="sidemode" data-v="${v}">${n}</button>`).join("")}</div>`}` : ""}
    <button class="btn primary" style="width:100%;justify-content:center;margin-top:16px" data-a="kbapply">${I.save} Apply to keyboard</button>
  </div>
  <div class="card"><h3>Per-key paint<span class="right">${toggle(paint, "paint")}</span></h3>
    ${paint ? `${colorPicker("brush", K.brush)}<div class="row" style="margin-top:12px"><button class="btn" data-a="pfill">Fill all</button><button class="btn ghost" data-a="pclear">Clear</button></div><button class="btn primary" style="width:100%;justify-content:center;margin-top:12px" data-a="psend">Send colours</button>` : ""}
    <div class="faint small" style="margin-top:${paint ? 10 : 0}px">Colours are stored in the keyboard's flash. ArkSense waits at least 10 seconds between uploads, because fast repeats can freeze the keyboard until it's replugged.</div>
  </div>`;
}

function inspKeymap() {
  const K = S.kb;
  const slots = [...K.sel];
  const k = slots.length === 1 ? S.layout.find((x) => x.slot === slots[0]) : null;
  const n = Object.keys(K.staged).length;
  const groups = KEYS.pickerGroups();
  const cats = Object.keys(groups);
  const list = (groups[K.cat] || []).map(([l, e]) => `<button data-a="assign" data-e="${e.join(",")}">${esc(l)}</button>`).join("");
  return `
  <div class="card"><h3>${k ? "Selected key" : "Pick a key"}</h3>
    ${k ? `<div class="row"><div class="big" style="font-size:26px">${esc(KEYS.entryLabel(curEntry(k.slot)))}</div><div class="grow"></div><button class="btn ghost" data-a="kreset">Reset</button></div><div class="faint small">Usually ${esc(KEYS.usageLabel(k.usage))} · matrix slot ${k.slot}</div>` : `<div class="faint small">Click a key on the keyboard, then choose what it should do.</div>`}
  </div>
  <div class="card" style="${k ? "" : "opacity:.45;pointer-events:none"}"><h3>Assign</h3>
    <div class="cats">${cats.map((c) => `<span class="chip ${c === K.cat ? "on" : ""}" data-a="cat" data-v="${esc(c)}">${esc(c)}</span>`).join("")}</div>
    <div class="keylist">${list}</div>
  </div>
  <div class="card"><h3>${n ? `${n} change${n === 1 ? "" : "s"} waiting` : "Up to date"}</h3>
    <div class="row"><button class="btn primary grow" style="justify-content:center" data-a="ksave" ${n ? "" : "disabled"}>${I.save} Save to keyboard</button><button class="btn ghost" data-a="kdiscard" ${n ? "" : "disabled"}>Discard</button></div>
  </div>`;
}

function inspActuation() {
  const K = S.kb;
  const slots = [...K.sel];
  const n = slots.length;
  const pend = Object.values(K.sw).reduce((a, m) => a + Object.keys(m).length, 0) + Object.keys(K.rt).length;
  const avg = (f) => (n ? slots.reduce((a, s) => a + mm(swVal(f, s)), 0) / n : mm(K.switches[f][slots[0] ?? 0] || 0));
  const act = avg("actuation"), rp = avg("rt_press"), rr = avg("rt_release"), dz = avg("bottom_dz"), rel = avg("release");
  const rtAll = n && slots.every(rtOn);
  const dis = n ? "" : 'style="opacity:.45;pointer-events:none"';
  const pv = (id, v, f) => slider(id[0], id[1], v.toFixed(2), RANGES[f][0], RANGES[f][1], 0.05, v.toFixed(2) + " mm");
  return `
  <div class="card"><h3>${n ? `${n} key${n === 1 ? "" : "s"} selected` : "Select keys"}</h3>
    <div class="travel">${travelSvg(act, rtAll, rp, rr, dz)}<div class="grow"><div class="faint small" style="line-height:1.6">Hall effect switches register at any depth you choose. Shallower is faster; deeper prevents accidental presses.</div>
    <div class="presets" style="margin-top:12px">${[["Rapid", 0.4, true, 0.15], ["Competitive", 1.0, true, 0.3], ["Balanced", 1.5, false, 0.3], ["Typing", 2.0, false, 0.3]].map(([nm, a, rt, s]) => `<div class="preset" data-a="preset-sw" data-v="${a},${rt},${s}"><b>${nm}</b><span>${a} mm${rt ? " · RT" : ""}</span></div>`).join("")}</div></div></div>
  </div>
  <div class="card" ${dis}><h3>Actuation</h3>
    ${pv(["Press at", "sw:actuation"], act, "actuation")}
    <div class="sep"></div>
    <div class="field"><label>Rapid trigger</label>${toggle(rtAll, "rt")}<span></span></div>
    ${rtAll ? pv(["Press step", "sw:rt_press"], rp, "rt_press") + pv(["Release step", "sw:rt_release"], rr, "rt_release") : '<div class="faint small">Re-triggers as soon as the key moves back down, instead of waiting for a fixed reset point.</div>'}
    <div class="sep"></div>
    ${pv(["Bottom dead zone", "sw:bottom_dz"], dz, "bottom_dz")}
    <details style="margin-top:8px"><summary class="faint small" style="cursor:pointer">Advanced</summary><div style="margin-top:8px">${pv(["Release at", "sw:release"], rel, "release")}<div class="faint small">How firmware reads this varies; leave it unless a key won't let go.</div></div></details>
  </div>
  <div class="card"><h3>${pend ? `${pend} change${pend === 1 ? "" : "s"} waiting` : "Up to date"}</h3>
    <div class="row"><button class="btn primary grow" style="justify-content:center" data-a="swsave" ${pend ? "" : "disabled"}>${I.save} Save to keyboard</button><button class="btn ghost" data-a="swdiscard" ${pend ? "" : "disabled"}>Discard</button></div>
    <div class="faint small" style="margin-top:10px">Each save is one write to the keyboard's memory, not one per key.</div>
  </div>`;
}

function travelSvg(act, rt, rp, rr, dz) {
  const H = 170, top = 14, bot = H - 14, full = 3.6;
  const y = (m) => top + (clamp(m, 0, full) / full) * (bot - top);
  return `<svg width="64" height="${H}" viewBox="0 0 64 ${H}">
    <rect x="22" y="${top}" width="20" height="${bot - top}" rx="6" fill="#111" stroke="#262626"/>
    <rect x="22" y="${y(full - dz)}" width="20" height="${bot - y(full - dz)}" rx="4" fill="rgba(225,6,0,.22)"/>
    <rect x="22" y="${top}" width="20" height="${y(act) - top}" rx="6" fill="var(--ink)" opacity=".18"/>
    <line x1="14" x2="50" y1="${y(act)}" y2="${y(act)}" stroke="var(--ink)" stroke-width="2.5" stroke-linecap="round"/>
    ${rt ? `<line x1="18" x2="46" y1="${y(act + rp)}" y2="${y(act + rp)}" stroke="var(--ink)" stroke-width="1.5" stroke-dasharray="2 3"/><line x1="18" x2="46" y1="${y(Math.max(0, act - rr))}" y2="${y(Math.max(0, act - rr))}" stroke="var(--muted)" stroke-width="1.5" stroke-dasharray="2 3"/>` : ""}
    <text x="32" y="${H - 1}" fill="#646464" font-size="9" font-family="Space Mono" text-anchor="middle">${full} mm</text>
  </svg>`;
}

// ---- macros
function macroEditor() {
  const K = S.kb;
  const used = new Set(Object.keys(S.cfg.macro_names || {}).map(Number));
  Object.entries(K.macros).forEach(([s, m]) => m.events.length && used.add(Number(s)));
  const items = [];
  for (let i = 0; i < 50; i++) {
    if (!used.has(i) && i !== K.msel && items.length >= used.size + 1) continue;
    const nm = (S.cfg.macro_names || {})[i] || `Macro ${i + 1}`;
    items.push(`<div class="mitem ${i === K.msel ? "on" : ""}" data-a="msel" data-v="${i}"><b style="font-weight:600;width:28px" class="faint">M${i + 1}</b><span class="grow">${esc(nm)}</span><span class="badge">${K.macros[i] ? K.macros[i].events.length + " steps" : ""}</span></div>`);
  }
  const m = K.mdraft || K.macros[K.msel];
  const steps = m ? m.events.map((e, i) => `<span class="step ${e.down ? "down" : "up"}"><span class="arrow">${e.down ? "▼" : "▲"}</span>${esc(KEYS.usageLabel(e.code) || "0x" + e.code.toString(16))}<input data-in="mdelay:${i}" value="${e.delay_ms}" title="Wait after, ms"><button class="x" data-a="mdel" data-v="${i}">×</button></span>`).join("") : "";
  return `
  <div class="card macros" style="margin-top:14px">
    <div><h3>Macros<span class="right">50 slots</span></h3><div class="mlist">${items.join("")}</div></div>
    <div>
      <div class="row" style="margin-bottom:12px"><input class="text grow" data-in="mname" value="${esc((S.cfg.macro_names || {})[K.msel] || "")}" placeholder="Name for M${K.msel + 1}"><button class="btn ${K.recording ? "recording" : ""}" data-a="mrec"><span class="rec"></span>${K.recording ? "Stop" : "Record"}</button></div>
      <div class="steps">${m ? steps || '<span class="faint small">No steps yet. Press Record and type.</span>' : '<span class="faint small">Loading…</span>'}</div>
      <div class="row" style="margin-top:12px"><span class="muted small">Repeat</span><input class="text" style="width:64px" data-in="mrepeat" value="${m ? m.repeat || 1 : 1}"><span class="faint small grow" title="The number in each step is the wait after it, in milliseconds">times</span><button class="btn ghost" data-a="mclear">Clear</button><button class="btn primary" data-a="msave" ${K.mdraft ? "" : "disabled"}>${I.save} Save</button></div>
    </div>
  </div>`;
}

function inspMacro() {
  const K = S.kb;
  const slots = [...K.sel];
  const k = slots.length === 1 ? S.layout.find((x) => x.slot === slots[0]) : null;
  return `
  <div class="card"><h3>Put M${K.msel + 1} on a key</h3>
    <div class="faint small" style="margin-bottom:12px">${k ? `Selected: ${esc(KEYS.entryLabel(curEntry(k.slot)))} (usually ${esc(KEYS.usageLabel(k.usage))})` : "Click the key that should play this macro."}</div>
    <div class="seg" style="margin-bottom:12px">${[["0", "Play once"], ["1", "Toggle loop"], ["2", "While held"]].map(([v, n]) => `<button class="${String(K.mmode) === v ? "on" : ""}" data-a="mmode" data-v="${v}">${n}</button>`).join("")}</div>
    <button class="btn primary" style="width:100%;justify-content:center" data-a="massign" ${k ? "" : "disabled"}>Assign to key</button>
  </div>
  <div class="card"><h3>Keys with macros</h3><div class="faint small">Highlighted on the keyboard. Assigning saves straight to the keyboard.</div></div>`;
}

async function loadMacro(slot) {
  const K = S.kb;
  K.mdraft = null;
  if (!K.macros[slot]) {
    try { K.macros[slot] = await kbCall({ op: "read_macro", slot }); } catch { K.macros[slot] = { repeat: 1, events: [] }; }
  }
  render();
}

// ---- keyboard preview animation
function kbPreviewColor(k, t) {
  const K = S.kb;
  if (K.painting || K.light.mode === 13) {
    const c = K.paint && K.paint[k.slot];
    return c ? rgb(c) : [18, 18, 22];
  }
  if (S.cfg.keyboard.enabled) {
    return sample(S.cfg.effect, inputs(), k.x / 16.25);
  }
  const L = K.light, b = 0.35 + L.brightness * 0.16, sp = 0.12 + L.speed * 0.12;
  const base = L.rainbow ? null : rgb(L.color);
  const col = (h) => (base ? base : hsv(h, 1, 1));
  switch (L.mode) {
    case 1: return scale(col(k.x / 16), b);
    case 2: { const ph = Math.sin(t * sp * 4) * 0.5 + 0.5; return scale(col(t * 0.05), b * (0.1 + 0.9 * ph * ph)); }
    case 3: return scale(hsv(t * sp * 0.4, 1, 1), b);
    case 4: { const d = [k.x / 16, -k.x / 16, k.y / 6, -k.y / 6][L.option] || k.x / 16; return base ? scale(base, b * (0.35 + 0.65 * (Math.sin((d * 6 - t * sp * 6)) * 0.5 + 0.5))) : scale(hsv(d - t * sp, 1, 1), b); }
    default: { const n = Math.sin(k.x * 1.7 + k.y * 2.3 + t * sp * 5) * 0.5 + 0.5; return scale(col(k.x / 16 + t * 0.1), b * (0.25 + 0.75 * n)); }
  }
}

function afterKeyboard() {
  // nothing extra; live loop paints key glows
}

// ------------------------------------------------------------------ live drawing
function lineColors() {
  const zones = devices().filter((d) => d.control === "Stream" && !d.error).flatMap((d) => d.zones).filter((z) => z.settings.enabled && z.preview.length);
  zones.sort((a, b) => a.settings.start - b.settings.start);
  if (zones.length) return zones.flatMap((z) => z.preview.map(rgb));
  const inp = inputs();
  return Array.from({ length: 120 }, (_, i) => sample(S.cfg.effect, inp, (i + 0.5) / 120));
}

function fitCanvas(cv) {
  const r = cv.getBoundingClientRect();
  if (!r.width || !r.height) return null;
  const dpr = window.devicePixelRatio || 1;
  const W = Math.round(r.width * dpr), H = Math.round(r.height * dpr);
  if (cv.width !== W || cv.height !== H) { cv.width = W; cv.height = H; }
  return { g: cv.getContext("2d"), W, H, dpr };
}

// Every strip is drawn as a row of LEDs: one dot per light, so it reads like the hardware.
function drawStrip(cv, cols) {
  const f = fitCanvas(cv);
  if (!f) return;
  const { g, W, H } = f;
  g.clearRect(0, 0, W, H);
  const d = H, pitch = d * 1.55;
  const n = Math.max(1, Math.floor((W + pitch - d) / pitch));
  const off = (W - ((n - 1) * pitch + d)) / 2;
  for (let i = 0; i < n; i++) {
    const c = cols.length ? cols[Math.min(cols.length - 1, Math.floor(((i + 0.5) / n) * cols.length))] : [38, 38, 38];
    const lit = Math.max(c[0], c[1], c[2]) > 12;
    g.fillStyle = lit ? `rgb(${c[0] | 0},${c[1] | 0},${c[2] | 0})` : "#262626";
    g.beginPath();
    g.arc(off + i * pitch + d / 2, H / 2, d / 2, 0, Math.PI * 2);
    g.fill();
  }
}

// A sensor's last two minutes, as a thin line.
function drawHist(cv, vals) {
  const f = fitCanvas(cv);
  if (!f || vals.length < 2) return;
  const { g, W, H, dpr } = f;
  g.clearRect(0, 0, W, H);
  let lo = Math.min(...vals), hi = Math.max(...vals);
  if (hi - lo < 1e-6) { lo -= 1; hi += 1; }
  g.beginPath();
  vals.forEach((v, i) => {
    const px = ((i + 120 - vals.length) / 119) * W;
    const py = H - 2 * dpr - ((v - lo) / (hi - lo)) * (H - 4 * dpr);
    i ? g.lineTo(px, py) : g.moveTo(px, py);
  });
  g.strokeStyle = "#9b9b9b"; g.lineWidth = 1.25 * dpr; g.stroke();
}

// Temperature history as columns of dots, Nothing-display style.
function drawSpark(cv, vals) {
  const f = fitCanvas(cv);
  if (!f) return;
  const { g, W, H, dpr } = f;
  g.clearRect(0, 0, W, H);
  const pitch = 8 * dpr, rad = 1.6 * dpr;
  const cols = Math.floor(W / pitch), rows = Math.floor(H / pitch);
  if (cols < 2 || rows < 2) return;
  const data = vals.slice(-cols);
  const lo = data.length ? Math.min(...data) - 3 : 0, hi = data.length ? Math.max(...data) + 3 : 1;
  for (let x = 0; x < cols; x++) {
    const v = data[x - (cols - data.length)];
    const h = v == null ? 0 : Math.max(1, Math.round(((v - lo) / (hi - lo)) * rows));
    for (let y = 0; y < rows; y++) {
      const on = rows - y <= h;
      g.fillStyle = !on ? "#1f1f1f" : rows - y === h ? "#f4f4f4" : "#4a4a4a";
      g.beginPath();
      g.arc(x * pitch + pitch / 2, y * pitch + pitch / 2, rad, 0, Math.PI * 2);
      g.fill();
    }
  }
}

// The overview's dot-matrix panel: the scene's name in dots, and under it the live sync line
// as a row of LEDs. 100 columns wide whatever the window size, so the dot pitch never changes.
const DM = {
  A: "01110100011000111111100011000110001", B: "11110100011000111110100011000111110", C: "01110100011000010000100001000101110",
  D: "11110100011000110001100011000111110", E: "11111100001000011110100001000011111", F: "11111100001000011110100001000010000",
  G: "01110100011000010111100011000101111", H: "10001100011000111111100011000110001", I: "01110001000010000100001000010001110",
  J: "00111000100001000010000101001001100", K: "10001100101010011000101001001010001", L: "10000100001000010000100001000011111",
  M: "10001110111010110101100011000110001", N: "10001100011100110101100111000110001", O: "01110100011000110001100011000101110",
  P: "11110100011000111110100001000010000", Q: "01110100011000110001101011001001101", R: "11110100011000111110101001001010001",
  S: "01111100001000001110000010000111110", T: "11111001000010000100001000010000100", U: "10001100011000110001100011000101110",
  V: "10001100011000110001100010101000100", W: "10001100011000110101101011010101010", X: "10001100010101000100010101000110001",
  Y: "10001100010101000100001000010000100", Z: "11111000010001000100010001000011111", " ": "00000000000000000000000000000000000",
  0: "01110100011001110101110011000101110", 1: "00100011000010000100001000010001110", 2: "01110100010000100010001000100011111",
  3: "11111000100010000010000011000101110", 4: "00010001100101010010111110001000010", 5: "11111100001111000001000011000101110",
  6: "00110010001000011110100011000101110", 7: "11111000010001000100010000100001000", 8: "01110100011000101110100011000101110",
  9: "01110100011000101111000010001001100",
};
function drawMatrix(cv, text, live) {
  const COLS = 100, ROWS = 14;
  const r = cv.getBoundingClientRect();
  if (!r.width) return;
  cv.style.height = Math.round((r.width / COLS) * ROWS) + "px";
  const f = fitCanvas(cv);
  if (!f) return;
  const { g, W, H } = f;
  const p = W / COLS, rad = p * 0.32;
  const lit = new Set();
  const chars = String(text).toUpperCase().split("").filter((c) => DM[c]).slice(0, 15);
  chars.forEach((ch, i) => {
    const bits = DM[ch];
    for (let k = 0; k < 35; k++) if (bits[k] === "1") lit.add(`${3 + i * 6 + (k % 5)},${2 + Math.floor(k / 5)}`);
  });
  g.clearRect(0, 0, W, H);
  for (let y = 0; y < ROWS; y++) {
    for (let x = 0; x < COLS; x++) {
      let fill = "#1f1f1f";
      if (lit.has(`${x},${y}`)) fill = "#f4f4f4";
      else if (y === 11 && x >= 3 && x < COLS - 3 && live.length) {
        const c = live[Math.min(live.length - 1, Math.floor(((x - 3 + 0.5) / (COLS - 6)) * live.length))];
        if (Math.max(c[0], c[1], c[2]) > 12) fill = `rgb(${c[0] | 0},${c[1] | 0},${c[2] | 0})`;
      }
      g.fillStyle = fill;
      g.beginPath();
      g.arc(x * p + p / 2, y * p + p / 2, fill === "#1f1f1f" ? rad * 0.8 : rad, 0, Math.PI * 2);
      g.fill();
    }
  }
}

function tick() {
  if (S.st && S.cfg) {
    syncFxHost();
    const host = $("#fxhost");
    if (host && host.contentWindow && performance.now() - (S.lastAudioPost || 0) > 100) {
      S.lastAudioPost = performance.now();
      host.contentWindow.postMessage({ ark: "audio", level: S.st.audio.level || 0, bass: S.st.audio.bass || 0 }, "*");
    }
    const inp = inputs();
    const lc = lineColors();
    $$("canvas[data-live]").forEach((cv) => {
      const src = cv.dataset.live;
      if (src === "line") drawStrip(cv, lc);
      else if (src === "matrix") drawMatrix(cv, cv.dataset.text || "", lc);
      else if (src.startsWith("hist:")) {
        if (!S.sens || cv.dataset.stamp === String(S.sensStamp)) return;
        const r = S.sens.readings.find((x) => x.id === src.slice(5));
        if (r) { drawHist(cv, r.history); cv.dataset.stamp = String(S.sensStamp); }
      }
      else if (src.startsWith("fx:")) {
        const k = src.slice(3), e = { ...fxLook(k), kind: k, brightness: 1 };
        const n = cv.classList.contains("fxprev") ? 32 : 48;
        // Music effects only hear the PC while chosen, so their cards play a pretend beat.
        const fin = fxInfo(k).cat === "music" && k !== S.cfg.effect.kind ? fakeBeat(inp) : inp;
        const cols = Array.from({ length: n }, (_, i) => sample(e, fin, (i + 0.5) / n));
        if (cv.classList.contains("fxprev")) drawFx(cv, cols); else drawStrip(cv, cols);
      } else if (src.startsWith("imp:")) {
        const live = S.cfg.effect.kind === "custom" && S.cfg.effect.custom === src.slice(4) && (S.customCols || []).length;
        drawFx(cv, live ? S.customCols : Array.from({ length: 32 }, (_, i) => scale([108, 92, 255], 0.12 + 0.1 * Math.sin(i / 3))));
      } else if (src.startsWith("screen:")) {
        const key = src.slice(7);
        if (S.prevBusy || Date.now() - (S.prevAt || 0) < 140) return;
        S.prevBusy = true; S.prevAt = Date.now();
        invoke("display_preview", { key }).then((f) => {
          S.prevBusy = false;
          if (!f || !cv.isConnected) return;
          if (cv.width !== f.w || cv.height !== f.h) { cv.width = f.w; cv.height = f.h; }
          const bin = atob(f.rgb), img = cv.getContext("2d").createImageData(f.w, f.h);
          for (let i = 0, j = 0; i < bin.length; i += 3, j += 4) { img.data[j] = bin.charCodeAt(i); img.data[j + 1] = bin.charCodeAt(i + 1); img.data[j + 2] = bin.charCodeAt(i + 2); img.data[j + 3] = 255; }
          cv.getContext("2d").putImageData(img, 0, 0);
        }).catch(() => { S.prevBusy = false; });
      } else if (src === "game") {
        const pv = S.st.game?.preview || [];
        drawFx(cv, pv.length ? pv.map(rgb) : Array.from({ length: 48 }, () => [38, 38, 38]));
      } else if (src === "fxcur") {
        const e = { ...S.cfg.effect, brightness: Math.max(0.35, S.cfg.effect.brightness) };
        drawFx(cv, Array.from({ length: 48 }, (_, i) => sample(e, inp, (i + 0.5) / 48)));
      } else if (src.startsWith("zone:")) {
        const z = devices().flatMap((d) => d.zones).find((z) => z.key === src.slice(5));
        drawStrip(cv, z ? z.preview.map(rgb) : []);
      } else if (src.startsWith("dev:")) {
        const d = devices().find((d) => d.key === src.slice(4));
        drawStrip(cv, d ? d.zones.flatMap((z) => z.preview.map(rgb)) : []);
      } else if (src === "kb") {
        const d = keyboardDev();
        drawStrip(cv, d && d.zones[0] ? d.zones[0].preview.map(rgb) : []);
      } else if (src === "spark:cpu") drawSpark(cv, S.temps);
      else if (src === "audio") drawStrip(cv, Array.from({ length: 40 }, (_, i) => (i / 40 <= inp.bass ? rgb(S.cfg.effect.color) : [0, 0, 0])));
    });
    const at = $('[data-live-text="audio"]');
    if (at) at.textContent = Math.round(inp.level * 100) + "%";
    // zone chip colours on the sync line
    devices().forEach((d) => d.zones.forEach((z) => {
      if (!z.preview.length) return;
      const a = z.preview[0], b = z.preview[z.preview.length - 1];
      document.documentElement.style.setProperty("--zg-" + cssId(z.key), `linear-gradient(90deg, rgb(${a.r},${a.g},${a.b}), rgb(${b.r},${b.g},${b.b}))`);
    }));
    // keyboard key glows
    if (S.page === "keyboard" && S.kb.loaded && (S.kb.tab === "lighting" || S.kb.tab === "keymap")) {
      const t = inp.t;
      let edge = null;
      $$("[data-kglow]").forEach((el) => {
        const k = S.layout.find((x) => x.slot === Number(el.dataset.kglow));
        if (!k) return;
        const c = kbPreviewColor(k, t);
        const a = S.kb.tab === "keymap" ? 0.22 : 0.85;
        el.style.background = `radial-gradient(120% 120% at 50% 100%, rgba(${c[0] | 0},${c[1] | 0},${c[2] | 0},${a}), rgba(${c[0] | 0},${c[1] | 0},${c[2] | 0},${a * 0.25}))`;
        if (k.y > 4.5 && k.x > 6 && !edge) edge = c;
      });
      const ed = $('[data-live="edge"]');
      if (ed) {
        const sd = S.kb.side;
        const c = sd && sd.mode === 0 ? [0, 0, 0] : sd && !sd.rainbow && sd.mode !== 3 ? rgb(sd.color) : hsv(t * 0.1, 1, 1);
        ed.style.background = `linear-gradient(90deg, transparent, rgb(${c.join(",")}), transparent)`;
      }
    }
  }
  requestAnimationFrame(tick);
}

async function poll() {
  try {
    S.st = await invoke("state");
    if (S.cfgRev != null && S.st.cfg_rev !== S.cfgRev) { S.cfg = await invoke("get_config"); render(); }
    S.cfgRev = S.st.cfg_rev;
    if (S.st.alerts.length && S.st.alerts[S.st.alerts.length - 1][0] !== S.lastAlert) {
      const a = S.st.alerts[S.st.alerts.length - 1];
      if (S.lastAlert != null) toast(a[1], true);
      S.lastAlert = a[0];
    }
    if (S.st.cpu_temp != null) { S.temps.push(S.st.cpu_temp); if (S.temps.length > 90) S.temps.shift(); }
    const sig = JSON.stringify([S.st.engine.devices.map((d) => [d.key, !!d.error, d.zones.length, d.detail]), S.st.fans.status, S.st.fans.channels.length, S.st.engine.scanning, S.st.conflicts]);
    if (sig !== S.lastSig) {
      S.lastSig = sig;
      if (!S.dragging && !document.activeElement?.matches("input")) render();
    } else {
      renderShell();
      if (["home", "fans", "sensors", "game"].includes(S.page) && !S.dragging && !S.curveDrag && Date.now() - (S.lastSoft || 0) > 1000) {
        S.lastSoft = Date.now();
        if (S.page === "sensors" || (S.page === "fans" && S.curveCh)) await loadSensors();
        softRefresh();
      }
    }
    if (S.page === "displays" && Date.now() - (S.dispAt || 0) > 2000) {
      S.dispAt = Date.now();
      const before = JSON.stringify(S.disp?.screens);
      await loadDisplays();
      if (JSON.stringify(S.disp?.screens) !== before && !document.activeElement?.matches("input, select")) render();
    }
  } catch (e) { /* backend not ready */ }
  setTimeout(poll, 250);
}

/** Re-render pages made of numbers without disturbing focus. */
function softRefresh() {
  if (document.activeElement && document.activeElement.matches("input, select")) return;
  render();
}

// ------------------------------------------------------------------ events
const actions = {
  openrelease: () => { if (S.update && S.update.url) invoke("open_release", { url: S.update.url }).catch((e) => toast(String(e))); },
  hideupdate: () => { S.updateHidden = S.update && S.update.latest; render(); },
  go: (el) => { S.page = el.dataset.p; S.kb.sel.clear(); if (S.page === "displays") loadDisplays().then(render); render(); $("#main").scrollTop = 0; },
  dsel: (el) => { S.dsel = el.dataset.k; render(); },
  asususb: async () => {
    try {
      S.asusReport = await invoke("asus_usb_report");
      render();
      try { await navigator.clipboard.writeText(S.asusReport); toast("Copied. Paste it into the chat or a GitHub issue."); }
      catch (e) { toast("Shown below. Select it and copy it by hand."); }
    } catch (e) { toast(String(e), true); }
  },
  dcontent: (el) => dispSet(S.dsel, (d) => (d.content = el.dataset.c)),
  dtog: (el) => dispSet(S.dsel, (d) => (d[el.dataset.f] = !d[el.dataset.f])),
  drot: (el) => dispSet(S.dsel, (d) => (d.rotation = Number(el.dataset.d))),
  drescan: () => { invoke("displays_rescan").catch(() => {}); toast("Looking for screens…"); setTimeout(() => loadDisplays().then(render), 2500); },
  dvirtual: () => drvSet("virtual-screen", (v) => { v.enabled = !v.enabled; }),
  dvsize: (el) => drvSet("virtual-screen", (v) => { const m = el.dataset.k.match(/(\d+)x(\d+)(r?)/); v.width = Number(m[1]); v.height = Number(m[2]); v.round = !!m[3]; }),
  dwmadd: () => {
    const h = ($("#wmhost")?.value || "").trim();
    if (!/^[A-Za-z0-9.:-]+$/.test(h)) return toast("Type the matrix's IP address, like 192.168.1.40", true);
    drvSet("wled-matrix", (v) => { v.hosts = [...new Set([...(v.hosts || []), h])]; });
  },
  dwmrm: (el) => drvSet("wled-matrix", (v) => { v.hosts = (v.hosts || []).filter((x) => x !== el.dataset.h); }),
  fx: (el) => applyEffect(el.dataset.k),
  fximp: (el) => applyImported(el.dataset.id),
  impopen: () => { S.importOpen = !S.importOpen; render(); },
  impdel: (el, ev) => {
    ev?.stopPropagation();
    const id = el.dataset.id, m = (S.cfg.imported || []).find((x) => x.id === id);
    if (!m || !confirm(`Remove "${m.name}"?`)) return;
    S.cfg.imported = S.cfg.imported.filter((x) => x.id !== id);
    invoke("remove_effect", { id }).catch(() => {});
    if (S.cfg.effect.kind === "custom" && S.cfg.effect.custom === id) { S.cfg.effect.custom = ""; applyEffect("static"); } else saveCfg(true);
  },
  impbool: (el) => {
    const m = (S.cfg.imported || []).find((x) => x.id === S.cfg.effect.custom), p = m?.props.find((x) => x.property === el.dataset.p);
    if (!p) return;
    const v = Number(impValue(m, p)) === 1 ? "0" : "1";
    setImpValue(m, p, v); render();
  },
  fxfav: (el, ev) => {
    ev?.stopPropagation();
    const k = el.dataset.k, f = (S.cfg.effect_favs = S.cfg.effect_favs || []);
    const i = f.indexOf(k);
    if (i >= 0) f.splice(i, 1); else f.push(k);
    saveCfg(true);
  },
  fxcat: (el) => { S.fxcat = el.dataset.k; render(); },
  fxreset: () => {
    const k = S.cfg.effect.kind, d = fxDefaults(k);
    d.brightness = S.cfg.effect.brightness;
    S.cfg.effect = d;
    if (S.cfg.effect_memory) delete S.cfg.effect_memory[k];
    saveCfg(true);
    toast(`${fxInfo(k).n} is back to its defaults`);
  },
  fxrainbow: () => { S.cfg.effect.rainbow = !S.cfg.effect.rainbow; saveCfg(true); },
  identify: (el) => identifyZone(el.dataset.k),
  gameon: () => { S.cfg.game.enabled = !S.cfg.game.enabled; saveCfg(true); toast(S.cfg.game.enabled ? "Game mode on. Restart ArkSense if CS2 still isn't picked up." : "Game mode off"); },
  gameflash: () => { S.cfg.game.flash = !S.cfg.game.flash; saveCfg(true); },
  gamefire: () => { S.cfg.game.fire = !S.cfg.game.fire; saveCfg(true); },
  gametest: (el) => invoke("game_test", { kind: el.dataset.k }).catch(() => {}),
  cs2setup: async () => {
    try { const p = await invoke("cs2_setup"); toast("Added to CS2. Restart CS2 to start."); render(); }
    catch (e) { toast(String(e), true); }
  },
  swatch: (el) => setColor(el.dataset.id, fromHex(el.dataset.c)),
  preset: (el) => { S.cfg.effect = JSON.parse(JSON.stringify(S.cfg.presets[el.dataset.n])); saveCfg(true); toast(`Scene "${el.dataset.n}" on`); },
  savePreset: () => { const n = $("#presetName").value.trim(); if (!n) return; S.cfg.presets[n] = JSON.parse(JSON.stringify(S.cfg.effect)); saveCfg(true); toast(`Saved "${n}"`); },
  "zone-en": (el) => zoneSet(el.dataset.z, (s) => (s.enabled = !s.enabled)),
  "zone-rev": (el) => zoneSet(el.dataset.z, (s) => (s.reverse = !s.reverse)),
  fanrename: (el) => { S.fanEdit = Number(el.dataset.i); render(); const i = $("[data-fanedit]"); if (i) { i.focus(); i.select(); } },
  fandone: () => { S.fanEdit = null; render(); },
  fanhide: (el) => { setFanPrefs(Number(el.dataset.i), (p) => (p.hidden = true)); render(); },
  fanshow: (el) => { setFanPrefs(Number(el.dataset.i), (p) => (p.hidden = false)); render(); },
  fanvis: (el) => { const i = Number(el.dataset.i); const c = S.st.fans.channels.find((x) => x.index === i); setFanPrefs(i, (p) => (p.hidden = c ? !fanHidden(c) : true)); render(); },
  "orgb-en": () => { S.cfg.openrgb.enabled = !S.cfg.openrgb.enabled; saveCfg(true); setTimeout(() => invoke("rescan"), 300); },
  slog: async () => {
    const lg = S.sens?.log;
    try {
      if (lg?.active) { const p = await invoke("sensor_log", { start: false, ids: [], intervalS: 1 }); toast("Log saved"); }
      else {
        const ids = S.sens.readings.filter((r) => !sensHidden(r) && sensLogged(r)).map((r) => r.id);
        await invoke("sensor_log", { start: true, ids, intervalS: S.cfg.sensor_log_interval_s || 1 });
        toast("Logging started");
      }
    } catch (e) { toast(String(e), true); }
    await loadSensors(); render();
  },
  slogint: (el) => { S.cfg.sensor_log_interval_s = Number(el.dataset.v); saveCfg(true); },
  slogdir: () => invoke("reveal_logs").catch((e) => toast(String(e), true)),
  slogone: (el) => { const id = el.dataset.id; setSensPrefs(id, (p) => (p.log = !(p.log !== false))); render(); },
  shide: (el) => { const id = el.dataset.id; setSensPrefs(id, (p) => (p.hidden = !p.hidden)); render(); },
  sshowhidden: () => { S.showHidden = !S.showHidden; render(); },
  sedit: (el) => { S.sensEdit = el.dataset.id; render(); const i = $("[data-sensedit]"); if (i) { i.focus(); i.select(); } },
  fancurve: (el) => { S.curveCh = Number(el.dataset.i); loadSensors().then(render); },
  fcclose: () => { S.curveCh = null; render(); },
  fcen: () => { fc().enabled = !fc().enabled; saveCfg(true); },
  fcchk: () => { fc().headers_checked = !fc().headers_checked; saveCfg(true); },
  fcmode: (el) => { curveFor(S.curveCh).mode = el.dataset.v; saveCfg(true); },
  fcpump: (el) => { const c = curveFor(S.curveCh); c.pump = el.dataset.v === "1"; if (c.pump && c.fixed_duty < 50) c.fixed_duty = 70; saveCfg(true); },
  fcpreset: (el) => { curveFor(S.curveCh).points = CURVE_PRESETS[el.dataset.v].map((p) => [...p]); saveCfg(true); },
  fcunsensor: (el) => { const c = curveFor(S.curveCh); c.sensors = c.sensors.filter((x) => x !== el.dataset.id); saveCfg(true); },
  spin: (el) => { const o = S.cfg.overlay; const id = el.dataset.id; o.sensors = o.sensors.includes(id) ? o.sensors.filter((x) => x !== id) : [...o.sensors, id]; saveCfg(true); },
  salert: (el) => { S.alertEdit = el.dataset.id; render(); const i = $("[data-alertedit]"); if (i) { if (!i.value) i.value = 85; i.focus(); i.select(); } },
  ovshow: () => invoke("toggle_overlay"),
  ovcorner: (el) => { S.cfg.overlay.corner = el.dataset.v; saveCfg(true); },
  profauto: () => { S.cfg.profile_auto = !S.cfg.profile_auto; saveCfg(true); },
  profsave: () => {
    const n = $("#profName").value.trim();
    if (!n) return toast("Give the profile a name first", true);
    const keepFans = $("#profFans")?.classList.contains("on");
    const p = { name: n, effect: JSON.parse(JSON.stringify(S.cfg.effect)), fan_control: keepFans ? JSON.parse(JSON.stringify(S.cfg.fan_control)) : null, programs: [] };
    const i = S.cfg.profiles.findIndex((x) => x.name === n);
    if (i >= 0) S.cfg.profiles[i] = { ...p, programs: S.cfg.profiles[i].programs }; else S.cfg.profiles.push(p);
    if (!S.cfg.default_profile) S.cfg.default_profile = n;
    saveCfg(true); toast(`Saved "${n}"`);
  },
  proffans: (el) => { el.classList.toggle("on"); },
  profon: async (el) => { try { await invoke("apply_profile", { name: el.dataset.n }); } catch (e) { toast(String(e), true); } },
  profupdate: (el) => {
    const p = S.cfg.profiles.find((x) => x.name === el.dataset.n);
    p.effect = JSON.parse(JSON.stringify(S.cfg.effect));
    if (p.fan_control) p.fan_control = JSON.parse(JSON.stringify(S.cfg.fan_control));
    saveCfg(true); toast(`Updated "${p.name}"`);
  },
  profdefault: (el) => { S.cfg.default_profile = el.dataset.n; saveCfg(true); },
  profdel: (el) => { S.cfg.profiles = S.cfg.profiles.filter((x) => x.name !== el.dataset.n); if (S.cfg.default_profile === el.dataset.n) S.cfg.default_profile = null; saveCfg(true); },
  progrm: (el) => { const p = S.cfg.profiles.find((x) => x.name === el.dataset.n); p.programs = p.programs.filter((x) => x !== el.dataset.v); saveCfg(true); },
  progpick: async (el) => { S.progList = await invoke("running_programs").catch(() => []); S.progFor = el.dataset.n; render(); },
  mstage: (el) => { S.cfg.mouse.active_stage = Number(el.dataset.v); saveCfg(true); },
  mpoll: (el) => { S.cfg.mouse.polling_hz = Number(el.dataset.v); saveCfg(true); },
  msnap: () => { S.cfg.mouse.angle_snap = !S.cfg.mouse.angle_snap; saveCfg(true); },
  mripple: () => { S.cfg.mouse.ripple_control = !S.cfg.mouse.ripple_control; saveCfg(true); },
  mapply: async () => { try { toast(await invoke("mouse_apply")); } catch (e) { toast(String(e), true); } },
  mrecbtn: (el) => {
    const k = el.dataset.v;
    if (S.mrec === k) { S.mrec = null; if (S.mrecSteps.length) S.cfg.mouse.buttons[k] = S.mrecSteps; saveCfg(true); return; }
    S.mrec = k; S.mrecSteps = []; S.mrecLast = 0; render();
  },
  mclearbtn: (el) => { delete S.cfg.mouse.buttons[el.dataset.v]; saveCfg(true); },
  fanpause: async () => { await invoke("fans_pause", { on: !S.st.fans_paused }); S.st.fans_paused = !S.st.fans_paused; render(); },
  admin: () => invoke("restart_admin").catch((e) => toast(String(e), true)),
  cfg: (el) => { S.cfg[el.dataset.k] = !S.cfg[el.dataset.k]; saveCfg(true); },
  exit: (el) => { S.cfg.on_exit = el.dataset.v; saveCfg(true); },
  autostart: async () => {
    try { const m = await invoke("set_autostart", { on: !S.autostart }); S.autostart = !S.autostart; toast(m); } catch (e) { toast(String(e), true); }
    render();
  },
  "wled-add": () => { const h = $("#wledHost").value.trim(); if (!h) return; S.cfg.wled.push({ host: h, name: "WLED", enabled: true }); saveCfg(true); toast("Connecting to " + h + "…"); },
  "wled-rm": (el) => { S.cfg.wled.splice(Number(el.dataset.i), 1); saveCfg(true); },
  "wled-en": (el) => { const w = S.cfg.wled[Number(el.dataset.i)]; w.enabled = !w.enabled; saveCfg(true); },
  rescan: () => { invoke("rescan"); toast("Looking for devices…"); },
  quit: () => invoke("quit"),
  // keyboard
  kbtab: (el) => { S.kb.tab = el.dataset.v; S.kb.sel.clear(); S.kb.painting = false; if (S.kb.tab === "macros") loadMacro(S.kb.msel); else render(); },
  profile: async (el) => { await kbCall({ op: "set_profile", profile: Number(el.dataset.v) }); Object.assign(S.kb, { loaded: false, staged: {}, sw: {}, rt: {}, macros: {} }); render(); },
  barsame: () => { S.kb.barSame = S.kb.barSame === false; render(); },
  setupinst: async (el) => {
    const c = el.dataset.c;
    S.setupBusy = true; render();
    const poll = setInterval(loadSetup, 800);
    try { toast(await invoke("setup_install", { component: c })); }
    catch (e) { toast(String(e), true); }
    clearInterval(poll); S.setupBusy = false; await loadSetup(); render();
  },
  orgblogs: () => invoke("reveal_openrgb_logs"),
  "orgb-builtin": () => { S.cfg.openrgb.builtin = !S.cfg.openrgb.builtin; saveCfg(true); toast("Takes effect next time ArkSense starts"); },
  rescanhw: async () => { S.scan = null; invoke("rescan"); render(); setTimeout(async () => { S.scan = await invoke("hardware_scan").catch(() => []); render(); }, 1500); },
  scancopy: (el) => {
    const f = S.scan[Number(el.dataset.i)];
    const txt = `ArkSense ${S.st.version} hardware report\nDevice: ${f.name}\nMaker: ${f.vendor || "unknown"}\nUSB id: ${f.usb_id || "none"}\nStatus: ${f.status}`;
    navigator.clipboard?.writeText(txt).then(() => toast("Copied")).catch(() => toast(txt));
  },
  baron: () => { S.cfg.keyboard.side_light = !S.cfg.keyboard.side_light; saveCfg(true); },
  barfollow: () => { const b = S.cfg.keyboard.light_bar; b.follow_scene = !b.follow_scene; saveCfg(true); },
  barmode: (el) => { S.cfg.keyboard.light_bar.mode = Number(el.dataset.v); saveCfg(true); },
  kbfollow: () => { S.cfg.keyboard.enabled = !S.cfg.keyboard.enabled; saveCfg(true); },
  kbopt: (el) => { S.kb.light.option = Number(el.dataset.v); render(); },
  kbrainbow: () => { S.kb.light.rainbow = !S.kb.light.rainbow; render(); },
  sidemode: (el) => { S.kb.side.mode = Number(el.dataset.v); S.kb.side.rainbow = S.kb.side.mode === 3; S.kb.side.color = S.kb.light.color; render(); },
  kbapply: async () => {
    const L = S.kb.light;
    let side = S.kb.side ? { ...S.kb.side, color: L.color, brightness: L.brightness, speed: L.speed } : null;
    if (side && S.kb.barSame !== false) side = { ...side, ...barLikeKeys(L) };
    await kbCall({ op: "set_lighting", main: S.kb.light, side });
    toast("Keyboard lighting applied");
  },
  paint: () => { S.kb.painting = !S.kb.painting; if (S.kb.painting && !S.kb.paint) S.kb.paint = Array(128).fill(null); render(); },
  pfill: () => { S.kb.paint = Array(128).fill({ ...S.kb.brush }); },
  pclear: () => { S.kb.paint = Array(128).fill(null); },
  psend: async () => {
    const cols = Array.from({ length: 126 }, (_, i) => S.kb.paint[i] || { r: 0, g: 0, b: 0 });
    toast("Sending colours… this takes a few seconds");
    await kbCall({ op: "per_key", colors: cols });
    S.kb.light.mode = 13; S.cfg.keyboard.enabled = false; saveCfg(true);
    toast("Per-key colours saved to the keyboard");
  },
  selq: (el) => {
    const K = S.kb, v = el.dataset.v;
    K.sel = new Set(v === "none" ? [] : S.layout.filter((k) => v === "all" || (v === "wasd" && [0x1a, 0x04, 0x16, 0x07].includes(k.usage)) || (v === "letters" && k.usage >= 4 && k.usage <= 0x1d)).map((k) => k.slot));
    render();
  },
  cat: (el) => { S.kb.cat = el.dataset.v; render(); },
  assign: (el) => { const e = el.dataset.e.split(",").map(Number); [...S.kb.sel].forEach((s) => { if (KEYS.entryEq(S.kb.keymap[s], e)) delete S.kb.staged[s]; else S.kb.staged[s] = e; }); render(); },
  kreset: () => { [...S.kb.sel].forEach((s) => { const k = S.layout.find((x) => x.slot === s); const e = k.usage === 0xf0 ? [10, 1, 0, 0] : [0, 0, k.usage, 0]; if (KEYS.entryEq(S.kb.keymap[s], e)) delete S.kb.staged[s]; else S.kb.staged[s] = e; }); render(); },
  ksave: async () => {
    const keys = Object.entries(S.kb.staged).map(([s, e]) => [Number(s), e]);
    await kbCall({ op: "set_keys", keys });
    keys.forEach(([s, e]) => (S.kb.keymap[s] = e));
    S.kb.staged = {}; render(); toast(`Saved ${keys.length} key${keys.length === 1 ? "" : "s"}`);
  },
  kdiscard: () => { S.kb.staged = {}; render(); },
  "preset-sw": (el) => {
    const [a, rt, st] = el.dataset.v.split(",");
    stageSw("actuation", Number(a)); stageSw("rt_press", Number(st)); stageSw("rt_release", Number(st));
    [...S.kb.sel].forEach((s) => (S.kb.rt[s] = rt === "true"));
    if (!S.kb.sel.size) toast("Select keys first", true);
    render();
  },
  rt: () => { const on = ![...S.kb.sel].every(rtOn); [...S.kb.sel].forEach((s) => (S.kb.rt[s] = on)); render(); },
  swsave: async () => {
    const K = S.kb;
    let n = 0;
    for (const [f, m] of Object.entries(K.sw)) {
      const keys = Object.entries(m).map(([s, v]) => [Number(s), v]);
      if (!keys.length) continue;
      await kbCall({ op: "write_switches", field: FIELDS[f], keys });
      keys.forEach(([s, v]) => (K.switches[f][s] = v));
      n += keys.length;
    }
    for (const on of [true, false]) {
      const keys = Object.entries(K.rt).filter(([, v]) => v === on).map(([s]) => Number(s));
      if (!keys.length) continue;
      await kbCall({ op: "rapid_trigger", keys, on });
      keys.forEach((s) => (K.switches.mode[s] = on ? K.switches.mode[s] | 0x80 : K.switches.mode[s] & 0x7f));
    }
    K.sw = {}; K.rt = {}; render(); toast("Switch settings saved");
  },
  swdiscard: () => { S.kb.sw = {}; S.kb.rt = {}; render(); },
  msel: (el) => { S.kb.msel = Number(el.dataset.v); loadMacro(S.kb.msel); },
  mrec: () => { S.kb.recording = !S.kb.recording; if (S.kb.recording) { S.kb.mdraft = { repeat: 1, events: [] }; S.kb.lastEv = 0; } render(); },
  mdel: (el) => { draftMacro().events.splice(Number(el.dataset.v), 1); render(); },
  mclear: () => { draftMacro().events = []; render(); },
  msave: async () => {
    const K = S.kb;
    await kbCall({ op: "write_macro", slot: K.msel, macro: K.mdraft });
    K.macros[K.msel] = K.mdraft; K.mdraft = null; render(); toast(`Saved M${K.msel + 1}`);
  },
  mmode: (el) => { S.kb.mmode = Number(el.dataset.v); render(); },
  massign: async () => {
    const s = [...S.kb.sel][0];
    const e = [9, S.kb.mmode, S.kb.msel, 0];
    await kbCall({ op: "set_keys", keys: [[s, e]] });
    S.kb.keymap[s] = e; render(); toast(`M${S.kb.msel + 1} is on that key now`);
  },
};

function draftMacro() {
  const K = S.kb;
  if (!K.mdraft) K.mdraft = JSON.parse(JSON.stringify(K.macros[K.msel] || { repeat: 1, events: [] }));
  return K.mdraft;
}

function stageSw(field, mmv) {
  const K = S.kb;
  const [lo, hi] = RANGES[field];
  const v = counts(clamp(mmv, lo, hi));
  K.sw[field] = K.sw[field] || {};
  [...K.sel].forEach((s) => { if (K.switches[field][s] === v) delete K.sw[field][s]; else K.sw[field][s] = v; });
}

function zoneSet(key, fn) {
  const z = devices().flatMap((d) => d.zones).find((z) => z.key === key);
  S.cfg.zones[key] = S.cfg.zones[key] || { ...(z ? z.settings : { enabled: true, leds: 0, start: 0, span: 1, reverse: false }) };
  fn(S.cfg.zones[key]);
  saveCfg(true);
}

function setColor(id, c) {
  if (id === "color" || id === "color2") { S.cfg.effect[id] = c; saveCfg(true); }
  else if (id === "kbcolor") { S.kb.light.color = c; render(); }
  else if (id === "barcolor") { S.cfg.keyboard.light_bar.color = c; saveCfg(true); }
  else if (id.startsWith("game:")) { S.cfg.game.colors[id.slice(5)] = c; saveCfg(true); }
  else if (id.startsWith("disp:")) { dispSet(S.dsel, (d) => (d[id.slice(5)] = c)); }
  else if (id.startsWith("imp:")) {
    const m = (S.cfg.imported || []).find((x) => x.id === S.cfg.effect.custom), p = m?.props.find((x) => x.property === id.slice(4));
    if (p) { setImpValue(m, p, hex(c)); render(); }
  }
  else if (id === "brush") { S.kb.brush = c; render(); }
}

function onInput(el) {
  const id = el.dataset.in;
  const v = el.value;
  const show = (txt) => { const o = $(`[data-v="${CSS.escape(id)}"]`); if (o) o.textContent = txt; };
  fillRange(el);
  const e = S.cfg.effect;
  if (id === "color" || id === "color2" || id === "kbcolor" || id === "brush" || id === "barcolor" || id.startsWith("game:") || id.startsWith("disp:") || (id.startsWith("imp:") && el.type === "color")) return setColor(id, fromHex(v));
  if (id === "dtext") return dispSet(S.dsel, (d) => (d.text = v), false);
  if (id === "dsensor") return dispSet(S.dsel, (d) => (d.sensor = v));
  if (id === "dbright") { show(v + "%"); return dispSet(S.dsel, (d) => (d.brightness = v / 100), false); }
  if (id === "dsleep") { show(Number(v) ? v + " min" : "Never"); return dispSet(S.dsel, (d) => (d.sleep_after_min = Number(v)), false); }
  if (id === "barbright") { S.cfg.keyboard.light_bar.brightness = Number(v); show(v + "/4"); return saveCfg(); }
  if (id === "baroffset") { S.cfg.keyboard.light_bar.follow_speed_offset = Number(v); show(offsetText(Number(v))); return saveCfg(); }
  if (id === "barspeed") { S.cfg.keyboard.light_bar.speed = Number(v); show(v + "/4"); return saveCfg(); }
  if (id === "brightness") { e.brightness = v / 100; show(v + "%"); return saveCfg(); }
  if (id === "speed") { e.speed = v / 100; show(e.kind === "heartbeat" ? Math.round(50 + e.speed * 90) + " bpm" : v + "%"); return saveCfg(); }
  if (id.startsWith("imp:")) {
    const m = (S.cfg.imported || []).find((x) => x.id === S.cfg.effect.custom), p = m?.props.find((x) => x.property === id.slice(4));
    if (!p) return;
    show(String(v));
    return setImpValue(m, p, v);
  }
  if (id === "density") { e.density = v / 100; show(v + "%"); return saveCfg(); }
  if (id === "fxsearch") { S.fxq = v; return filterFx(); }
  if (id === "wave_size") { e.wave_size = Number(v); show(Number(v).toFixed(2) + "×"); return saveCfg(); }
  if (id === "temp_low_c" || id === "temp_high_c") { e[id] = Number(v); show(v + "°"); return saveCfg(); }
  if (id === "fps") { S.cfg.fps = Number(v); show(v + " fps"); return saveCfg(); }
  if (id === "kbgap") { S.cfg.keyboard.min_write_interval_ms = v * 1000; show(v + " s"); return saveCfg(); }
  if (id.startsWith("zleds:")) { show(v); return zoneSetQuiet(id.slice(6), (s) => (s.leds = Number(v))); }
  if (id.startsWith("zstart:")) { show(v + "%"); return zoneSetQuiet(id.slice(7), (s) => (s.start = v / 100)); }
  if (id.startsWith("zspan:")) { show(v + "%"); return zoneSetQuiet(id.slice(6), (s) => (s.span = v / 100)); }
  if (id === "kbmode") { S.kb.light.mode = Number(v); S.kb.light.option = 0; return render(); }
  if (id === "kbbright") { S.kb.light.brightness = Number(v); return show(v + "/4"); }
  if (id === "kbspeed") { S.kb.light.speed = Number(v); return show(v + "/4"); }
  if (id.startsWith("sw:")) { const f = id.slice(3); stageSw(f, Number(v)); show(Number(v).toFixed(2) + " mm"); return; }
  if (id === "fccrit") { fc().critical_temp_c = Number(v); show(v + " °C"); return saveCfg(); }
  if (id === "fchyst") { curveFor(S.curveCh).hysteresis_c = Number(v); show(v + " °C"); return saveCfg(); }
  if (id === "fcmin") { curveFor(S.curveCh).min_duty = Number(v); show(v + "%"); return saveCfg(); }
  if (id === "fcfixed") { curveFor(S.curveCh).fixed_duty = Number(v); show(v + "%"); return saveCfg(); }
  if (id === "fcsensor") { if (v) { const c = curveFor(S.curveCh); if (!c.sensors.includes(v)) c.sensors.push(v); saveCfg(true); } return; }
  if (id.startsWith("alert:")) {
    const sid = id.slice(6), n = parseFloat(v);
    S.cfg.alerts = (S.cfg.alerts || []).filter((a) => a.sensor !== sid);
    if (Number.isFinite(n)) S.cfg.alerts.push({ sensor: sid, above: n, enabled: true });
    return saveCfg();
  }
  if (id.startsWith("prog:")) return;
  if (id.startsWith("mdpi:")) { const i = Number(id.slice(5)); const n = clamp(Math.round((parseInt(v) || 100) / 100) * 100, 100, 18000); S.cfg.mouse.dpis[i] = n; return saveCfg(); }
  if (id === "mdeb") { S.cfg.mouse.debounce_ms = Number(v); show(v + " ms"); return saveCfg(); }
  if (id === "msleep") { S.cfg.mouse.sleep_s = Number(v); show(v + " s"); return saveCfg(); }
  if (id === "mdeep") { S.cfg.mouse.deep_sleep_min = Number(v); show(v + " min"); return saveCfg(); }
  if (id === "sensq") { S.sensQuery = v; render(); const el2 = $("#sensQ"); if (el2) { el2.focus(); el2.setSelectionRange(v.length, v.length); } return; }
  if (id.startsWith("slabel:")) { const t = v.trim(); return setSensPrefs(id.slice(7), (p) => (p.label = t || null)); }
  if (id.startsWith("fanlabel:")) { const t = v.trim(); return setFanPrefs(Number(id.slice(9)), (p) => (p.label = t || null)); }
  if (id === "mname") { S.cfg.macro_names[S.kb.msel] = v; return saveCfg(); }
  if (id === "mrepeat") { draftMacro().repeat = clamp(parseInt(v) || 1, 1, 9999); $('[data-a="msave"]').disabled = false; return; }
  if (id.startsWith("mdelay:")) { draftMacro().events[Number(id.slice(7))].delay_ms = clamp(parseInt(v) || 0, 0, 65535); $('[data-a="msave"]').disabled = false; return; }
}
function zoneSetQuiet(key, fn) {
  const z = devices().flatMap((d) => d.zones).find((z) => z.key === key);
  S.cfg.zones[key] = S.cfg.zones[key] || { ...(z ? z.settings : {}) };
  fn(S.cfg.zones[key]);
  saveCfg();
}

document.addEventListener("click", (ev) => {
  const key = ev.target.closest(".key");
  if (key) return keyClick(Number(key.dataset.slot), ev);
  const a = ev.target.closest("[data-a]");
  if (a && actions[a.dataset.a]) actions[a.dataset.a](a, ev);
});
document.addEventListener("input", (ev) => { if (ev.target.dataset.in) onInput(ev.target); });
document.addEventListener("change", (ev) => { if (ev.target.matches("input[type=range]") && ev.target.dataset.in?.startsWith("sw:")) render(); });

function keyClick(slot, ev) {
  const K = S.kb;
  if (K.tab === "lighting") {
    if (K.painting) { K.paint[slot] = K.paint[slot] && hex(K.paint[slot]) === hex(K.brush) ? null : { ...K.brush }; }
    return;
  }
  if (K.tab === "actuation" || ev.shiftKey || ev.ctrlKey) {
    if (K.sel.has(slot)) K.sel.delete(slot); else K.sel.add(slot);
  } else {
    K.sel = new Set([slot]);
  }
  render();
}

// Macro recording: real key presses in the window become steps.
function recordKey(ev, down) {
  const K = S.kb;
  if (!K.recording || S.page !== "keyboard" || K.tab !== "macros") return;
  const u = KEYS.CODE_TO_USAGE[ev.code];
  if (!u) return;
  ev.preventDefault();
  const now = performance.now();
  const m = K.mdraft;
  if (m.events.length) m.events[m.events.length - 1].delay_ms = clamp(Math.round(now - K.lastEv), 1, 5000);
  if (ev.repeat) return;
  m.events.push({ code: u, down, delay_ms: 20 });
  K.lastEv = now;
  render();
}
function mouseRecord(e, down) {
  if (!S.mrec || S.page !== "mouse") return false;
  if (e.repeat) { e.preventDefault(); return true; }
  e.preventDefault();
  const now = performance.now();
  if (S.mrecSteps.length) S.mrecSteps[S.mrecSteps.length - 1].delay_ms = Math.min(5000, Math.round(now - S.mrecLast));
  S.mrecLast = now;
  if (S.mrecSteps.length < 64) S.mrecSteps.push({ vk: e.keyCode, down, delay_ms: 20, name: e.key === " " ? "Space" : e.key.length === 1 ? e.key.toUpperCase() : e.key });
  const sp = $(".srow .recording")?.closest(".srow")?.querySelector(".t span");
  if (sp) sp.textContent = stepsText(S.mrecSteps);
  return true;
}
window.addEventListener("keyup", (e) => { mouseRecord(e, false); });
window.addEventListener("keydown", (e) => {
  if (mouseRecord(e, true)) return;
  if (e.key === "Enter" && e.target.matches && e.target.matches("[data-fanedit]")) { S.fanEdit = null; render(); return; }
  if (e.key === "Enter" && e.target.matches && e.target.matches("[data-sensedit]")) { S.sensEdit = null; render(); return; }
  if (e.key === "Enter" && e.target.matches && e.target.matches("[data-alertedit]")) { S.alertEdit = null; render(); return; }
  if (e.key === "Enter" && e.target.matches && e.target.matches("[data-prog]")) { addProgram(e.target.dataset.prog, e.target.value); return; }
  recordKey(e, true);
});
window.addEventListener("keyup", (e) => recordKey(e, false));

// Sync line: drag a zone anywhere and it stays where you let go. Drag its left
// or right edge to make it shorter or longer on the line.
document.addEventListener("pointerdown", (ev) => {
  const chip = ev.target.closest("[data-drag]");
  if (!chip || ev.button !== 0) return;
  const track = $("#track");
  const key = chip.dataset.drag;
  const dz = devices().flatMap((d) => d.zones).find((z) => z.key === key);
  const z = { ...(dz ? dz.settings : {}), ...(S.cfg.zones[key] || {}) };
  if (!dz && !S.cfg.zones[key]) return;
  const grip = ev.target.closest("[data-grip]")?.dataset.grip || null;
  S.dragging = true;
  const span0 = clamp(Number(z.span) || 0.1, 0.02, 1);
  const start0 = clamp(Number(z.start) || 0, 0, 1 - span0);
  const box = track.getBoundingClientRect(), W = box.width - 24;
  const startX = ev.clientX, startY = ev.clientY, top0 = chip.offsetTop;
  const maxTop = Math.max(12, track.clientHeight - chip.offsetHeight - 6);
  let moved = false, ns = start0, nspan = span0, row = (top0 - 12) / 36;
  chip.setPointerCapture(ev.pointerId);
  const move = (e) => {
    if (!moved && Math.abs(e.clientX - startX) + Math.abs(e.clientY - startY) < 3) return;
    moved = true;
    chip.classList.add("lifted");
    const dx = (e.clientX - startX) / W;
    if (grip === "l") {
      ns = clamp(start0 + dx, 0, start0 + span0 - 0.02);
      nspan = start0 + span0 - ns;
    } else if (grip === "r") {
      nspan = clamp(span0 + dx, 0.02, 1 - start0);
    } else {
      ns = clamp(start0 + dx, 0, 1 - span0);
      const top = clamp(top0 + (e.clientY - startY), 12, maxTop);
      row = (top - 12) / 36;
      chip.style.top = top + "px";
    }
    chip.style.left = `calc(12px + (100% - 24px) * ${ns})`;
    chip.style.width = `calc((100% - 24px) * ${nspan})`;
  };
  const up = () => {
    chip.removeEventListener("pointermove", move);
    S.dragging = false;
    if (!moved) return; // a click, or the first half of a double-click
    zoneSetQuiet(key, (s) => { s.start = ns; s.span = nspan; s.row = Math.round(row * 100) / 100; });
    render();
  };
  chip.addEventListener("pointermove", move);
  chip.addEventListener("pointerup", up, { once: true });
});
// Double-click a chip to flash that zone white for a few seconds.
document.addEventListener("dblclick", (ev) => {
  const chip = ev.target.closest("[data-drag]");
  if (chip) identifyZone(chip.dataset.drag);
});
function identifyZone(key) {
  const z = devices().flatMap((d) => d.zones.map((z) => ({ ...z, dev: d.name }))).find((z) => z.key === key);
  invoke("identify", { key }).catch(() => {});
  toast(z ? `Flashing ${z.dev.replace(" (demo)", "")}: ${z.name}` : "Flashing");
}

// Window buttons (the window has no system frame).
$("#wmin").onclick = () => appWin && appWin.minimize();
$("#wmax").onclick = () => appWin && appWin.toggleMaximize();
$("#wclose").onclick = () => (S.cfg?.keep_running_on_close ? appWin && appWin.hide() : invoke("quit"));
let resizeT = 0;
window.addEventListener("resize", () => { clearTimeout(resizeT); resizeT = setTimeout(() => S.page === "keyboard" && render(), 120); });

// ------------------------------------------------------------------ start
(async function start() {
  try {
    S.cfg = await invoke("get_config");
    S.st = await invoke("state");
    S.autostart = await invoke("autostart").catch(() => false);
    S.mouseFound = await invoke("mouse_find").catch(() => null);
    const p = await invoke("initial_page").catch(() => null);
    if (p) { const [pg, tab] = p.split("/"); S.page = pg; if (tab) S.kb.tab = tab; if (pg === "effects" && tab) S.fxcat = tab; if (pg === "scene" && tab === "sync") setTimeout(() => $("#track")?.scrollIntoView(), 900); if (pg === "fans" && tab && tab.startsWith("curve")) { S.curveCh = Number(tab.slice(5)); await loadSensors(); setTimeout(() => $(".curveed")?.scrollIntoView(), 600); } }
    if (p && S.page === "keyboard") {
      // Screenshots: start with something selected.
      S.layout = await invoke("kb_layout");
      const pick = S.kb.tab === "actuation" ? [0x1a, 0x04, 0x16, 0x07] : S.kb.tab === "keymap" ? [0x39] : S.kb.tab === "macros" ? [0x3a] : [];
      S.kb.sel = new Set(S.layout.filter((k) => pick.includes(k.usage)).map((k) => k.slot));
    }
  } catch (e) {
    document.body.innerHTML = `<div class="empty"><b>ArkSense's engine didn't start</b>${esc(e)}</div>`;
    return;
  }
  S.cfg.macro_names = S.cfg.macro_names || {};
  setAccent();
  render();
  if (S.page === "keyboard" && S.kb.tab === "macros") loadMacro(0);
  poll();
  requestAnimationFrame(tick);
  setTimeout(() => checkUpdates(false), 4000);
  setInterval(() => checkUpdates(false), 6 * 3600 * 1000);
})();

// ---- curve point dragging
function curvePoint(ev, svg) {
  const r = svg.getBoundingClientRect();
  const vb = svg.viewBox.baseVal;
  const px = ((ev.clientX - r.left) / r.width) * vb.width, py = ((ev.clientY - r.top) / r.height) * vb.height;
  const L = 44, B = 30, T = 12, R = 14;
  return [clamp(20 + ((px - L) / (vb.width - L - R)) * 90, 0, 120), clamp((1 - (py - T) / (vb.height - T - B)) * 100, 0, 100)];
}
document.addEventListener("pointerdown", (ev) => {
  const pt = ev.target.closest && ev.target.closest("[data-pt]");
  if (!pt || ev.button !== 0) return;
  const svg = pt.closest("svg");
  const k = Number(pt.dataset.pt);
  const c = curveFor(Number(svg.dataset.i));
  S.curveDrag = true;
  ev.preventDefault();
  const move = (e) => {
    const s = $("#curveSvg");
    if (!s) return;
    let [t, d] = curvePoint(e, s);
    const prev = c.points[k - 1], next = c.points[k + 1];
    t = clamp(Math.round(t), prev ? prev[0] + 1 : 0, next ? next[0] - 1 : 120);
    d = clamp(Math.round(d), prev ? prev[1] : 0, next ? next[1] : 100);
    c.points[k] = [t, d];
    redrawCurve();
  };
  const up = () => { window.removeEventListener("pointermove", move); S.curveDrag = false; saveCfg(); redrawCurve(); };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", up, { once: true });
});
document.addEventListener("dblclick", (ev) => {
  const svg = ev.target.closest && ev.target.closest("#curveSvg");
  if (!svg) return;
  const c = curveFor(Number(svg.dataset.i));
  if (c.points.length >= 16) return toast("A curve can have 16 points at most", true);
  const [t] = curvePoint(ev, svg);
  const tt = Math.round(t);
  if (c.points.some((p) => p[0] === tt)) return;
  const i = c.points.findIndex((p) => p[0] > tt);
  const at = i < 0 ? c.points.length : i;
  const prev = c.points[at - 1], next = c.points[at];
  const d = prev && next ? Math.round(prev[1] + ((tt - prev[0]) / (next[0] - prev[0])) * (next[1] - prev[1])) : (prev || next)[1];
  c.points.splice(at, 0, [tt, d]);
  saveCfg(); redrawCurve();
});
document.addEventListener("contextmenu", (ev) => {
  const pt = ev.target.closest && ev.target.closest("[data-pt]");
  if (!pt) return;
  ev.preventDefault();
  const c = curveFor(Number(pt.closest("svg").dataset.i));
  if (c.points.length <= 2) return toast("A curve needs at least 2 points", true);
  c.points.splice(Number(pt.dataset.pt), 1);
  saveCfg(); redrawCurve();
});
