//! `fanctl` – command-line fan control for the ASUS ROG Maximus XII Extreme
//! (Nuvoton NCT6798D) on Windows.
//!
//! Start with `fanctl detect` and `fanctl monitor` (read-only), then
//! `fanctl identify` to learn which channel is which header.

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use fanctl_core::config::Config;
use fanctl_core::hw::{FanHardware, MockHardware, Snapshot};
use fanctl_core::state::{default_config_path, state_path, SavedState};
use fanctl_hw::runner::{self, RunOptions, TickInfo};
use fanctl_hw::session::{lock, Session, STOP};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Duration;

#[derive(Parser)]
#[command(
    name = "fanctl",
    version,
    about = "Fan and pump control for the ROG Maximus XII Extreme (NCT6798D) via PawnIO"
)]
struct Cli {
    /// Use a fake chip instead of real hardware (for trying the app anywhere).
    #[arg(long, global = true)]
    mock: bool,
    /// Folder with the PawnIO modules LpcIO.bin and IntelMSR.bin.
    #[arg(long, global = true)]
    modules: Option<PathBuf>,
    /// Allow writes on a Nuvoton chip other than the NCT6798D. Don't.
    #[arg(long, global = true, hide = true)]
    allow_untested_chip: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Find the Super I/O chip and say what's available. Read-only.
    Detect,
    /// Live table of temperatures, fan speeds and duty. Read-only.
    Monitor {
        #[arg(long, default_value_t = 1000)]
        interval_ms: u64,
        /// Print one reading and exit.
        #[arg(long)]
        once: bool,
    },
    /// Briefly drive each channel low then high to see which header it is.
    /// Watch your fans; each channel goes back to the BIOS right after.
    Identify {
        /// Only this channel (1–7). Default: all.
        #[arg(long)]
        channel: Option<usize>,
        #[arg(long, default_value_t = 50.0)]
        low: f32,
        #[arg(long, default_value_t = 100.0)]
        high: f32,
        /// Seconds at each level.
        #[arg(long, default_value_t = 6)]
        seconds: u64,
    },
    /// Set one channel to a fixed duty for a while, then give it back.
    Set {
        channel: usize,
        duty: f32,
        /// How long to hold it (max 300 s).
        #[arg(long, default_value_t = 15)]
        seconds: u64,
    },
    /// Run fan curves from the config until Ctrl+C.
    Run {
        #[arg(long)]
        config: Option<PathBuf>,
        /// Show what would be set without writing anything.
        #[arg(long)]
        dry_run: bool,
    },
    /// Put back BIOS fan settings saved by a run that didn't exit cleanly.
    Restore,
    /// Write an example config file.
    InitConfig {
        #[arg(long)]
        path: Option<PathBuf>,
        #[arg(long)]
        force: bool,
    },
}

fn open_hw(cli: &Cli) -> Result<Box<dyn FanHardware>> {
    open_hw_with(cli, false)
}

fn open_hw_with(cli: &Cli, allow_untested: bool) -> Result<Box<dyn FanHardware>> {
    if cli.mock {
        return Ok(Box::new(MockHardware::new(7)));
    }
    if !fanctl_hw::is_elevated() {
        bail!("run this from an administrator terminal (PawnIO needs admin rights)");
    }
    fanctl_hw::open(&fanctl_hw::OpenOptions {
        allow_untested_chip: cli.allow_untested_chip || allow_untested,
        module_dir: cli.modules.clone(),
    })
}

fn print_snapshot(snap: &Snapshot, names: &dyn Fn(usize) -> String) {
    println!("Temperatures:");
    for (k, v) in &snap.temps {
        println!("  {k:<26} {v:>5.0} °C");
    }
    println!("Channels:");
    println!(
        "  {:<4} {:<34} {:>7} {:>6}  mode",
        "ch", "name", "rpm", "duty"
    );
    for (i, c) in snap.channels.iter().enumerate() {
        let rpm = c.rpm.map(|r| r.to_string()).unwrap_or_else(|| "-".into());
        let mode = if c.manual { "manual" } else { "BIOS" };
        println!(
            "  {:<4} {:<34} {:>7} {:>5.0}%  {}",
            i + 1,
            names(i),
            rpm,
            c.duty_pct,
            mode
        );
    }
}

