//! Performance rating and the rank ladder.

/// `R = Kills × (1500 / expected_kills) × Accuracy^1.35 × SpeedBonus`, in [0, 1200],
/// with Accuracy = hits / shots and SpeedBonus = clamp(ref / avg, 0.85, 1.35).
/// `expected_kills` and `reaction_ref_ms` are per drill: drills differ wildly in
/// kill rate and in what "fast" means (a peek reaction vs. a gridshot interval).
pub fn rating(kills: u32, hits: u32, shots: u32, avg_reaction_ms: f32, expected_kills: f32, reaction_ref_ms: f32) -> f32 {
    if kills == 0 {
        return 0.0;
    }
    let accuracy = (hits.min(shots) as f32 / shots.max(1) as f32).clamp(0.0, 1.0);
    let speed = (reaction_ref_ms / avg_reaction_ms.max(1.0)).clamp(0.85, 1.35);
    let r = kills as f32 * (1500.0 / expected_kills.max(1.0)) * accuracy.powf(1.35) * speed;
    r.clamp(0.0, 1200.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Iron,
    Bronze,
    Silver,
    Gold,
    Platinum,
    Diamond,
    Ascendant,
    Immortal,
    Radiant,
}

impl Tier {
    pub const ALL: [Tier; 9] = [
        Tier::Iron,
        Tier::Bronze,
        Tier::Silver,
        Tier::Gold,
        Tier::Platinum,
        Tier::Diamond,
        Tier::Ascendant,
        Tier::Immortal,
        Tier::Radiant,
    ];

    /// Lowest rating in the tier.
    pub const fn floor(self) -> f32 {
        match self {
            Tier::Iron => 0.0,
            Tier::Bronze => 150.0,
            Tier::Silver => 280.0,
            Tier::Gold => 410.0,
            Tier::Platinum => 540.0,
            Tier::Diamond => 670.0,
            Tier::Ascendant => 800.0,
            Tier::Immortal => 930.0,
            Tier::Radiant => 1080.0,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Tier::Iron => "Iron",
            Tier::Bronze => "Bronze",
            Tier::Silver => "Silver",
            Tier::Gold => "Gold",
            Tier::Platinum => "Platinum",
            Tier::Diamond => "Diamond",
            Tier::Ascendant => "Ascendant",
            Tier::Immortal => "Immortal",
            Tier::Radiant => "Radiant",
        }
    }

    pub const fn color_hex(self) -> u32 {
        match self {
            Tier::Iron => 0x4A4E54,
            Tier::Bronze => 0x8C6239,
            Tier::Silver => 0xB4BEC4,
            Tier::Gold => 0xE2B93B,
            Tier::Platinum => 0x3AA6B9,
            Tier::Diamond => 0xB47AEA,
            Tier::Ascendant => 0x2ECC71,
            Tier::Immortal => 0xE74C3C,
            Tier::Radiant => 0xFFF3B0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rank {
    pub tier: Tier,
    /// 1..=3; always 1 for Radiant.
    pub division: u8,
}

impl Rank {
    pub fn from_rating(r: f32) -> Rank {
        let i = Tier::ALL.iter().rposition(|t| r >= t.floor()).unwrap_or(0);
        let tier = Tier::ALL[i];
        if tier == Tier::Radiant {
            return Rank { tier, division: 1 };
        }
        let lo = tier.floor();
        let width = Tier::ALL[i + 1].floor() - lo;
        let division = ((r - lo) / (width / 3.0)).floor().clamp(0.0, 2.0) as u8 + 1;
        Rank { tier, division }
    }

    pub fn label(&self) -> String {
        match self.tier {
            Tier::Radiant => "Radiant".into(),
            t => format!("{} {}", t.name(), self.division),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_edges() {
        assert_eq!(Rank::from_rating(0.0).label(), "Iron 1");
        assert_eq!(Rank::from_rating(149.0).label(), "Iron 3");
        assert_eq!(Rank::from_rating(150.0).label(), "Bronze 1");
        assert_eq!(Rank::from_rating(929.9).label(), "Ascendant 3");
        assert_eq!(Rank::from_rating(930.0).label(), "Immortal 1");
        assert_eq!(Rank::from_rating(1079.0).label(), "Immortal 3");
        assert_eq!(Rank::from_rating(1080.0).label(), "Radiant");
        assert_eq!(Rank::from_rating(1200.0).label(), "Radiant");
    }

    #[test]
    fn thirds() {
        // Bronze spans 150..280 → thirds at ~193.3 and ~236.7.
        assert_eq!(Rank::from_rating(193.0).division, 1);
        assert_eq!(Rank::from_rating(194.0).division, 2);
        assert_eq!(Rank::from_rating(237.0).division, 3);
    }

    #[test]
    fn rating_formula() {
        // Perfect accuracy, 450 ms → speed 1.0, kills == expected → 1500 → clamped.
        assert_eq!(rating(100, 100, 100, 450.0, 100.0, 450.0), 1200.0);
        let r = rating(50, 50, 100, 450.0, 100.0, 450.0);
        assert!((r - 750.0 * 0.5f32.powf(1.35)).abs() < 0.01);
        assert_eq!(rating(0, 0, 10, 300.0, 100.0, 450.0), 0.0);
        // Speed bonus clamps.
        let slow = rating(10, 10, 10, 5000.0, 100.0, 450.0);
        assert!((slow - 150.0 * 0.85).abs() < 0.01);
    }
}
