//! End-to-end test of the control loop and crash recovery against the mock chip.

use fanctl_core::config::Config;
use fanctl_core::hw::MockHardware;
use fanctl_core::state::{state_path, SavedChannel, SavedState};
use fanctl_hw::runner::{run, RunOptions};
use fanctl_hw::session::{lock, Session};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

// Both tests point ProgramData (where the state file lives) at a temp folder.
static ENV: Mutex<()> = Mutex::new(());

const CFG: &str = r#"
channels_checked = true
poll_interval_ms = 250
[[channel]]
index = 2
name = "cpu"
mode = "curve"
sensors = ["cpu_package"]
curve = [[30, 30], [80, 100]]
[[channel]]
index = 7
name = "pump"
kind = "pump"
mode = "fixed"
fixed_duty = 100
"#;

#[test]
fn run_drives_channels_then_restores_and_recovers_from_crash() {
    let _env = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("fanctl-it-{}", std::process::id()));
    std::env::set_var("ProgramData", &dir);

    // --- 1. A normal run: channels go manual during the run, BIOS mode after. ---
    let (session, recovered) = Session::start(Box::new(MockHardware::new(7))).unwrap();
    assert!(recovered.is_none());
    let stop = AtomicBool::new(false);
    let mut ticks = 0;
    let mut seen_manual = false;
    let mut seen_state_file = false;
    run(
        &session,
        Config::parse(CFG).unwrap(),
        RunOptions {
            dry_run: false,
            pause: None,
            stop: Some(&stop),
        },
        |t| {
            ticks += 1;
            // cpu_package is 48 °C in the mock: 30 + (18/50)*70 = 55.2%
            let cpu = t.decisions.iter().find(|d| d.ch == 1).unwrap();
            assert!((cpu.duty - 55.2).abs() < 0.1, "cpu duty {}", cpu.duty);
            let pump = t.decisions.iter().find(|d| d.ch == 6).unwrap();
            assert_eq!(pump.duty, 100.0);
            if ticks >= 2 {
                seen_manual = t.snapshot.channels[1].manual && t.snapshot.channels[6].manual;
                seen_state_file = state_path().exists();
                stop.store(true, Ordering::SeqCst);
            }
        },
    )
    .unwrap();
    assert!(seen_manual, "channels should be manual while running");
    assert!(
        seen_state_file,
        "saved BIOS settings should be on disk while running"
    );
    let snap = lock(session.hw()).read().unwrap();
    assert!(
        !snap.channels[1].manual && !snap.channels[6].manual,
        "BIOS mode restored after run"
    );
    assert!(
        (snap.channels[1].duty_pct - 50.2).abs() < 0.5,
        "original PWM restored"
    );
    assert!(
        !state_path().exists(),
        "state file removed after clean exit"
    );
    drop(session);

    // --- 2. Simulated crash: a stale state file exists at startup. ---
    let mut hw = MockHardware::new(7);
    hw.mode[2] = 0x00; // left in manual by the "crashed" run
    hw.pwm[2] = 10;
    SavedState::new(
        "mock",
        0,
        vec![SavedChannel {
            index: 2,
            mode_reg: 0x40,
            pwm_reg: 128,
        }],
    )
    .save(&state_path())
    .unwrap();
    let (session, recovered) = Session::start(Box::new(hw)).unwrap();
    assert!(recovered.is_some());
    let snap = lock(session.hw()).read().unwrap();
    assert!(!snap.channels[2].manual);
    assert!(!state_path().exists());
    drop(session);

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn unchecked_config_only_simulates() {
    let _env = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let cfg =
        Config::parse(&CFG.replace("channels_checked = true", "channels_checked = false")).unwrap();
    let dir = std::env::temp_dir().join(format!("fanctl-it2-{}", std::process::id()));
    std::env::set_var("ProgramData", &dir);
    let (session, _) = Session::start(Box::new(MockHardware::new(7))).unwrap();
    let stop = AtomicBool::new(false);
    run(
        &session,
        cfg,
        RunOptions {
            dry_run: false,
            pause: None,
            stop: Some(&stop),
        },
        |t| {
            assert!(t.dry_run);
            assert!(
                t.snapshot.channels.iter().all(|c| !c.manual),
                "nothing written"
            );
            stop.store(true, Ordering::SeqCst);
        },
    )
    .unwrap();
    let _ = std::fs::remove_dir_all(dir);
}
