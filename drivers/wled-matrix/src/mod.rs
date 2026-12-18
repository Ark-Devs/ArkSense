//! A WLED-driven LED matrix used as a screen.
//!
//! Set the panel up as a 2D matrix in WLED first (Config, 2D Configuration).
//! WLED then reports its size in `GET /json/info` as `leds.matrix.w` / `.h`,
//! and maps rows, serpentine wiring and panel order itself, so ArkSense just
//! sends `w x h` pixels row by row from the top left.
//!
//! Frames use DDP on UDP port 4048 (see the `wled` driver), so if ArkSense
//! stops, WLED goes back to its own effect after its realtime timeout.
//!
//! Settings, under `drivers."wled-matrix"`: `{ "hosts": ["192.168.1.40"] }`.
//! A host listed here is left out of the WLED light list, so the lights and the
//! screen never fight over one panel.

use crate::driver::{DisplayDevice, DisplayInfo, Hooks, Probe, ProbeCtx, Status};
use crate::wled::{ddp_packets, http, DDP_PORT};
use anyhow::{bail, Context, Result};
use arklight_core::display::Frame;
use std::net::UdpSocket;

pub fn hooks() -> Hooks {
    Hooks { displays: Some(probe), ..Default::default() }
}

/// The hosts listed in this driver's settings.
pub fn hosts(settings: &serde_json::Value) -> Vec<String> {
    settings["hosts"]
        .as_array()
        .map(|a| a.iter().filter_map(|h| h.as_str()).map(|h| h.trim().to_string()).filter(|h| !h.is_empty()).collect())
        .unwrap_or_default()
}

/// Width and height from WLED's `/json/info`, when it's set up as 2D.
pub fn matrix_size(info: &serde_json::Value) -> Option<(u32, u32)> {
    let w = info["leds"]["matrix"]["w"].as_u64()? as u32;
    let h = info["leds"]["matrix"]["h"].as_u64()? as u32;
    (w > 0 && h > 0).then_some((w, h))
}

fn probe(ctx: &ProbeCtx) -> Probe<Box<dyn DisplayDevice>> {
    let mut p: Probe<Box<dyn DisplayDevice>> = Probe::default();
    if ctx.demo {
        return p;
    }
    for host in hosts(ctx.settings) {
        match Matrix::connect(&host) {
            Ok(m) => p.found.push(Box::new(m)),
            Err(e) => p.notes.push(format!("WLED matrix {host}: {e:#}")),
        }
    }
    p
}

struct Matrix {
    host: String,
    name: String,
    version: String,
    width: u32,
    height: u32,
    sock: UdpSocket,
    seq: u8,
}

impl Matrix {
    fn connect(host: &str) -> Result<Self> {
        let info: serde_json::Value = serde_json::from_str(&http(host, "GET", "/json/info", None)?).context("WLED sent something that isn't JSON")?;
        let Some((width, height)) = matrix_size(&info) else {
            bail!("WLED isn't set up as a 2D matrix. Set it up under Config, 2D Configuration, then press Rescan.");
        };
        let name = info["name"].as_str().filter(|s| !s.is_empty()).unwrap_or("WLED matrix").to_string();
        let version = info["ver"].as_str().unwrap_or("?").to_string();
        let h = host.rsplit_once(':').filter(|(_, p)| p.parse::<u16>().is_ok()).map(|(h, _)| h).unwrap_or(host);
        let sock = UdpSocket::bind("0.0.0.0:0")?;
        sock.connect((h, DDP_PORT))?;
        let _ = http(host, "POST", "/json/state", Some(r#"{"on":true}"#));
        Ok(Matrix { host: host.to_string(), name, version, width, height, sock, seq: 0 })
    }
}

impl DisplayDevice for Matrix {
    fn key(&self) -> String {
        format!("wledmx:{}", self.host)
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn info(&self) -> DisplayInfo {
        DisplayInfo {
            width: self.width,
            height: self.height,
            round: false,
            oled: false,
            max_fps: 30.0,
            status: Status::Untested,
            detail: format!("WLED {} at {}, {} x {}", self.version, self.host, self.width, self.height),
            text_only: false,
        }
    }
    fn push(&mut self, frame: &Frame) -> Result<()> {
        self.seq = self.seq % 15 + 1;
        for pkt in ddp_packets(self.seq, &frame.pixels) {
            self.sock.send(&pkt)?;
        }
        Ok(())
    }
    fn set_brightness(&mut self, percent: u8) -> Result<()> {
        let bri = (percent.min(100) as u32 * 255 / 100).max(1);
        http(&self.host, "POST", "/json/state", Some(&format!(r#"{{"bri":{bri}}}"#)))?;
        Ok(())
    }
    fn release(&mut self) -> Result<()> {
        // Leave realtime mode now instead of waiting for WLED's timeout.
        let _ = http(&self.host, "POST", "/json/state", Some(r#"{"live":false}"#));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_matrix_size_and_hosts() {
        let info = serde_json::json!({"leds": {"count": 256, "matrix": {"w": 16, "h": 16}}});
        assert_eq!(matrix_size(&info), Some((16, 16)));
        assert_eq!(matrix_size(&serde_json::json!({"leds": {"count": 30}})), None);
        let s = serde_json::json!({"hosts": [" 192.168.1.40 ", "", 5]});
        assert_eq!(hosts(&s), vec!["192.168.1.40".to_string()]);
        assert!(hosts(&serde_json::Value::Null).is_empty());
    }
}
