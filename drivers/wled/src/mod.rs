//! WLED controllers on the network (the ESP32 behind the Coolmoon fans).
//!
//! * Frames go over **DDP** (UDP port 4048), which WLED treats as realtime
//!   input. If ArkSense stops sending, WLED falls back to its own effect after
//!   its realtime timeout (2.5 s by default), so a crash never leaves the fans
//!   frozen.
//! * Device info and on/off use WLED's JSON API over plain HTTP:
//!   `GET /json/info`, `POST /json/state`.
//!
//! DDP header (10 bytes): flags (0x40 = version 1, 0x01 = push on the last
//! packet of a frame), sequence 1..15, data type 0x0B (RGB, 8 bit), destination
//! 1, data offset u32 BE in bytes, data length u16 BE.

use crate::{Control, DeviceKind, LightDevice, ZoneInfo};
use anyhow::{bail, Context, Result};
use arklight_core::config::ExitBehavior;
use arklight_core::Rgb;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs, UdpSocket};
use std::time::Duration;

pub const DDP_PORT: u16 = 4048;
/// 480 RGB pixels = 1440 bytes keeps each packet under a normal MTU.
pub const PIXELS_PER_PACKET: usize = 480;

pub fn ddp_packets(seq: u8, colors: &[Rgb]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let chunks: Vec<&[Rgb]> = colors.chunks(PIXELS_PER_PACKET).collect();
    for (i, chunk) in chunks.iter().enumerate() {
        let last = i + 1 == chunks.len();
        let offset = (i * PIXELS_PER_PACKET * 3) as u32;
        let len = (chunk.len() * 3) as u16;
        let mut p = Vec::with_capacity(10 + len as usize);
        p.push(0x40 | if last { 0x01 } else { 0x00 });
        p.push((seq & 0x0F).max(1));
        p.push(0x0B);
        p.push(0x01);
        p.extend_from_slice(&offset.to_be_bytes());
        p.extend_from_slice(&len.to_be_bytes());
        for c in chunk.iter() {
            p.extend_from_slice(&[c.r, c.g, c.b]);
        }
        out.push(p);
    }
    out
}

fn http_host_port(host: &str) -> (String, u16) {
    match host.rsplit_once(':') {
        Some((h, p)) if p.parse::<u16>().is_ok() => (h.to_string(), p.parse().unwrap()),
        _ => (host.to_string(), 80),
    }
}

/// Tiny HTTP/1.0 client: WLED only needs GET and POST of small JSON bodies, and
/// a full HTTP stack would add megabytes for nothing.
pub fn http(host: &str, method: &str, path: &str, body: Option<&str>) -> Result<String> {
    let (h, port) = http_host_port(host);
    let addr = (h.as_str(), port)
        .to_socket_addrs()?
        .next()
        .with_context(|| format!("can't resolve {h}"))?;
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(1500))
        .with_context(|| format!("can't reach WLED at {host}"))?;
    s.set_read_timeout(Some(Duration::from_secs(2)))?;
    s.set_write_timeout(Some(Duration::from_secs(2)))?;
    let body = body.unwrap_or("");
    let req = format!(
        "{method} {path} HTTP/1.0\r\nHost: {h}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes())?;
    let mut resp = Vec::new();
    s.read_to_end(&mut resp)?;
    let text = String::from_utf8_lossy(&resp);
    let (head, rest) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    if !head.starts_with("HTTP/1.") || !head.split_whitespace().nth(1).is_some_and(|c| c.starts_with('2')) {
        bail!("WLED at {host} answered: {}", head.lines().next().unwrap_or("nothing"));
    }
    Ok(rest.to_string())
}

pub struct Wled {
    host: String,
    name: String,
    leds: usize,
    version: String,
    sock: UdpSocket,
    seq: u8,
}

