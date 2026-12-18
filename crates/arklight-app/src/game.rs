//! Game mode for Counter-Strike 2, through Valve's Game State Integration
//! (GSI). A cfg file in CS2's cfg folder makes the game post its state as JSON
//! to this local port. ArkSense never reads or touches the game's memory, so
//! there is nothing for the anti-cheat to see.

use arklight_core::config::GameSettings;
use arklight_core::game::{self, GameLive, Tracker};
use arklight_core::Rgb;
use serde::Serialize;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const CFG_NAME: &str = "gamestate_integration_arksense.cfg";
/// CS2 sends a heartbeat every 5 s while running (set in our cfg); after 12 s
/// of silence the lights go back to the normal effect.
const FRESH: Duration = Duration::from_secs(12);
const TEST: Duration = Duration::from_secs(6);

#[derive(Default)]
struct State {
    tracker: Tracker,
    token: String,
    flash_on: bool,
    fire_on: bool,
    last_post: Option<Instant>,
    in_match: bool,
    posts: u64,
    listen_error: Option<String>,
    test_until: Option<Instant>,
    test: Tracker,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(State::default()))
}

/// Seconds on the clock every game event uses.
pub fn now() -> f32 {
    static T0: OnceLock<Instant> = OnceLock::new();
    T0.get_or_init(Instant::now).elapsed().as_secs_f32()
}

pub fn set_config(g: &GameSettings) {
    let mut s = state().lock().unwrap_or_else(|e| e.into_inner());
    s.token = g.token.clone();
    s.flash_on = g.flash;
    s.fire_on = g.fire;
}

/// What the lights should show, if a match (or a test) is running.
pub fn current() -> Option<GameLive> {
    let s = state().lock().unwrap_or_else(|e| e.into_inner());
    let mut live = if s.test_until.is_some_and(|t| t > Instant::now()) {
        s.test.live
    } else if s.in_match && s.last_post.is_some_and(|t| t.elapsed() < FRESH) {
        s.tracker.live
    } else {
        return None;
    };
    if !s.flash_on {
        live.flash = 0.0;
    }
    if !s.fire_on {
        live.burning = 0.0;
    }
    Some(live)
}

#[derive(Serialize)]
pub struct View {
    pub active: bool,
    pub testing: bool,
    pub status: String,
    pub health: Option<f32>,
    pub cfg_installed: Option<String>,
    pub preview: Vec<Rgb>,
}

pub fn view(colors: &game::GameColors) -> View {
    let live = current();
    let (status, testing) = {
        let s = state().lock().unwrap_or_else(|e| e.into_inner());
        let testing = s.test_until.is_some_and(|t| t > Instant::now());
        let status = if let Some(e) = &s.listen_error {
            format!("Can't listen for CS2: {e}")
        } else if testing {
            "Showing a test".to_string()
        } else if live.is_some() {
            "In a CS2 match".to_string()
        } else if s.last_post.is_some_and(|t| t.elapsed() < FRESH) {
            "CS2 is connected. The lights take over when a match starts.".to_string()
        } else if s.posts > 0 {
            "CS2 isn't sending anything right now".to_string()
        } else {
            "Waiting for CS2".to_string()
        };
        (status, testing)
    };
    let t = now();
    let preview = (0..48)
        .map(|i| match &live {
            Some(g) => game::sample(g, colors, t, (i as f32 + 0.5) / 48.0),
            None => Rgb::new(38, 38, 38),
        })
        .collect();
    View {
        active: live.is_some(),
        testing,
        status,
        health: live.and_then(|g| g.health),
        cfg_installed: cs2_cfg_dir().map(|d| d.join(CFG_NAME)).filter(|p| p.is_file()).map(|p| p.display().to_string()),
        preview,
    }
}

/// Buttons on the Game mode page that show each state for a few seconds.
pub fn test(kind: &str) {
    let mut s = state().lock().unwrap_or_else(|e| e.into_inner());
    let t = now();
    if !s.test_until.is_some_and(|u| u > Instant::now()) {
        s.test = Tracker::default();
        s.test.health(Some(1.0), t);
    }
    match kind {
        "full" => s.test.health(Some(1.0), t),
        "half" => s.test.health(Some(0.45), t),
        "low" => s.test.health(Some(0.15), t),
        "hit" => {
            let h = (s.test.live.health.unwrap_or(1.0) - 0.2).max(0.05);
            s.test.health(Some(h), t);
            s.test.hit(t);
        }
        "shoot" => s.test.shot(t),
        "flash" => s.test.live.flash = 1.0,
        "fire" => s.test.live.burning = if s.test.live.burning > 0.0 { 0.0 } else { 1.0 },
        _ => {}
    }
    s.test_until = Some(Instant::now() + TEST);
}

