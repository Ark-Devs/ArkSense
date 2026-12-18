//! Game mode: the whole PC shows what is happening in a game.
//!
//! A source (Counter-Strike 2's official Game State Integration, or screen
//! sampling for games without one) feeds health, ammo and flash readings into
//! a [`Tracker`]; [`sample`] turns the result into a colour for any light.

use crate::color::Rgb;
use crate::effect::noise2;
use serde::{Deserialize, Serialize};

/// Colours for each game state. Editable in Game mode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameColors {
    pub full: Rgb,
    pub mid: Rgb,
    pub low: Rgb,
    pub hit: Rgb,
    pub fire: Rgb,
}

impl Default for GameColors {
    fn default() -> Self {
        GameColors {
            full: Rgb::new(0x00, 0xE6, 0x40),
            mid: Rgb::new(0xFF, 0xC4, 0x00),
            low: Rgb::new(0xFF, 0x14, 0x14),
            hit: Rgb::new(0xFF, 0x00, 0x00),
            fire: Rgb::new(0xFF, 0x6A, 0x00),
        }
    }
}

/// What the lights know about the game right now. Times are seconds on the
/// shared game clock.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct GameLive {
    /// 0..1, when the source can tell.
    pub health: Option<f32>,
    pub last_hit: Option<f32>,
    pub last_shot: Option<f32>,
    /// Flashbang or blinding white, 0..1.
    pub flash: f32,
    /// Standing in fire, 0..1.
    pub burning: f32,
    /// Games without a HUD: the screen's main colour.
    pub ambience: Option<Rgb>,
    /// Games without a HUD: the screen edges look like low health.
    pub dying: bool,
}

/// Turns raw readings into events: a drop in health is a hit, a drop in the
/// clip of the same weapon is a shot.
#[derive(Debug, Clone, Default)]
pub struct Tracker {
    pub live: GameLive,
    weapon: Option<String>,
    ammo: Option<i64>,
}

impl Tracker {
    pub fn health(&mut self, h: Option<f32>, t: f32) {
        let h = h.map(|v| v.clamp(0.0, 1.0));
        if let (Some(old), Some(new)) = (self.live.health, h) {
            if old - new > 0.015 && new > 0.0 {
                self.live.last_hit = Some(t);
            }
        }
        self.live.health = h;
    }

    pub fn ammo(&mut self, weapon: Option<&str>, clip: Option<i64>, t: f32) {
        let same = weapon.is_some() && weapon.map(str::to_string) == self.weapon;
        if let (true, Some(old), Some(new)) = (same, self.ammo, clip) {
            if new < old {
                self.live.last_shot = Some(t);
            }
        }
        self.weapon = weapon.map(str::to_string);
        self.ammo = clip;
    }

    /// Something on screen that changes when a shot is fired (ammo counter).
    pub fn shot(&mut self, t: f32) {
        self.live.last_shot = Some(t);
    }

    pub fn hit(&mut self, t: f32) {
        self.live.last_hit = Some(t);
    }
}

/// Green when healthy, yellow around half, red when low.
pub fn health_color(c: &GameColors, h: f32) -> Rgb {
    let h = h.clamp(0.0, 1.0);
    if h >= 0.7 {
        c.full
    } else if h >= 0.5 {
        c.mid.lerp(c.full, (h - 0.5) / 0.2)
    } else if h >= 0.4 {
        c.mid
    } else if h >= 0.25 {
        c.low.lerp(c.mid, (h - 0.25) / 0.15)
    } else {
        c.low
    }
}

const HIT_S: f32 = 0.45;
const SHOT_S: f32 = 0.22;

/// The colour of one light at `pos` (0..1 on the sync line) at game time `t`.
pub fn sample(g: &GameLive, c: &GameColors, t: f32, pos: f32) -> Rgb {
    let pulse = (t * std::f32::consts::TAU * 1.6).sin() * 0.5 + 0.5;
    let mut col = match (g.health, g.ambience) {
        (Some(0.0), _) => c.low.scale(0.15), // dead
        (Some(h), _) if h < 0.25 => c.low.scale(0.35 + 0.65 * pulse),
        (Some(h), _) => health_color(c, h),
        (None, Some(a)) if g.dying => a.lerp(c.low, 0.6).scale(0.3 + 0.5 * pulse),
        (None, Some(a)) => a,
        (None, None) => c.full,
    };
    // Standing in fire: flickering orange over the health colour.
    if g.burning > 0.01 {
        let heat = noise2(pos * 24.0, t * 9.0, 31);
        let flame = c.fire.lerp(Rgb::new(255, 210, 60), heat * 0.5).scale(0.5 + 0.5 * heat);
        col = col.lerp(flame, g.burning.clamp(0.0, 1.0));
    }
    // Each shot: an orange burst that flickers along the line and fades fast.
    if let Some(s) = g.last_shot {
        let age = t - s;
        if (0.0..SHOT_S).contains(&age) {
            let k = 1.0 - age / SHOT_S;
            let heat = noise2(pos * 30.0, t * 14.0, 21);
            let burst = c.fire.lerp(Rgb::new(255, 200, 40), heat * 0.6).scale(0.55 + 0.45 * heat);
            col = col.lerp(burst, k);
        }
    }
    // Getting hit: two quick red flashes.
    if let Some(s) = g.last_hit {
        let age = t - s;
        if (0.0..HIT_S).contains(&age) {
            let on = ((age / HIT_S) * 4.0) as u32 % 2 == 0;
            let k = 1.0 - age / HIT_S;
            col = if on { col.lerp(c.hit, 0.4 + 0.6 * k) } else { col.scale(0.3) };
        }
    }
    // Flashbang: everything white, fading with the flash.
    if g.flash > 0.01 {
        col = col.lerp(Rgb::WHITE, g.flash.clamp(0.0, 1.0));
    }
    col
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_bands() {
        let c = GameColors::default();
        assert_eq!(health_color(&c, 1.0), c.full);
        assert_eq!(health_color(&c, 0.45), c.mid);
        assert_eq!(health_color(&c, 0.1), c.low);
    }

    #[test]
    fn hits_and_shots_are_detected() {
        let mut tr = Tracker::default();
        tr.health(Some(1.0), 0.0);
        tr.health(Some(0.8), 1.0);
        assert_eq!(tr.live.last_hit, Some(1.0));
        tr.ammo(Some("ak47"), Some(30), 1.0);
        tr.ammo(Some("ak47"), Some(29), 1.1);
        assert_eq!(tr.live.last_shot, Some(1.1));
        // Switching weapons isn't a shot.
        tr.ammo(Some("glock"), Some(5), 2.0);
        assert_eq!(tr.live.last_shot, Some(1.1));
        // Healing isn't a hit.
        tr.health(Some(1.0), 3.0);
        assert_eq!(tr.live.last_hit, Some(1.0));
    }

    #[test]
    fn flash_goes_white_and_shot_goes_orange() {
        let c = GameColors::default();
        let g = GameLive { health: Some(1.0), flash: 1.0, ..Default::default() };
        assert_eq!(sample(&g, &c, 5.0, 0.5), Rgb::WHITE);
        let g = GameLive { health: Some(1.0), last_shot: Some(5.0), ..Default::default() };
        let s = sample(&g, &c, 5.0, 0.5);
        assert!(s.r > 150 && s.b < 80, "{s:?}");
        let g = GameLive { health: Some(1.0), last_shot: Some(4.0), ..Default::default() };
        assert_eq!(sample(&g, &c, 5.0, 0.5), c.full);
    }
}
