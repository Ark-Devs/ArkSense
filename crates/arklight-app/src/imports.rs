//! Imported effects: SignalRGB-style effect files (one HTML page that draws on
//! a canvas, with `<meta property=…>` tags for its settings).
//!
//! The file runs in a sandboxed frame in the window, served from our own
//! `arkfx` scheme with a policy that blocks every network and file request.
//! A small script we add samples its canvas and posts the colours to the
//! window, which hands them to the engine.

use arklight_core::Rgb;
use std::path::PathBuf;

const MAX_BYTES: usize = 2 * 1024 * 1024;

/// No network, no fetches, no files: only the page's own inline code.
pub const EFFECT_CSP: &str = "default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src 'none'; connect-src 'none'; frame-src 'none'; worker-src 'none'; form-action 'none'";

pub fn effects_dir() -> PathBuf {
    arklight_core::config::data_dir().join("effects")
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn slug(name: &str) -> String {
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let s = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    let s: String = s.chars().take(40).collect();
    if s.is_empty() { "effect".into() } else { s }
}

/// Saves the file and returns its id.
pub fn import(name: &str, html: &str) -> Result<String, String> {
    import_in(&effects_dir(), name, html)
}

fn import_in(dir: &std::path::Path, name: &str, html: &str) -> Result<String, String> {
    if html.len() > MAX_BYTES {
        return Err("That file is over 2 MB, which is too big for an effect.".into());
    }
    if !html.to_lowercase().contains("<canvas") {
        return Err("That file has no canvas, so it isn't a lighting effect.".into());
    }
    let digest = crate::setup::sha256_hex(html.as_bytes());
    let id = format!("{}-{}", slug(name), &digest[..8]);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(format!("{id}.html")), html).map_err(|e| e.to_string())?;
    Ok(id)
}

pub fn remove(id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err("bad effect id".into());
    }
    let _ = std::fs::remove_file(effects_dir().join(format!("{id}.html")));
    Ok(())
}

pub fn set_frame(cols: &[u8]) {
    let v: Vec<Rgb> = cols.chunks_exact(3).take(256).map(|c| Rgb::new(c[0], c[1], c[2])).collect();
    arklight_core::effect::set_custom_frame(v);
}

/// The script we put first in the effect's page.
const RUNNER: &str = r#"<script>
(function () {
  var q = {};
  try { q = JSON.parse(decodeURIComponent((location.search || "").replace(/^\?p=/, ""))) || {}; } catch (e) {}
  for (var k in q) { if (Object.prototype.hasOwnProperty.call(q, k)) window[k] = q[k]; }
  var freq = new Array(200).fill(0);
  window.engine = window.engine || { audio: { level: -100, density: 0, width: 0, freq: freq }, vision: {}, hue: 0 };
  // Effects pace themselves with requestAnimationFrame, which stops when the
  // window is hidden; a timer keeps them running in the tray.
  window.requestAnimationFrame = function (cb) { return setTimeout(function () { cb(performance.now()); }, 33); };
  window.cancelAnimationFrame = function (id) { clearTimeout(id); };
  window.addEventListener("message", function (e) {
    var d = e.data || {};
    if (d.ark === "set" && typeof d.name === "string") {
      window[d.name] = d.value;
      var f = window["on" + d.name + "Changed"];
      if (typeof f === "function") { try { f(); } catch (err) {} }
    } else if (d.ark === "audio") {
      var a = window.engine.audio;
      a.level = -100 + 100 * (+d.level || 0);
      a.density = +d.level || 0;
      for (var i = 0; i < freq.length; i++) freq[i] = Math.round((i < 20 ? +d.bass : +d.level) * 255 * Math.max(0, 1 - i / 200));
    }
  });
  var N = 64, off = document.createElement("canvas");
  off.width = N; off.height = 8;
  var og = off.getContext("2d", { willReadFrequently: true });
  setInterval(function () {
    var c = document.getElementById("exCanvas") || document.querySelector("canvas");
    if (!c || !c.width || !c.height || c === off) return;
    try {
      og.clearRect(0, 0, N, 8);
      og.drawImage(c, 0, 0, N, 8);
      var p = og.getImageData(0, 0, N, 8).data, out = new Array(N * 3);
      for (var x = 0; x < N; x++) {
        var r = 0, g = 0, b = 0;
        for (var y = 0; y < 8; y++) { var i = (y * N + x) * 4; r += p[i]; g += p[i + 1]; b += p[i + 2]; }
        out[x * 3] = r >> 3; out[x * 3 + 1] = g >> 3; out[x * 3 + 2] = b >> 3;
      }
      parent.postMessage({ ark: "frame", cols: out }, "*");
    } catch (e) {}
  }, 40);
})();
</script>"#;

/// The page as the frame gets it: our script first, then the effect.
pub fn page(id: &str) -> Option<String> {
    page_in(&effects_dir(), id)
}

fn page_in(dir: &std::path::Path, id: &str) -> Option<String> {
    if !valid_id(id) {
        return None;
    }
    let html = std::fs::read_to_string(dir.join(format!("{id}.html"))).ok()?;
    let lower = html.to_lowercase();
    let csp = format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{EFFECT_CSP}\">");
    Some(match lower.find("<head") .and_then(|i| lower[i..].find('>').map(|j| i + j + 1)) {
        Some(at) => format!("{}{csp}{RUNNER}{}", &html[..at], &html[at..]),
        None => format!("<!DOCTYPE html><head>{csp}{RUNNER}</head>{html}"),
    })
}

/// Answers `arkfx://localhost/<id>` (`http://arkfx.localhost/<id>` on Windows).
pub fn protocol(req: &tauri::http::Request<Vec<u8>>) -> tauri::http::Response<Vec<u8>> {
    let id = req.uri().path().trim_start_matches('/').to_string();
    match page(&id) {
        Some(body) => tauri::http::Response::builder()
            .status(200)
            .header("Content-Type", "text/html; charset=utf-8")
            .header("Content-Security-Policy", EFFECT_CSP)
            .header("Cache-Control", "no-store")
            .body(body.into_bytes())
            .unwrap_or_default(),
        None => tauri::http::Response::builder().status(404).body(Vec::new()).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_slugs() {
        assert_eq!(slug("Neon Shift!"), "neon-shift");
        assert!(valid_id("neon-shift-1a2b3c4d"));
        assert!(!valid_id("../config"));
        assert!(!valid_id("A"));
    }

    #[test]
    fn runner_goes_first_in_head() {
        let dir = std::env::temp_dir().join(format!("arkfx-test-{}", std::process::id()));
        let html = "<html><head><title>T</title><meta property=\"speed\" type=\"number\" default=\"2\"></head><body><canvas id=\"exCanvas\"></canvas></body></html>";
        let id = import_in(&dir, "Test FX", html).unwrap();
        let p = page_in(&dir, &id).unwrap();
        let head = p.find("<head>").unwrap();
        assert!(p.find("Content-Security-Policy").unwrap() > head);
        assert!(p.find("ark: \"frame\"").unwrap() < p.find("<title>").unwrap());
        assert!(import_in(&dir, "No canvas", "<html></html>").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