/// Lets a test flashbang fade like the real one.
fn fade_test() {
    let mut s = state().lock().unwrap_or_else(|e| e.into_inner());
    if s.test.live.flash > 0.0 {
        s.test.live.flash = (s.test.live.flash - 0.04).max(0.0);
    }
}

/// Fades the test flashbang. Runs in demo mode too.
pub fn start_fader() {
    std::thread::spawn(|| loop {
        fade_test();
        std::thread::sleep(Duration::from_millis(50));
    });
}

/// Starts the local listener CS2 posts to.
pub fn spawn(port: u16) {
    std::thread::Builder::new()
        .name("arksense-game".into())
        .spawn(move || {
            let l = match TcpListener::bind(("127.0.0.1", port)) {
                Ok(l) => l,
                Err(e) => {
                    log::warn!("game mode: can't listen on 127.0.0.1:{port}: {e}");
                    state().lock().unwrap_or_else(|e| e.into_inner()).listen_error = Some(format!("port {port} is in use ({e})"));
                    return;
                }
            };
            log::info!("game mode: listening for CS2 on 127.0.0.1:{port}");
            for conn in l.incoming().flatten() {
                let _ = handle(conn);
            }
        })
        .expect("game thread");
}

fn handle(mut c: TcpStream) -> std::io::Result<()> {
    c.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut buf = Vec::with_capacity(8192);
    let mut chunk = [0u8; 4096];
    let (head_end, len) = loop {
        let n = c.read(&mut chunk)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..i]).to_lowercase();
            let len = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                .unwrap_or(0);
            break (i + 4, len.min(1 << 20));
        }
        if buf.len() > 64 * 1024 {
            return Ok(());
        }
    };
    while buf.len() < head_end + len {
        let n = c.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let body = &buf[head_end..(head_end + len).min(buf.len())];
    c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
    if let Ok(v) = serde_json::from_slice::<serde_json::Value>(body) {
        apply(&v);
    }
    Ok(())
}

/// One GSI post. Only acts on posts carrying our token.
pub fn apply(v: &serde_json::Value) {
    let mut s = state().lock().unwrap_or_else(|e| e.into_inner());
    if v.pointer("/auth/token").and_then(|t| t.as_str()) != Some(s.token.as_str()) {
        return;
    }
    let t = now();
    s.posts += 1;
    s.last_post = Some(Instant::now());
    let me = v.pointer("/provider/steamid").and_then(|x| x.as_str());
    let player = v.get("player");
    let in_map = v.pointer("/map/phase").and_then(|x| x.as_str()).is_some_and(|p| p != "gameover");
    s.in_match = in_map && player.is_some();
    let Some(p) = player else { return };
    let mine = me.is_some() && p.get("steamid").and_then(|x| x.as_str()) == me;
    let st = p.get("state");
    let num = |k: &str| st.and_then(|x| x.get(k)).and_then(|x| x.as_f64());
    if !mine {
        // Watching someone else after dying: show that you're dead.
        s.tracker.health(Some(0.0), t);
        s.tracker.live.flash = 0.0;
        s.tracker.live.burning = 0.0;
        return;
    }
    if let Some(h) = num("health") {
        s.tracker.health(Some((h / 100.0) as f32), t);
    }
    s.tracker.live.flash = num("flashed").map(|f| (f / 255.0) as f32).unwrap_or(0.0);
    s.tracker.live.burning = num("burning").map(|f| (f / 255.0) as f32).unwrap_or(0.0);
    let active = p
        .get("weapons")
        .and_then(|w| w.as_object())
        .and_then(|w| w.values().find(|x| x.get("state").and_then(|s| s.as_str()) == Some("active")));
    let name = active.and_then(|w| w.get("name")).and_then(|x| x.as_str());
    let clip = active.and_then(|w| w.get("ammo_clip")).and_then(|x| x.as_i64());
    s.tracker.ammo(name, clip, t);
}

/// The text of our GSI cfg.
pub fn cfg_text(port: u16, token: &str) -> String {
    format!(
        r#""ArkSense"
{{
    "uri" "http://127.0.0.1:{port}/"
    "timeout" "1.1"
    "buffer" "0"
    "throttle" "0"
    "heartbeat" "5.0"
    "auth"
    {{
        "token" "{token}"
    }}
    "data"
    {{
        "provider" "1"
        "map" "1"
        "round" "1"
        "player_id" "1"
        "player_state" "1"
        "player_weapons" "1"
    }}
}}
"#
    )
}

