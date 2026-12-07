//! Drill definitions, loaded from `assets/drills/*.ron`.

use std::path::Path;

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
pub struct DrillDef {
    pub name: String,
    /// Short tag shown on the drill card (FLICK, PRECISION, ...).
    #[serde(default)]
    pub category: String,
    pub description: String,
    pub duration_s: f32,
    /// Kills that map to the top of the rating scale at perfect accuracy.
    pub expected_kills: f32,
    /// Average time-to-kill that earns no speed bonus or penalty.
    #[serde(default = "default_reaction_ref")]
    pub reaction_ref_ms: f32,
    /// Full-auto rifle with recoil; `None` means one tap per click.
    #[serde(default)]
    pub weapon: Option<Weapon>,
    #[serde(default = "default_damage")]
    pub damage: Damage,
    /// Random bullet spread (first-shot error that grows while recoil is not
    /// reset). Off keeps the first bullets laser-accurate.
    #[serde(default)]
    pub spread: bool,
    /// Front face of the back wall; `None` uses the standard room.
    #[serde(default)]
    pub back_wall_z: Option<f32>,
    pub kind: DrillKind,
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq)]
pub struct Damage {
    pub head: f32,
    pub body: f32,
}

fn default_reaction_ref() -> f32 {
    450.0
}

fn default_bot_accel() -> f32 {
    30.0
}