fn config_names(path: Option<&PathBuf>) -> impl Fn(usize) -> String {
    let p = path.cloned().unwrap_or_else(default_config_path);
    let cfg = Config::load(&p).ok();
    move |i| {
        cfg.as_ref()
            .and_then(|c| {
                c.channels
                    .iter()
                    .find(|ch| ch.idx0() == i)
                    .map(|ch| ch.name.clone())
            })
            .unwrap_or_default()
    }
}

fn sleep_unless_stopped(d: Duration) -> bool {
    let mut left = d;
    while left > Duration::ZERO {
        if STOP.load(Ordering::SeqCst) {
            return false;
        }
        let s = left.min(Duration::from_millis(100));
        std::thread::sleep(s);
        left -= s;
    }
    !STOP.load(Ordering::SeqCst)
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = real_main(cli) {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

fn real_main(cli: Cli) -> Result<()> {
    match &cli.cmd {
        Cmd::InitConfig { path, force } => {
            let p = path.clone().unwrap_or_else(default_config_path);
            if p.exists() && !force {
                bail!("{} already exists (use --force to overwrite)", p.display());
            }
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(&p, include_str!("../../../fanctl.example.toml"))?;
            println!("Wrote {}", p.display());
            Ok(())
        }
        Cmd::Detect => {
            let hw = open_hw(&cli)?;
            println!("{}", hw.describe());
            println!("{} fan/pump channels.", hw.channel_count());
            if let Some(s) = SavedState::load(&state_path())? {
                println!("Note: saved BIOS settings from an unfinished run exist ({}). `fanctl restore` puts them back.", state_path().display());
                let _ = s;
            }
            Ok(())
        }
        Cmd::Monitor { interval_ms, once } => {
            let mut hw = open_hw(&cli)?;
            let names = config_names(None);
            // Monitor never writes, so no Session; Ctrl+C just ends the process.
            loop {
                let snap = hw.read()?;
                if !once {
                    print!("\x1B[2J\x1B[H");
                    println!(
                        "{}   (Ctrl+C to quit; read-only)\n",
                        hw.describe().lines().next().unwrap_or("")
                    );
                }
                print_snapshot(&snap, &names);
                if *once {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis((*interval_ms).clamp(250, 10_000)));
            }
        }
        Cmd::Restore => {
            let Some(state) = SavedState::load(&state_path())? else {
                println!(
                    "Nothing to restore: no saved settings at {}.",
                    state_path().display()
                );
                println!(
                    "If fans still look wrong, a reboot always resets them to your BIOS settings."
                );
                return Ok(());
            };
            let mut hw = open_hw(&cli)?;
            hw.restore_from(&state)?;
            SavedState::delete(&state_path());
            println!(
                "Restored BIOS fan settings for {} channel(s).",
                state.channels.len()
            );
            Ok(())
        }
        Cmd::Set {
            channel,
            duty,
            seconds,
        } => {
            let ch = channel.checked_sub(1).context("channels start at 1")?;
            if !(0.0..=100.0).contains(duty) {
                bail!("duty must be 0–100");
            }
            let secs = (*seconds).clamp(1, 300);
            let (session, recovered) = Session::start(open_hw(&cli)?)?;
            if let Some(r) = recovered {
                println!("{r}");
            }
            session.take(ch)?;
            session.set(ch, *duty)?;
            println!("Channel {channel} at {duty:.0}% for {secs} s (Ctrl+C to stop early)...");
            for _ in 0..secs {
                if !sleep_unless_stopped(Duration::from_secs(1)) {
                    break;
                }
                let snap = lock(session.hw()).read()?;
                let c = &snap.channels[ch];
                println!(
                    "  rpm {:>6}  duty {:>3.0}%",
                    c.rpm.map(|r| r.to_string()).unwrap_or("-".into()),
                    c.duty_pct
                );
            }
            session.release_all()?;
            println!("Channel {channel} handed back to the BIOS.");
            Ok(())
        }
        Cmd::Identify {
            channel,
            low,
            high,
            seconds,
        } => {
            let (session, recovered) = Session::start(open_hw(&cli)?)?;
            if let Some(r) = recovered {
                println!("{r}");
            }
            let n = lock(session.hw()).channel_count();
            let chans: Vec<usize> = match channel {
                Some(c) if (1..=n).contains(c) => vec![c - 1],
                Some(c) => bail!("channel {c} does not exist (1–{n})"),
                None => (0..n).collect(),
            };
            let secs = (*seconds).clamp(2, 30);
            // Never below the pump floor: we don't know yet which channel is the pump.
            let low = low.clamp(fanctl_core::config::PUMP_HARD_FLOOR, 100.0);
            let high = high.clamp(low, 100.0);
            println!("Each channel goes to {low:.0}% then {high:.0}% for {secs} s, then back to the BIOS.");
            println!("Watch or listen to your fans and pump, and note which one changes.\n");
            let mut results = Vec::new();
            for ch in chans {
                if STOP.load(Ordering::SeqCst) {
                    break;
                }
                let before = lock(session.hw()).read()?.channels[ch].rpm;
                println!(
                    "Channel {}: now {} rpm",
                    ch + 1,
                    before
                        .map(|r| r.to_string())
                        .unwrap_or("- (nothing connected?)".into())
                );
                session.take(ch)?;
                session.set(ch, low)?;
                let ok = sleep_unless_stopped(Duration::from_secs(secs));
                let at_low = lock(session.hw()).read()?.channels[ch].rpm;
                let mut at_high = None;
                if ok {
                    session.set(ch, high)?;
                    sleep_unless_stopped(Duration::from_secs(secs));
                    at_high = lock(session.hw()).read()?.channels[ch].rpm;
                }
                session.release_all()?;
                let f = |r: Option<u32>| r.map(|r| r.to_string()).unwrap_or("-".into());
                println!(
                    "  at {low:.0}%: {} rpm, at {high:.0}%: {} rpm\n",
                    f(at_low),
                    f(at_high)
                );
                results.push((ch, before, at_low, at_high));
            }
            println!("Summary (fill these into your config):");
            for (ch, b, l, h) in results {
                let reacts = matches!((l, h), (Some(l), Some(h)) if h > l + l / 10);
                let what = match (b, reacts) {
                    (None, _) => "no RPM signal (empty header, or a fan without a tach wire)",
                    (Some(_), true) => "responds to control",
                    (Some(_), false) => "has RPM but did not change: may be a 3-pin fan on a PWM-mode header, or a pump that ignores PWM",
                };
                println!("  channel {}: {what}", ch + 1);
            }
            Ok(())
        }
        Cmd::Run { config, dry_run } => {
            let path = config.clone().unwrap_or_else(default_config_path);
            let cfg = Config::load(&path)
                .with_context(|| "run `fanctl init-config` to create one".to_string())?;
            let names = {
                let c = cfg.clone();
                move |i: usize| {
                    c.channels
                        .iter()
                        .find(|ch| ch.idx0() == i)
                        .map(|ch| ch.name.clone())
                        .unwrap_or_default()
                }
            };
            let hw = open_hw_with(&cli, cfg.allow_untested_chip)?;
            println!("{}", hw.describe());
            let (session, recovered) = Session::start(hw)?;
            if let Some(r) = recovered {
                println!("{r}");
            }
            runner::run(
                &session,
                cfg,
                RunOptions {
                    dry_run: *dry_run,
                    pause: None,
                    stop: None,
                },
                |t: &TickInfo<'_>| {
                    print!("\x1B[2J\x1B[H");
                    println!(
                        "fanctl run{}   (Ctrl+C to stop and hand fans back to the BIOS)\n",
                        if t.dry_run {
                            "  [SIMULATION: nothing is written]"
                        } else {
                            ""
                        }
                    );
                    for w in t.warnings {
                        println!("! {w}");
                    }
                    print_snapshot(t.snapshot, &names);
                    println!("\nDecisions:");
                    for d in t.decisions {
                        let temp = d.temp.map(|t| format!("{t:.0} °C")).unwrap_or("-".into());
                        println!(
                            "  ch {} {:<34} {:>5.0}%  ({:?}, {temp})",
                            d.ch + 1,
                            d.name,
                            d.duty,
                            d.reason
                        );
                    }
                },
            )?;
            println!("Stopped. Fans handed back to the BIOS.");
            Ok(())
        }
    }
}
