//! Fan curves: a list of (temperature °C, duty %) points, linearly interpolated.

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Curve {
    /// Points as `[temp_c, duty_percent]`, sorted by temperature.
    pub points: Vec<[f32; 2]>,
}

impl Curve {
    pub fn new(points: Vec<[f32; 2]>) -> Result<Self> {
        let c = Curve { points };
        c.validate()?;
        Ok(c)
    }

    /// Rules: at least 2 points, temperatures strictly rising, duty 0–100 and never
    /// falling as temperature rises (a curve that slows fans when hotter is almost
    /// certainly a typo, and it is dangerous).
    pub fn validate(&self) -> Result<()> {
        if self.points.len() < 2 {
            bail!("a curve needs at least 2 points");
        }
        if self.points.len() > 16 {
            bail!("a curve can have at most 16 points");
        }
        for (i, p) in self.points.iter().enumerate() {
            let [t, d] = *p;
            if !t.is_finite() || !d.is_finite() {
                bail!("curve point {i} is not a number");
            }
            if !(0.0..=120.0).contains(&t) {
                bail!("curve point {i}: temperature {t} °C is outside 0–120");
            }
            if !(0.0..=100.0).contains(&d) {
                bail!("curve point {i}: duty {d}% is outside 0–100");
            }
            if i > 0 {
                let [pt, pd] = self.points[i - 1];
                if t <= pt {
                    bail!("curve temperatures must rise: point {i} ({t} °C) is not above point {} ({pt} °C)", i - 1);
                }
                if d < pd {
                    bail!("curve duty must not drop as temperature rises: point {i} ({d}%) is below point {} ({pd}%)", i - 1);
                }
            }
        }
        Ok(())
    }

    /// Duty for a temperature. Below the first point → first duty; above the last → last duty.
    pub fn duty_at(&self, temp_c: f32) -> f32 {
        let pts = &self.points;
        if temp_c <= pts[0][0] {
            return pts[0][1];
        }
        let last = pts[pts.len() - 1];
        if temp_c >= last[0] {
            return last[1];
        }
        for w in pts.windows(2) {
            let [t0, d0] = w[0];
            let [t1, d1] = w[1];
            if temp_c >= t0 && temp_c <= t1 {
                let f = (temp_c - t0) / (t1 - t0);
                return d0 + f * (d1 - d0);
            }
        }
        last[1]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c() -> Curve {
        Curve::new(vec![
            [30.0, 20.0],
            [50.0, 40.0],
            [70.0, 80.0],
            [80.0, 100.0],
        ])
        .unwrap()
    }

    #[test]
    fn interpolates() {
        let c = c();
        assert_eq!(c.duty_at(10.0), 20.0);
        assert_eq!(c.duty_at(30.0), 20.0);
        assert_eq!(c.duty_at(40.0), 30.0);
        assert_eq!(c.duty_at(60.0), 60.0);
        assert_eq!(c.duty_at(75.0), 90.0);
        assert_eq!(c.duty_at(95.0), 100.0);
    }

    #[test]
    fn rejects_bad_curves() {
        assert!(Curve::new(vec![[30.0, 20.0]]).is_err());
        assert!(Curve::new(vec![[30.0, 20.0], [30.0, 40.0]]).is_err());
        assert!(Curve::new(vec![[30.0, 50.0], [40.0, 40.0]]).is_err());
        assert!(Curve::new(vec![[30.0, 20.0], [40.0, 140.0]]).is_err());
        assert!(Curve::new(vec![[30.0, f32::NAN], [40.0, 40.0]]).is_err());
    }
}