fn default_damage() -> Damage {
    Damage { head: 160.0, body: 40.0 }
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weapon {
    Vandal,
    Phantom,
}

impl Weapon {
    pub fn rounds_per_second(self) -> f32 {
        match self {
            Weapon::Vandal => 9.75,
            Weapon::Phantom => 11.0,
        }
    }

    /// Time for full recoil error to decay after releasing fire.
    pub fn recoil_reset_s(self) -> f32 {
        match self {
            Weapon::Vandal => 0.375,
            Weapon::Phantom => 0.350,
        }
    }

    /// Zoom while aiming down sights.
    pub fn ads_zoom(self) -> f32 {
        match self {
            Weapon::Vandal => 1.25,
            Weapon::Phantom => 1.15,
        }
    }

    /// Random error cone (radius, degrees) of a fully reset first bullet.
    /// Commonly cited Valorant values; approximate.
    pub fn first_shot_spread_deg(self, ads: bool) -> f32 {
        match (self, ads) {
            (Weapon::Vandal, false) => 0.25,
            (Weapon::Vandal, true) => 0.157,
            (Weapon::Phantom, false) => 0.20,
            (Weapon::Phantom, true) => 0.11,
        }
    }

    /// Error cone for a bullet fired at spray position `index`: the first-shot
    /// cone, widening while recoil has not reset (our approximation).
    pub fn spread_deg(self, index: f32, ads: bool) -> f32 {
        let growth = if ads { 0.28 } else { 0.4 };
        self.first_shot_spread_deg(ads) + growth * index.clamp(0.0, 6.0)
    }
}

#[derive(Deserialize, Debug, Clone)]
pub enum DrillKind {
    Gridshot(GridshotDef),
    MicroCorrection(MicroDef),
    WideSwing(PeekDef),
    CounterStrafe(StrafeDef),
    BurstReset(BurstDef),
    Timed(TimedDef),
    LongRange(LongRangeDef),
}

#[derive(Deserialize, Debug, Clone)]
pub struct GridshotDef {
    pub count: usize,
    pub radius: f32,
    pub z: f32,
    pub x_range: (f32, f32),
    pub y_range: (f32, f32),
    pub min_gap: f32,
}

/// What the next target's angular step is measured from.
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StepFrom {
    /// The target just hit (a chain of short flicks).
    #[default]
    LastTarget,
    /// Where the player is aiming right now (pure micro-adjustments).
    Aim,
}

#[derive(Deserialize, Debug, Clone)]
pub struct MicroDef {
    pub z: f32,
    pub radius: f32,
    /// Angular jump for the next target, picked uniformly in this range.
    pub step_deg: (f32, f32),
    #[serde(default)]
    pub step_from: StepFrom,
    pub x_range: (f32, f32),
    pub y_range: (f32, f32),
}

#[derive(Deserialize, Debug, Clone)]
pub struct PeekDef {
    pub cover_z: f32,
    pub bot_z: f32,
    /// Where the bot waits, measured behind the corner.
    pub start_offset: f32,
    pub run_speed: f32,
    /// Acceleration and braking (m/s²): bots ramp up and stop like a player,
    /// and a jiggle has to brake before it can reverse.
    #[serde(default = "default_bot_accel")]
    pub accel: f32,
    pub jiggle_exposure: f32,
    pub wide_exposure: f32,
    pub jiggle_chance: f32,
    pub crouch_delay_ms: f32,
    /// Time a wide-swinging bot stays out before retreating (a lost duel).
    pub hold_s: f32,
    pub gap_s: (f32, f32),
    pub hp: f32,
}

#[derive(Deserialize, Debug, Clone)]
pub struct StrafeDef {
    pub max_speed: f32,
    pub accel: f32,
    /// Extra deceleration with no input; counter-strafing adds `accel` on top.
    pub friction: f32,
    pub deadzone_speed: f32,
    pub bloom_deg: f32,
    pub lane_half_width: f32,
    pub bot_z: f32,
    pub bot_x_range: (f32, f32),
    /// The bot only appears after the player has run this long near full speed.
    pub move_before_s: f32,
    pub bot_window_s: f32,
    pub gap_s: (f32, f32),
    pub hp: f32,
}

/// One target at a time that must be killed before its time runs out. The
/// limit shrinks with every kill and grows back with every miss or timeout; the
/// target shrinks as its time runs down.
#[derive(Deserialize, Debug, Clone)]
pub struct TimedDef {
    pub z: f32,
    pub radius: f32,
    pub x_range: (f32, f32),
    pub y_range: (f32, f32),
    pub start_limit_s: f32,
    pub min_limit_s: f32,
    /// The limit is multiplied by this after each kill.
    pub limit_decay: f32,
}

/// Bots far down a long lane, so the head is about the size of a crosshair dot.
#[derive(Deserialize, Debug, Clone)]
pub struct LongRangeDef {
    pub distance: (f32, f32),
    /// Sideways placement as an angle either side of straight ahead.
    pub spread_deg: f32,
    pub strafe_chance: f32,
    pub strafe_speed: (f32, f32),
    /// Pause before the next bot appears.
    pub gap_s: (f32, f32),
    pub hp: f32,
}

#[derive(Deserialize, Debug, Clone)]
pub struct BurstDef {
    pub bot_z: f32,
    pub bot_x_range: (f32, f32),
    pub hp: f32,
}

/// Every `*.ron` in `dir`, sorted by file name. Broken files are reported, not fatal.
pub fn load_all(dir: &Path) -> (Vec<DrillDef>, Vec<String>) {
    let mut drills = Vec::new();
    let mut errors = Vec::new();
    let mut paths: Vec<_> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|e| e == "ron")).collect(),
        Err(e) => {
            errors.push(format!("{}: {e}", dir.display()));
            return (drills, errors);
        }
    };
    paths.sort();
    for path in paths {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| ron::from_str::<DrillDef>(&t).map_err(|e| e.to_string())) {
            Ok(d) => drills.push(d),
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }
    (drills, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_drills_parse() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/drills");
        let (drills, errors) = load_all(&dir);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(drills.len(), 9);
        assert!(matches!(drills[0].kind, DrillKind::Gridshot(_)));
    }

    /// Ranks stay conservative: a typical player lands in Bronze–Silver, a good
    /// one in Gold–Platinum, and only pro-level runs reach Immortal or higher.
    #[test]
    fn shipped_rating_calibration() {
        use crate::scoring::rating::{Rank, Tier, rating};
        // (kills, accuracy, avg time-to-kill ms) for average, good, pro players.
        // Same order as the files in assets/drills.
        let profiles: [[(u32, f32, f32); 3]; 9] = [
            [(90, 0.85, 667.0), (130, 0.90, 460.0), (200, 0.95, 300.0)],
            [(55, 0.70, 1090.0), (85, 0.82, 700.0), (135, 0.92, 440.0)],
            [(80, 0.80, 750.0), (120, 0.88, 500.0), (180, 0.95, 333.0)],
            [(70, 0.85, 857.0), (100, 0.90, 600.0), (150, 0.95, 400.0)],
            [(40, 0.55, 750.0), (60, 0.65, 560.0), (90, 0.85, 450.0)],
            [(20, 0.60, 380.0), (28, 0.75, 300.0), (36, 0.90, 230.0)],
            [(18, 0.60, 450.0), (25, 0.75, 350.0), (32, 0.90, 260.0)],
            [(35, 0.45, 1714.0), (60, 0.60, 1000.0), (90, 0.80, 667.0)],
            [(14, 0.25, 3000.0), (26, 0.40, 1800.0), (42, 0.60, 1100.0)],
        ];
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/drills");
        for (d, p) in load_all(&dir).0.iter().zip(profiles) {
            let rank = |(k, acc, ms): (u32, f32, f32)| {
                let shots = 1000;
                let hits = (acc * shots as f32).round() as u32;
                Rank::from_rating(rating(k, hits, shots, ms, d.expected_kills, d.reaction_ref_ms)).tier
            };
            let [avg, good, pro] = p.map(rank);
            assert!(matches!(avg, Tier::Iron | Tier::Bronze | Tier::Silver), "{}: average player got {avg:?}", d.name);
            assert!(matches!(good, Tier::Silver | Tier::Gold | Tier::Platinum), "{}: good player got {good:?}", d.name);
            assert!(matches!(pro, Tier::Immortal | Tier::Radiant), "{}: pro got {pro:?}", d.name);
        }
    }

    #[test]
    fn shipped_targets_are_inside_the_room() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/drills");
        for d in load_all(&dir).0 {
            let z = match &d.kind {
                DrillKind::Gridshot(g) => g.z - g.radius,
                DrillKind::MicroCorrection(m) => m.z - m.radius,
                DrillKind::WideSwing(p) => p.bot_z - 0.3,
                DrillKind::CounterStrafe(s) => s.bot_z - 0.3,
                DrillKind::BurstReset(b) => b.bot_z - 0.3,
                DrillKind::Timed(t) => t.z - t.radius,
                DrillKind::LongRange(l) => -l.distance.1 - 0.3,
            };
            let wall = d.back_wall_z.unwrap_or(super::super::BACK_WALL_Z);
            assert!(z > wall, "{}: targets behind the back wall", d.name);
        }
    }
}

#[cfg(test)]
mod weapon_tests {
    use super::*;

    #[test]
    fn spread_grows_until_reset_and_ads_is_tighter() {
        let w = Weapon::Vandal;
        assert_eq!(w.spread_deg(0.0, false), 0.25);
        assert!(w.spread_deg(2.0, false) > w.spread_deg(1.0, false));
        assert!(w.spread_deg(0.0, true) < w.spread_deg(0.0, false));
        assert_eq!(w.spread_deg(50.0, false), w.spread_deg(6.0, false));
    }
}
