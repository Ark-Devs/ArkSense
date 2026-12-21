//! Settings, saved as JSON in %APPDATA%\ArkSense\config.json.

use crate::effect::Effect;
use crate::Rgb;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExitBehavior {
    /// Hand every device back to its own built-in rainbow.
    HardwareRainbow,
    /// Leave the last colour showing (the static colour of the scene).
    KeepColor,
    /// Turn lights off.
    Off,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZoneSettings {
    pub enabled: bool,
    /// LED count, for zones the hardware can't report (ARGB headers).
    pub leds: usize,
    /// Where the zone sits on the sync line, 0..1.
    pub start: f32,
    pub span: f32,
    /// Run the effect backwards along this zone.
    pub reverse: bool,
    /// How far down the sync line picture the chip sits, in rows (fractions
    /// allowed: it stays exactly where you dropped it). Only for the picture;
    /// below 0 lets the app pick.
    pub row: f32,
}

impl Default for ZoneSettings {
    fn default() -> Self {
        ZoneSettings { enabled: true, leds: 0, start: 0.0, span: 1.0, reverse: false, row: -1.0 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WledEntry {
    pub host: String,
    pub name: String,
    pub enabled: bool,
}

impl Default for WledEntry {
    fn default() -> Self {
        WledEntry { host: String::new(), name: "WLED".into(), enabled: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardSettings {
    pub enabled: bool,
    /// Also drive the side light strip.
    pub side_light: bool,
    /// Never write to the keyboard more often than this. Its settings live in
    /// the board, so fast writes are pointless and may wear it.
    pub min_write_interval_ms: u64,
    /// The light bar along the top of the R85 HE (the protocol calls it the
    /// side light): follow the scene, or show its own look.
    pub light_bar: LightBar,
}

impl Default for KeyboardSettings {
    fn default() -> Self {
        KeyboardSettings { enabled: true, side_light: true, min_write_interval_ms: 3000, light_bar: LightBar::default() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LightBar {
    pub follow_scene: bool,
    /// 0 off, 1 static, 2 breathing, 3 neon, 4 wave, 5 snake.
    pub mode: u8,
    pub color: Rgb,
    /// 0..=4.
    pub brightness: u8,
    /// 0..=4.
    pub speed: u8,
    /// While following the keys: steps faster (+) or slower (-) than the keys.
    /// The bar runs its own animation much faster than the key grid at the
    /// same setting, so it starts two steps slower.
    pub follow_speed_offset: i8,
}

impl Default for LightBar {
    fn default() -> Self {
        LightBar {
            follow_scene: true,
            mode: 1,
            color: Rgb::new(0, 120, 255),
            brightness: 4,
            speed: 2,
            follow_speed_offset: -2,
        }
    }
}

/// One setting an imported effect declares with a `<meta property=…>` tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ImportProp {
    pub property: String,
    pub label: String,
    /// number, hue, boolean, color, textfield or list.
    pub kind: String,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub default: String,
    pub values: Vec<String>,
}

/// An effect file you imported. The file itself is kept in
/// `%APPDATA%\ArkSense\effects\<id>.html`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ImportedEffect {
    pub id: String,
    pub name: String,
    pub description: String,
    pub publisher: String,
    pub props: Vec<ImportProp>,
    /// Your values for its settings, by property name.
    pub values: BTreeMap<String, String>,
}

/// Game mode. Counter-Strike 2 sends its state to ArkSense through Valve's
/// Game State Integration: a small file in CS2's cfg folder tells the game to
/// post to this local port. Nothing reads or touches the game's memory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameSettings {
    pub enabled: bool,
    pub port: u16,
    /// Shared secret in the cfg file, so only CS2 is listened to.
    pub token: String,
    pub colors: crate::game::GameColors,
    pub flash: bool,
    pub fire: bool,
}

impl Default for GameSettings {
    fn default() -> Self {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        GameSettings {
            enabled: true,
            port: 3471,
            token: format!("arksense-{:x}", (n as u64) ^ ((n >> 64) as u64).rotate_left(17) ^ 0x5bd1_e995_a5a5_3c3c),
            colors: crate::game::GameColors::default(),
            flash: true,
            fire: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub effect: Effect,
    /// Your last settings for each effect, keyed by effect name, so switching
    /// back to one brings back the colours and speed you gave it.
    pub effect_memory: BTreeMap<String, Effect>,
    /// Effects starred in the library.
    pub effect_favs: Vec<String>,
    pub game: GameSettings,
    /// Effect files you imported.
    pub imported: Vec<ImportedEffect>,
    /// Saved scenes by name.
    pub presets: BTreeMap<String, Effect>,
    /// Frames per second for devices that stream (Aura, WLED).
    pub fps: u32,
    pub on_exit: ExitBehavior,
    /// Closing the window minimises instead of quitting.
    pub keep_running_on_close: bool,
    pub start_minimized: bool,
    pub wled: Vec<WledEntry>,
    pub keyboard: KeyboardSettings,
    /// Per-zone settings keyed by a stable zone id (e.g. "aura:0B05:18F3:argb1").
    pub zones: BTreeMap<String, ZoneSettings>,
    /// Run the fan control loop when the app has admin rights.
    pub fans_enabled: bool,
    /// Your names for keyboard macro slots.
    pub macro_names: BTreeMap<u8, String>,
    /// Your names, hiding and logging choices for sensor readings, keyed by reading id.
    pub sensors: BTreeMap<String, SensorPrefs>,
    pub sensor_log_interval_s: u32,
    /// Lighting plus fan curves, switched by hand or when a program starts.
    pub profiles: Vec<Profile>,
    /// The profile used when none of the listed programs is running.
    pub default_profile: Option<String>,
    /// Switch profiles on their own when a listed program starts or quits.
    pub profile_auto: bool,
    /// Warn when a reading goes above a limit.
    pub alerts: Vec<Alert>,
    /// Mouse settings and button bindings.
    pub mouse: MouseSettings,
    /// The small always-on-top window for games.
    pub overlay: OverlaySettings,
    /// ArkSense's own fan curves (used instead of fanctl.toml once turned on).
    pub fan_control: FanControl,
    /// Devices found by OpenRGB's SDK server, for hardware ArkSense has no driver for.
    pub openrgb: OpenRgbSettings,
    /// Set after the first start turns on "Start with Windows", so turning it off sticks.
    pub autostart_offered: bool,
    /// The hardware scan was shown once, on first start.
    pub scan_seen: bool,
    /// Your names and visibility for fan headers, keyed by channel number ("1", "2", ...).
    pub fan_channels: BTreeMap<String, FanChannelPrefs>,
    /// Each driver's own settings, keyed by driver id (the folder name under
    /// drivers/). A driver only ever sees its own entry.
    pub drivers: BTreeMap<String, serde_json::Value>,
    /// What each screen shows, keyed by the screen's key.
    pub displays: BTreeMap<String, crate::display::DisplaySettings>,
    /// Look on GitHub for a newer ArkSense and say so on the home page.
    pub check_updates: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub effect: Effect,
    /// None leaves the fans as they are when this profile comes on.
    pub fan_control: Option<FanControl>,
    /// Program file names, e.g. "cs2.exe". Any of them running turns this profile on.
    pub programs: Vec<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Profile { name: String::new(), effect: Effect::default(), fan_control: None, programs: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MouseSettings {
    /// Attack Shark R1: six DPI stages and the one in use (1-6).
    pub dpis: [u32; 6],
    pub active_stage: u8,
    pub angle_snap: bool,
    pub ripple_control: bool,
    pub polling_hz: u32,
    pub debounce_ms: u8,
    pub sleep_s: f32,
    pub deep_sleep_min: u8,
    /// Software bindings for any mouse: "middle", "back", "forward".
    pub buttons: BTreeMap<String, Vec<MacroStep>>,
}

impl Default for MouseSettings {
    fn default() -> Self {
        MouseSettings {
            dpis: [400, 800, 1600, 3200, 6400, 12_800],
            active_stage: 2,
            angle_snap: false,
            ripple_control: false,
            polling_hz: 1000,
            debounce_ms: 8,
            sleep_s: 1.0,
            deep_sleep_min: 10,
            buttons: BTreeMap::new(),
        }
    }
}

/// One key going down or up, then a pause.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroStep {
    /// Windows virtual-key code.
    pub vk: u16,
    pub down: bool,
    pub delay_ms: u32,
    /// What the key is called, for the screen.
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alert {
    /// Sensor reading id.
    pub sensor: String,
    pub above: f64,
    pub enabled: bool,
}

impl Default for Alert {
    fn default() -> Self {
        Alert { sensor: String::new(), above: 85.0, enabled: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlaySettings {
    /// Reading ids to show, in order.
    pub sensors: Vec<String>,
    /// Global shortcut that shows and hides it.
    pub hotkey: String,
    /// "top-left", "top-right", "bottom-left" or "bottom-right".
    pub corner: String,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        OverlaySettings { sensors: Vec::new(), hotkey: "Ctrl+Shift+O".into(), corner: "top-left".into() }
    }
}

/// Which profile should be on, given the programs running now (lower-case file names).
pub fn pick_profile<'a>(cfg: &'a Config, running: &[String]) -> Option<&'a Profile> {
    cfg.profiles
        .iter()
        .find(|p| p.programs.iter().any(|x| running.iter().any(|r| r.eq_ignore_ascii_case(x.trim()))))
        .or_else(|| cfg.default_profile.as_ref().and_then(|d| cfg.profiles.iter().find(|p| &p.name == d)))
}

/// Fan curves made in ArkSense. They become a fanctl config in memory, so fanctl's
/// safety rules all apply: pump floor, critical temperature, lost sensor = 100%.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FanControl {
    /// Use these curves instead of fanctl.toml.
    pub enabled: bool,
    /// You've checked which header is which (fanctl's channels_checked). Until then
    /// the curves are only simulated.
    pub headers_checked: bool,
    /// Every controlled header goes to 100% if a curve's sensor reaches this.
    pub critical_temp_c: f32,
    /// Keyed by channel number ("1".."7").
    pub channels: BTreeMap<String, FanCurve>,
}

impl Default for FanControl {
    fn default() -> Self {
        FanControl { enabled: false, headers_checked: false, critical_temp_c: 90.0, channels: BTreeMap::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FanCurve {
    /// "bios", "fixed" or "curve".
    pub mode: String,
    pub pump: bool,
    /// Sensor reading ids (from the Sensors page). The hottest one drives the curve.
    pub sensors: Vec<String>,
    /// [temperature °C, duty %] points, rising.
    pub points: Vec<[f32; 2]>,
    pub hysteresis_c: f32,
    pub fixed_duty: f32,
    pub min_duty: Option<f32>,
    pub allow_stop: bool,
}

impl Default for FanCurve {
    fn default() -> Self {
        FanCurve {
            mode: "bios".into(),
            pump: false,
            sensors: Vec::new(),
            points: vec![[30.0, 25.0], [50.0, 40.0], [70.0, 70.0], [85.0, 100.0]],
            hysteresis_c: 3.0,
            fixed_duty: 50.0,
            min_duty: None,
            allow_stop: false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SensorPrefs {
    pub label: Option<String>,
    pub hidden: Option<bool>,
    /// Include in the CSV log. None means yes, while the reading is shown.
    pub log: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenRgbSettings {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    /// Start the OpenRGB that ArkSense downloaded, hidden, while ArkSense runs.
    pub builtin: bool,
}

impl Default for OpenRgbSettings {
    fn default() -> Self {
        OpenRgbSettings { enabled: true, host: "127.0.0.1".into(), port: 6742, builtin: true }
    }
}

/// How one fan header shows in ArkSense. Display only: nothing here changes fan control.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FanChannelPrefs {
    /// Your name for the header, e.g. "Radiator (3 fans)". None shows the chip's name.
    pub label: Option<String>,
    /// Some(true) hides it, Some(false) always shows it. None means "hide while it reads 0 rpm".
    pub hidden: Option<bool>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            effect: Effect::default(),
            effect_memory: BTreeMap::new(),
            effect_favs: Vec::new(),
            game: GameSettings::default(),
            imported: Vec::new(),
            presets: BTreeMap::new(),
            fps: 30,
            on_exit: ExitBehavior::HardwareRainbow,
            keep_running_on_close: true,
            start_minimized: false,
            wled: Vec::new(),
            keyboard: KeyboardSettings::default(),
            zones: BTreeMap::new(),
            fans_enabled: true,
            macro_names: BTreeMap::new(),
            fan_channels: BTreeMap::new(),
            drivers: BTreeMap::new(),
            displays: BTreeMap::new(),
            check_updates: true,
            autostart_offered: false,
            scan_seen: false,
            openrgb: OpenRgbSettings::default(),
            sensors: BTreeMap::new(),
            sensor_log_interval_s: 1,
            fan_control: FanControl::default(),
            profiles: Vec::new(),
            default_profile: None,
            profile_auto: true,
            alerts: Vec::new(),
            overlay: OverlaySettings::default(),
            mouse: MouseSettings::default(),
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).with_context(|| format!("reading {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    /// Write to a temp file and rename, so a crash never leaves half a file.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn fps_clamped(&self) -> u32 {
        self.fps.clamp(5, 60)
    }
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = base.join("ArkSense");
    // The app was called ArkLight before 0.3: carry its settings over once.
    let old = base.join("ArkLight");
    if !dir.exists() && old.join("config.json").exists() {
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::copy(old.join("config.json"), dir.join("config.json"));
        }
    }
    dir
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_partial_files() {
        let dir = std::env::temp_dir().join(format!("arklight-test-{}", std::process::id()));
        let p = dir.join("config.json");
        let mut c = Config::default();
        c.wled.push(WledEntry { host: "192.168.1.50".into(), ..Default::default() });
        c.save(&p).unwrap();
        assert_eq!(Config::load(&p).unwrap(), c);
        // Old or hand-edited files with missing fields still load.
        std::fs::write(&p, r#"{"fps": 45}"#).unwrap();
        assert_eq!(Config::load(&p).unwrap().fps, 45);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod fan_prefs_tests {
    use super::*;

    #[test]
    fn old_config_without_fan_prefs_still_loads() {
        let c: Config = serde_json::from_str(r#"{"fps": 24}"#).unwrap();
        assert_eq!(c.fps, 24);
        assert!(c.fan_channels.is_empty());
    }

    #[test]
    fn fan_prefs_round_trip() {
        let mut c = Config::default();
        c.fan_channels.insert("2".into(), FanChannelPrefs { label: Some("Radiator (3 fans)".into()), hidden: Some(false) });
        let back: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back.fan_channels["2"].label.as_deref(), Some("Radiator (3 fans)"));
        assert_eq!(back.fan_channels["2"].hidden, Some(false));
    }
}

#[cfg(test)]
mod profile_tests {
    use super::*;

    #[test]
    fn a_running_game_wins_over_the_default() {
        let mut c = Config::default();
        c.profiles.push(Profile { name: "Work".into(), ..Default::default() });
        c.profiles.push(Profile { name: "Game".into(), programs: vec!["CS2.exe".into()], ..Default::default() });
        c.default_profile = Some("Work".into());
        assert_eq!(pick_profile(&c, &["explorer.exe".into()]).unwrap().name, "Work");
        assert_eq!(pick_profile(&c, &["explorer.exe".into(), "cs2.exe".into()]).unwrap().name, "Game");
        c.default_profile = None;
        assert!(pick_profile(&c, &[]).is_none());
    }
}
