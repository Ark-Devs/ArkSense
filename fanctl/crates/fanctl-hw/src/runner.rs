//! The control loop shared by `fanctl run` and the tray app.

use crate::session::{lock, Session, STOP};
use anyhow::{bail, Result};
use fanctl_core::config::{ChannelMode, Config};
use fanctl_core::engine::{Decision, Engine};
use fanctl_core::hw::Snapshot;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub struct TickInfo<'a> {
    pub snapshot: &'a Snapshot,
    pub decisions: &'a [Decision],
    pub dry_run: bool,
    pub paused: bool,
    pub warnings: &'a [String],
}

pub struct RunOptions<'a> {
    /// Compute and report, but write nothing.
    pub dry_run: bool,
    /// When true, everything is handed back to the BIOS until it goes false.
    pub pause: Option<&'a AtomicBool>,
    /// Extra stop flag (besides the global one).
    pub stop: Option<&'a AtomicBool>,
}

/// After this many failed chip reads in a row, give fans back to the BIOS and stop.
const MAX_READ_FAILURES: u32 = 3;

pub fn run(
    session: &Session,
    cfg: Config,
    opts: RunOptions<'_>,
    mut on_tick: impl FnMut(&TickInfo<'_>),
) -> Result<()> {
    let channel_count = lock(session.hw()).channel_count();
    cfg.check_channels(channel_count)?;
    let writes_ok = lock(session.hw()).writes_allowed();
    let dry_run = opts.dry_run || !cfg.channels_checked || !writes_ok;
    let mut startup_warnings = Vec::new();
    if !cfg.channels_checked && !opts.dry_run {
        startup_warnings.push("channels_checked = false in the config: simulating only. Check channels with `fanctl identify`, then set it to true.".to_string());
    }
    if !writes_ok {
        startup_warnings.push("this chip is monitor-only: simulating.".to_string());
    }
    let controlled: Vec<usize> = cfg
        .channels
        .iter()
        .filter(|c| c.mode != ChannelMode::Bios)
        .map(|c| c.idx0())
        .collect();
    let interval = Duration::from_millis(cfg.poll_interval_ms);
    let mut engine = Engine::new(cfg);
    let mut read_failures = 0u32;
    let mut was_paused = false;
    let mut retakes: Vec<Instant> = Vec::new();

    let should_stop =
        || STOP.load(Ordering::SeqCst) || opts.stop.is_some_and(|s| s.load(Ordering::SeqCst));

    while !should_stop() {
        let started = Instant::now();
        let paused = opts.pause.is_some_and(|p| p.load(Ordering::SeqCst));
        let mut warnings = startup_warnings.clone();

        if paused && !was_paused && !dry_run {
            session.release_all()?;
        }
        was_paused = paused;

        let snap = match lock(session.hw()).read() {
            Ok(s) => {
                read_failures = 0;
                s
            }
            Err(e) => {
                read_failures += 1;
                if read_failures >= MAX_READ_FAILURES {
                    let _ = session.release_all();
                    bail!("could not read the chip {MAX_READ_FAILURES} times in a row ({e:#}). Fans handed back to the BIOS.");
                }
                std::thread::sleep(interval);
                continue;
            }
        };

        let decisions = engine.tick(&snap.temps);

        if !paused && !dry_run {
            for d in &decisions {
                let manual = snap.channels.get(d.ch).map(|c| c.manual).unwrap_or(false);
                let ours = lock(session.hw())
                    .saved_state()
                    .channels
                    .iter()
                    .any(|s| s.index == d.ch);
                if !ours || !manual {
                    if ours {
                        // We had it and lost it: sleep/resume reset the chip, or
                        // other software (Armoury Crate / AI Suite) took it back.
                        retakes.push(Instant::now());
                    }
                    session.take(d.ch)?;
                }
                session.set(d.ch, d.duty)?;
            }
            retakes.retain(|t| t.elapsed() < Duration::from_secs(60));
            if retakes.len() > controlled.len() * 3 {
                warnings.push("Something keeps taking fan control back (Armoury Crate or AI Suite?). Close or uninstall its fan service.".into());
            }
        }

        on_tick(&TickInfo {
            snapshot: &snap,
            decisions: &decisions,
            dry_run,
            paused,
            warnings: &warnings,
        });

        let elapsed = started.elapsed();
        let mut left = interval.saturating_sub(elapsed);
        while left > Duration::ZERO && !should_stop() {
            let step = left.min(Duration::from_millis(100));
            std::thread::sleep(step);
            left = left.saturating_sub(step);
        }
    }
    if !dry_run {
        session.release_all()?;
    }
    Ok(())
}