/// Steam library folders, from Steam's own list.
fn steam_libraries() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        for (key, val) in [(r"HKCU\Software\Valve\Steam", "SteamPath"), (r"HKLM\SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath")] {
            if let Ok(o) = std::process::Command::new("reg").args(["query", key, "/v", val]).creation_flags(0x0800_0000).output() {
                let t = String::from_utf8_lossy(&o.stdout);
                if let Some(p) = t.lines().find_map(|l| l.split("REG_SZ").nth(1)) {
                    roots.push(PathBuf::from(p.trim()));
                }
            }
        }
        roots.push(PathBuf::from(r"C:\Program Files (x86)\Steam"));
    }
    #[cfg(not(windows))]
    if let Some(h) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(h).join(".steam/steam"));
    }
    let mut libs = Vec::new();
    for r in roots {
        if let Ok(vdf) = std::fs::read_to_string(r.join("steamapps").join("libraryfolders.vdf")) {
            libs.extend(parse_library_folders(&vdf));
        }
        libs.push(r);
    }
    libs.dedup();
    libs
}

/// The `"path"` entries of Steam's libraryfolders.vdf.
pub fn parse_library_folders(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|l| {
            let l = l.trim();
            let rest = l.strip_prefix("\"path\"")?.trim();
            let p = rest.trim_matches('"').replace("\\\\", "\\");
            (!p.is_empty()).then(|| PathBuf::from(p))
        })
        .collect()
}

pub fn cs2_cfg_dir() -> Option<PathBuf> {
    steam_libraries()
        .into_iter()
        .map(|l| l.join("steamapps").join("common").join("Counter-Strike Global Offensive").join("game").join("csgo").join("cfg"))
        .find(|d| d.is_dir())
}

/// Writes our cfg into CS2's cfg folder.
pub fn setup_cs2(g: &GameSettings) -> Result<String, String> {
    let dir = cs2_cfg_dir().ok_or("Couldn't find CS2. Is it installed through Steam on this PC?")?;
    let path = dir.join(CFG_NAME);
    std::fs::write(&path, cfg_text(g.port, &g.token)).map_err(|e| format!("Couldn't write {}: {e}", path.display()))?;
    Ok(path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The listener state is shared, so these tests take turns.
    static TURN: Mutex<()> = Mutex::new(());

    #[test]
    fn library_folders_are_read() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}";
        let v = parse_library_folders(vdf);
        assert_eq!(v, vec![PathBuf::from(r"C:\Program Files (x86)\Steam"), PathBuf::from(r"D:\SteamLibrary")]);
    }

    #[test]
    fn gsi_posts_drive_the_lights() {
        let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
        set_config(&GameSettings { token: "t".into(), ..Default::default() });
        let post = |hp: i64, clip: i64, flashed: i64| {
            json!({
                "provider": {"steamid": "1"},
                "map": {"phase": "live"},
                "player": {"steamid": "1", "state": {"health": hp, "flashed": flashed, "burning": 0},
                    "weapons": {"weapon_0": {"name": "weapon_knife", "state": "holstered"},
                                "weapon_1": {"name": "weapon_ak47", "state": "active", "ammo_clip": clip}}},
                "auth": {"token": "t"}
            })
        };
        apply(&post(100, 30, 0));
        apply(&post(100, 29, 0));
        let g = current().expect("in a match");
        assert_eq!(g.health, Some(1.0));
        assert!(g.last_shot.is_some());
        apply(&post(60, 29, 255));
        let g = current().unwrap();
        assert_eq!(g.health, Some(0.6));
        assert!(g.last_hit.is_some());
        assert_eq!(g.flash, 1.0);
        // A post with the wrong token is ignored.
        let mut bad = post(5, 29, 0);
        bad["auth"]["token"] = json!("x");
        apply(&bad);
        assert_eq!(current().unwrap().health, Some(0.6));
        assert!(cfg_text(3471, "t").contains("\"uri\" \"http://127.0.0.1:3471/\""));
    }

    #[test]
    fn http_post_is_read() {
        let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
        set_config(&GameSettings { token: "t".into(), ..Default::default() });
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let srv = std::thread::spawn(move || {
            let (c, _) = l.accept().unwrap();
            handle(c).unwrap();
        });
        let body = r#"{"provider":{"steamid":"9"},"map":{"phase":"live"},"player":{"steamid":"9","state":{"health":42,"flashed":0,"burning":0}},"auth":{"token":"t"}}"#;
        let mut c = TcpStream::connect(addr).unwrap();
        // Headers and body in separate writes, as a real client may send them.
        c.write_all(format!("POST / HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes()).unwrap();
        std::thread::sleep(Duration::from_millis(30));
        c.write_all(body.as_bytes()).unwrap();
        let mut reply = String::new();
        c.read_to_string(&mut reply).unwrap();
        srv.join().unwrap();
        assert!(reply.starts_with("HTTP/1.1 200"));
        assert_eq!(current().and_then(|g| g.health), Some(0.42));
    }
}