impl Wled {
    pub fn connect(host: &str, label: &str) -> Result<Self> {
        let info: serde_json::Value = serde_json::from_str(&http(host, "GET", "/json/info", None)?)
            .context("WLED sent something that isn't JSON")?;
        let leds = info["leds"]["count"].as_u64().unwrap_or(0) as usize;
        if leds == 0 {
            bail!("WLED at {host} reports 0 LEDs. Set the LED count in WLED's LED preferences.");
        }
        let name = info["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(label).to_string();
        let version = info["ver"].as_str().unwrap_or("?").to_string();
        let (h, _) = http_host_port(host);
        let sock = UdpSocket::bind("0.0.0.0:0")?;
        sock.connect((h.as_str(), DDP_PORT))?;
        // Make sure it's on; brightness stays whatever WLED has, our frames carry brightness.
        let _ = http(host, "POST", "/json/state", Some(r#"{"on":true}"#));
        Ok(Wled { host: host.to_string(), name, leds, version, sock, seq: 0 })
    }
}

impl LightDevice for Wled {
    fn key(&self) -> String {
        format!("wled:{}", self.host)
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn kind(&self) -> DeviceKind {
        DeviceKind::Network
    }
    fn control(&self) -> Control {
        Control::Stream
    }
    fn detail(&self) -> String {
        format!("{} · WLED {} · {} LEDs", self.host, self.version, self.leds)
    }
    fn zones(&self) -> Vec<ZoneInfo> {
        vec![ZoneInfo { key: format!("{}:all", self.key()), name: "All LEDs".into(), leds: self.leds, resizable: false }]
    }
    fn keepalive(&self) -> Option<std::time::Duration> {
        Some(std::time::Duration::from_secs(1))
    }
    fn push_frame(&mut self, zones: &[Vec<Rgb>]) -> Result<()> {
        let Some(c) = zones.first() else { return Ok(()) };
        self.seq = self.seq % 15 + 1;
        for p in ddp_packets(self.seq, c) {
            self.sock.send(&p)?;
        }
        Ok(())
    }
    fn release(&mut self, how: ExitBehavior, color: Rgb) -> Result<()> {
        let body = match how {
            // Leave realtime mode now so WLED's own effect comes straight back.
            ExitBehavior::HardwareRainbow => r#"{"live":false}"#.to_string(),
            ExitBehavior::Off => r#"{"live":false,"on":false}"#.to_string(),
            ExitBehavior::KeepColor => format!(
                r#"{{"live":false,"on":true,"seg":[{{"fx":0,"col":[[{},{},{}]]}}]}}"#,
                color.r, color.g, color.b
            ),
        };
        http(&self.host, "POST", "/json/state", Some(&body))?;
        Ok(())
    }
}

/// The driver's entry points (see drivers/README.md). Opened from the WLED list in Settings, not by scanning USB.
pub fn hooks() -> crate::driver::Hooks {
    crate::driver::Hooks::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ddp_header() {
        let colors = vec![Rgb::new(9, 8, 7); 32];
        let p = ddp_packets(3, &colors);
        assert_eq!(p.len(), 1);
        assert_eq!(&p[0][..10], &[0x41, 3, 0x0B, 1, 0, 0, 0, 0, 0, 96]);
        assert_eq!(&p[0][10..13], &[9, 8, 7]);
        assert_eq!(p[0].len(), 10 + 96);
    }

    #[test]
    fn ddp_splits_and_pushes_only_last() {
        let colors = vec![Rgb::BLACK; 600];
        let p = ddp_packets(1, &colors);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0][0], 0x40);
        assert_eq!(p[1][0], 0x41);
        assert_eq!(u32::from_be_bytes([p[1][4], p[1][5], p[1][6], p[1][7]]), 480 * 3);
    }

    #[test]
    fn host_port() {
        assert_eq!(http_host_port("192.168.1.9"), ("192.168.1.9".into(), 80));
        assert_eq!(http_host_port("wled.local:8080"), ("wled.local".into(), 8080));
    }
}
