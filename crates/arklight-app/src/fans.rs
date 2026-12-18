//! Fans: runs the existing fanctl engine (curves, safety rules, BIOS hand-back)
//! on a background thread and shares what it sees with the UI and the
//! temperature lighting effect.
//!
//! Needs administrator rights and the PawnIO driver, exactly like fanctl. Nothing
//! is written to the fan chip until `channels_checked = true` in fanctl's own
//! config file, and fans go back to the BIOS when ArkSense exits.

use fanctl_core::engine::Reason;
use fanctl_hw::runner::{self, RunOptions};
use fanctl_hw::session::Session;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "kind", content = "detail")]
pub enum FanStatus {
    Starting,
    Disabled,
    NeedsAdmin,
    /// Driver or chip problem, with the reason.
    Unavailable(String),
    /// Reading sensors only: no fanctl config yet.
    MonitorOnly,
    /// Running curves (or simulating them when `dry_run`).
    Running,
    Stopped(String),
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ChannelView {
    pub index: usize,
    pub name: String,
    pub rpm: Option<u32>,
    pub duty: f32,
    pub target: Option<f32>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FanView {
    pub status: FanStatus,
    pub chip: String,
    pub temps: Vec<(String, f32)>,
    /// Voltages, core temperatures, clocks and power from the fan chip and CPU.
    #[serde(skip)]
    pub extra: Vec<fanctl_core::hw::ExtraReading>,
    pub channels: Vec<ChannelView>,
    pub dry_run: bool,
    pub paused: bool,
    pub warnings: Vec<String>,
    pub config_path: PathBuf,
    pub recovered: Option<String>,
}

impl Default for FanView {
    fn default() -> Self {
        FanView {
            status: FanStatus::Starting,
            chip: String::new(),
            temps: Vec::new(),
            extra: Vec::new(),
            channels: Vec::new(),
            dry_run: true,
            paused: false,
            warnings: Vec::new(),
            config_path: fanctl_core::state::default_config_path(),
            recovered: None,
        }
    }
}

pub struct FanState {
    pub view: Mutex<FanView>,
    /// UI switch: hand every fan back to the BIOS (fanctl's pause).
    pub pause: AtomicBool,
    pub stop: AtomicBool,
    /// Set once the fan thread has handed every channel back to the BIOS.
    pub released: AtomicBool,
    /// Ends the current control loop so it restarts with new curves (or stops).
    pub interrupt: AtomicBool,
    /// ArkSense's own curves, as last saved.
    pub control: Mutex<arklight_core::config::FanControl>,
    /// Every sensor reading, so a curve can follow any of them.
    pub sensors: Mutex<Option<crate::sensors::Hub>>,
    /// Where the running curves came from, for the Fans page.
    pub source: Mutex<String>,
}

pub type FanShared = Arc<FanState>;

/// `--demo`: a simulated fan chip, no driver, nothing written.
pub static DEMO: AtomicBool = AtomicBool::new(false);

pub fn new_shared() -> FanShared {
    Arc::new(FanState {
        view: Mutex::new(FanView::default()),
        pause: AtomicBool::new(false),
        stop: AtomicBool::new(false),
        released: AtomicBool::new(false),
        interrupt: AtomicBool::new(false),
        control: Mutex::new(Default::default()),
        sensors: Mutex::new(None),
        source: Mutex::new(String::new()),
    })
}

fn set_status(s: &FanShared, st: FanStatus) {
    s.view.lock().unwrap_or_else(|e| e.into_inner()).status = st;
}

/// CPU temperature for the lighting effect: the package sensor when it's there.
pub fn cpu_temp(s: &FanShared) -> Option<f32> {
    let v = s.view.lock().ok()?;
    ["cpu_package", "CPUTIN"]
        .iter()
        .find_map(|name| v.temps.iter().find(|(n, _)| n == name).map(|(_, t)| *t))
}

pub fn spawn(shared: FanShared, enabled: bool) -> Option<std::thread::JoinHandle<()>> {
    if !enabled {
        set_status(&shared, FanStatus::Disabled);
        return None;
    }
    Some(
        std::thread::Builder::new()
            .name("arklight-fans".into())
            .spawn(move || run(shared))
            .expect("fan thread"),
    )
}

fn reason_label(r: Reason) -> &'static str {
    match r {
        Reason::Curve => "curve",
        Reason::Fixed => "fixed",
        Reason::Holding => "holding",
        Reason::Critical => "CRITICAL TEMP",
        Reason::SensorLost => "sensor lost",
    }
}

fn run(shared: FanShared) {
    run_inner(&shared);
    shared.released.store(true, Ordering::SeqCst);
}

fn run_inner(shared: &FanShared) {
    let shared = shared.clone();
    let demo = DEMO.load(Ordering::Relaxed);
    if !demo && !fanctl_hw::is_elevated() {
        set_status(&shared, FanStatus::NeedsAdmin);
        return;
    }
    if demo {
        // No Session: it would touch fanctl's crash-recovery file.
        demo_loop(&shared);
        return;
    }
    let hw = match fanctl_hw::open(&fanctl_hw::OpenOptions::default()) {
        Ok(h) => h,
        Err(e) => {
            set_status(&shared, FanStatus::Unavailable(format!("{e:#}")));
            return;
        }
    };
    let chip = hw.describe();
    let hw: Box<dyn fanctl_core::hw::FanHardware> = Box::new(WithSensors { inner: hw, shared: shared.clone() });
    let (session, recovered) = match Session::start(hw) {
        Ok(s) => s,
        Err(e) => {
            set_status(&shared, FanStatus::Unavailable(format!("{e:#}")));
            return;
        }
    };
    // A second copy of the exe watches this one. If ArkSense is killed outright
    // (Task Manager, a hang), the watchdog hands the fans back to the BIOS.
    spawn_watchdog();
    {
        let mut v = shared.view.lock().unwrap_or_else(|e| e.into_inner());
        v.chip = chip;
        v.recovered = recovered;
    }
    loop {
        shared.interrupt.store(false, Ordering::SeqCst);
        let (cfg, source) = control_config(&shared);
        *shared.source.lock().unwrap_or_else(|e| e.into_inner()) = source;
        match cfg {
            Some(cfg) => run_curves(&session, cfg, &shared),
            None => monitor(&session, &shared),
        }
        if shared.stop.load(Ordering::SeqCst) {
            break;
        }
        log::info!("fan curves changed; reloading");
    }
    // Dropping the session hands every touched channel back to the BIOS.
    drop(session);
}

fn demo_loop(shared: &FanShared) {
    let mut hw = fanctl_core::hw::MockHardware::new(7);
    {
        let mut v = shared.view.lock().unwrap_or_else(|e| e.into_inner());
        v.chip = fanctl_core::hw::FanHardware::describe(&hw);
        v.status = FanStatus::MonitorOnly;
    }
    // Like a typical build: radiator fans chained on one header, case fans on another,
    // the AIO pump on its own, and the rest of the headers empty (0 rpm).
    let names = ["CHA_FAN1", "CPU_FAN", "CHA_FAN2", "CHA_FAN3", "CHA_FAN4", "W_PUMP", "AIO_PUMP"];
    let start = std::time::Instant::now();
    while !shared.stop.load(Ordering::SeqCst) {
        let t = start.elapsed().as_secs_f32();
        hw.temps.insert("cpu_package".into(), 52.0 + 14.0 * (t * 0.15).sin());
        if let Ok(s) = fanctl_core::hw::FanHardware::read(&mut hw) {
            let mut v = shared.view.lock().unwrap_or_else(|e| e.into_inner());
            v.temps = s.temps.iter().map(|(k, t)| (k.clone(), *t)).collect();
            v.channels = s
                .channels
                .iter()
                .enumerate()
                .map(|(i, c)| ChannelView {
                    index: i + 1,
                    name: names.get(i).map(|n| format!("{n}?")).unwrap_or_default(),
                    rpm: Some(match i {
                        0 | 2 => 700 + (c.duty_pct * 9.0) as u32 + i as u32 * 37,
                        6 => 2600,
                        _ => 0,
                    }),
                    duty: c.duty_pct,
                    target: None,
                    reason: None,
                })
                .collect();
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

// ---------------------------------------------------------------- failsafe watchdog

/// Start `arksense.exe --fan-watchdog <pid>` next to us. It inherits admin rights.
fn spawn_watchdog() {
    let Ok(exe) = std::env::current_exe() else { return };
    let pid = std::process::id().to_string();
    let mut cmd = std::process::Command::new(exe);
    cmd.args(["--fan-watchdog", &pid]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    match cmd.spawn() {
        Ok(_) => log::info!("fan watchdog started"),
        Err(e) => log::warn!("fan watchdog could not start: {e}"),
    }
}

/// The watchdog's whole job: wait for ArkSense to end. A clean exit deletes fanctl's
/// saved-BIOS-settings file; if that file is still there, ArkSense died while holding
/// the fans, so open the chip and put the BIOS settings back.
pub fn watchdog_main(pid: u32) {
    wait_for_process(pid);
    std::thread::sleep(Duration::from_millis(800));
    let state = fanctl_core::state::state_path();
    if !state.exists() {
        return; // clean exit, nothing to do
    }
    log::warn!("ArkSense ended without releasing the fans; restoring BIOS control");
    match fanctl_hw::open(&fanctl_hw::OpenOptions::default()).and_then(Session::start) {
        Ok((session, recovered)) => {
            log::info!("watchdog: {}", recovered.unwrap_or_else(|| "nothing to restore".into()));
            drop(session);
        }
        Err(e) => log::warn!("watchdog could not restore fans: {e:#}. They return to the BIOS at the next start or reboot."),
    }
}

#[cfg(windows)]
fn wait_for_process(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, INFINITE};
    const SYNCHRONIZE: u32 = 0x0010_0000;
    unsafe {
        let h = OpenProcess(SYNCHRONIZE, 0, pid);
        if h.is_null() {
            return; // already gone
        }
        WaitForSingleObject(h, INFINITE);
        CloseHandle(h);
    }
}

#[cfg(not(windows))]
fn wait_for_process(_pid: u32) {}

// ---------------------------------------------------------------- curves

/// The fan chip plus every temperature the Sensors page knows, so a curve can
/// follow the GPU, an SSD or anything else. A reading that stops arriving is
/// simply missing, and fanctl sends that fan to 100% after a few polls.
struct WithSensors {
    inner: Box<dyn fanctl_core::hw::FanHardware>,
    shared: FanShared,
}

impl fanctl_core::hw::FanHardware for WithSensors {
    fn describe(&self) -> String {
        self.inner.describe()
    }
    fn channel_count(&self) -> usize {
        self.inner.channel_count()
    }
    fn writes_allowed(&self) -> bool {
        self.inner.writes_allowed()
    }
    fn read(&mut self) -> anyhow::Result<fanctl_core::hw::Snapshot> {
        let mut snap = self.inner.read()?;
        let hub = self.shared.sensors.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(hub) = hub {
            for r in hub.readings.lock().unwrap_or_else(|e| e.into_inner()).iter() {
                if r.kind == "temperature" && r.source != "Fan chip" && r.value.is_finite() {
                    snap.temps.insert(r.id.clone(), r.value as f32);
                }
            }
        }
        Ok(snap)
    }
    fn take_control(&mut self, ch: usize) -> anyhow::Result<()> {
        self.inner.take_control(ch)
    }
    fn is_manual(&mut self, ch: usize) -> anyhow::Result<bool> {
        self.inner.is_manual(ch)
    }
    fn set_duty(&mut self, ch: usize, pct: f32) -> anyhow::Result<()> {
        self.inner.set_duty(ch, pct)
    }
    fn release(&mut self, ch: usize) -> anyhow::Result<()> {
        self.inner.release(ch)
    }
    fn release_all(&mut self) -> anyhow::Result<()> {
        self.inner.release_all()
    }
    fn saved_state(&self) -> fanctl_core::state::SavedState {
        self.inner.saved_state()
    }
    fn restore_from(&mut self, state: &fanctl_core::state::SavedState) -> anyhow::Result<()> {
        self.inner.restore_from(state)
    }
}

/// The fan chip's own sensors keep their fanctl names; everything else is used by its
/// Sensors page id.
pub fn fanctl_sensor_name(id: &str) -> String {
    id.strip_prefix("fanchip/temp/").unwrap_or(id).to_string()
}

/// Turn ArkSense's curves into a fanctl config. Errors are the user's to fix, so
/// they come back as plain sentences.
pub fn build_fanctl_config(fc: &arklight_core::config::FanControl) -> Result<fanctl_core::config::Config, String> {
    use fanctl_core::config::{ChannelConfig, ChannelKind, ChannelMode, Config};
    let mut channels = Vec::new();
    for (k, c) in &fc.channels {
        let index: usize = k.parse().map_err(|_| format!("bad header number {k}"))?;
        let mode = match c.mode.as_str() {
            "fixed" => ChannelMode::Fixed,
            "curve" => ChannelMode::Curve,
            _ => continue,
        };
        channels.push(ChannelConfig {
            index,
            name: format!("Header {index}"),
            kind: if c.pump { ChannelKind::Pump } else { ChannelKind::Fan },
            mode,
            sensors: c.sensors.iter().map(|s| fanctl_sensor_name(s)).collect(),
            curve: if mode == ChannelMode::Curve {
                Some(fanctl_core::curve::Curve::new(c.points.clone()).map_err(|e| format!("Header {index}: {e}"))?)
            } else {
                None
            },
            fixed_duty: (mode == ChannelMode::Fixed).then_some(c.fixed_duty),
            min_duty: c.min_duty,
            hysteresis_c: c.hysteresis_c,
            max_step_up: 15.0,
            max_step_down: 3.0,
            allow_stop: c.allow_stop,
        });
    }
    let cfg = Config {
        poll_interval_ms: 1000,
        critical_temp_c: fc.critical_temp_c,
        sensor_fail_ticks: 3,
        allow_untested_chip: false,
        channels_checked: fc.headers_checked,
        channels,
    };
    cfg.validate().map_err(|e| format!("{e:#}"))?;
    Ok(cfg)
}

/// Which curves to run: ArkSense's own when turned on, else fanctl.toml, else none.
fn control_config(shared: &FanShared) -> (Option<fanctl_core::config::Config>, String) {
    let fc = shared.control.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if fc.enabled {
        return match build_fanctl_config(&fc) {
            Ok(c) => (Some(c), "ArkSense curves".into()),
            Err(e) => {
                shared.view.lock().unwrap_or_else(|e| e.into_inner()).warnings = vec![format!("Curves not used: {e}")];
                (None, "None: fix the curve to use it".into())
            }
        };
    }
    let cfg_path = fanctl_core::state::default_config_path();
    match fanctl_core::config::Config::load(&cfg_path) {
        Ok(c) => (Some(c), format!("fanctl config at {}", cfg_path.display())),
        Err(e) if !cfg_path.exists() => {
            log::info!("no fanctl config at {}: monitor only ({e:#})", cfg_path.display());
            (None, "None: the BIOS runs the fans".into())
        }
        Err(e) => {
            set_status(shared, FanStatus::Unavailable(format!("fanctl config: {e:#}")));
            (None, "None: the fanctl config has a problem".into())
        }
    }
}

fn run_curves(session: &Session, cfg: fanctl_core::config::Config, shared: &FanShared) {
    set_status(shared, FanStatus::Running);
    let names: Vec<(usize, String)> = cfg.channels.iter().map(|c| (c.idx0(), c.name.clone())).collect();
    let sh = shared.clone();
    let res = runner::run(
        session,
        cfg,
        RunOptions { dry_run: false, pause: Some(&shared.pause), stop: Some(&shared.interrupt) },
        move |tick| {
            let mut v = sh.view.lock().unwrap_or_else(|e| e.into_inner());
            v.temps = tick.snapshot.temps.iter().filter(|(k, _)| !k.contains('/')).map(|(k, t)| (k.clone(), *t)).collect();
            v.extra = tick.snapshot.extra.clone();
            v.channels = tick
                .snapshot
                .channels
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let d = tick.decisions.iter().find(|d| d.ch == i);
                    ChannelView {
                        index: i + 1,
                        name: names.iter().find(|(ix, _)| *ix == i).map(|(_, n)| n.clone()).unwrap_or_else(|| format!("Channel {}", i + 1)),
                        rpm: c.rpm,
                        duty: c.duty_pct,
                        target: d.map(|d| d.duty),
                        reason: d.map(|d| reason_label(d.reason).to_string()),
                    }
                })
                .collect();
            v.dry_run = tick.dry_run;
            v.paused = tick.paused;
            v.warnings = tick.warnings.to_vec();
        },
    );
    if let Err(e) = res {
        set_status(shared, FanStatus::Stopped(format!("{e:#}")));
        // Don't spin: wait for a change or for ArkSense to quit.
        while !shared.interrupt.load(Ordering::SeqCst) && !shared.stop.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

fn monitor(session: &Session, shared: &FanShared) {
    set_status(shared, FanStatus::MonitorOnly);
    while !shared.stop.load(Ordering::SeqCst) && !shared.interrupt.load(Ordering::SeqCst) {
        let snap = fanctl_hw::session::lock(session.hw()).read();
        if let Ok(s) = snap {
            let mut v = shared.view.lock().unwrap_or_else(|e| e.into_inner());
            v.temps = s.temps.iter().filter(|(k, _)| !k.contains('/')).map(|(k, t)| (k.clone(), *t)).collect();
            v.extra = s.extra.clone();
            v.channels = s
                .channels
                .iter()
                .enumerate()
                .map(|(i, c)| ChannelView { index: i + 1, name: format!("Channel {}", i + 1), rpm: c.rpm, duty: c.duty_pct, target: None, reason: None })
                .collect();
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// New curves from the window: store them and restart the control loop.
pub fn set_control(shared: &FanShared, fc: &arklight_core::config::FanControl) {
    let mut g = shared.control.lock().unwrap_or_else(|e| e.into_inner());
    if *g != *fc {
        *g = fc.clone();
        shared.interrupt.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod curve_tests {
    use super::*;
    use arklight_core::config::{FanControl, FanCurve};

    #[test]
    fn builds_a_valid_fanctl_config() {
        let mut fc = FanControl { enabled: true, ..Default::default() };
        fc.channels.insert("1".into(), FanCurve { mode: "curve".into(), sensors: vec!["nvml/0/temp".into(), "fanchip/temp/cpu_package".into()], ..Default::default() });
        fc.channels.insert("7".into(), FanCurve { mode: "fixed".into(), pump: true, fixed_duty: 80.0, ..Default::default() });
        fc.channels.insert("3".into(), FanCurve::default()); // bios: left out
        let c = build_fanctl_config(&fc).unwrap();
        assert_eq!(c.channels.len(), 2);
        assert!(!c.channels_checked, "simulates until the headers are checked");
        let ch1 = c.channels.iter().find(|c| c.index == 1).unwrap();
        assert_eq!(ch1.sensors, vec!["nvml/0/temp".to_string(), "cpu_package".to_string()]);
    }

    #[test]
    fn a_curve_without_a_sensor_is_refused() {
        let mut fc = FanControl { enabled: true, ..Default::default() };
        fc.channels.insert("2".into(), FanCurve { mode: "curve".into(), ..Default::default() });
        assert!(build_fanctl_config(&fc).is_err());
    }

    #[test]
    fn a_falling_curve_is_refused() {
        let mut fc = FanControl { enabled: true, ..Default::default() };
        fc.channels.insert(
            "2".into(),
            FanCurve { mode: "curve".into(), sensors: vec!["x".into()], points: vec![[30.0, 80.0], [60.0, 20.0]], ..Default::default() },
        );
        assert!(build_fanctl_config(&fc).is_err());
    }
}
