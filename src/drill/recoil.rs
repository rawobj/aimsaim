//! Firing, recoil and movement inaccuracy.
//!
//! The recoil curve is our own approximation of a rifle spray: the first two
//! bullets are exact, then the spray climbs and later sways sideways. It is
//! deterministic so bursts can be learned.

use bevy::prelude::*;

use super::{ActiveDrill, DrillClock, DrillHud, def::DrillKind, sim::PlayerMotion};
use crate::{
    camera::{Ads, PlayerCamera, ViewKick},
    crosshair::CrosshairSpread,
    state::ShotFired,
};

/// Share of the spray the view follows. The rest is visible as bullets landing
/// above the crosshair, which is what makes pulling down necessary.
pub const VIEW_KICK_FRACTION: f32 = 0.35;

#[derive(Resource, Debug, Default)]
pub struct Recoil {
    /// Spray position of the next bullet (0 = first-shot accurate).
    pub index: f32,
    pub trigger_held: bool,
    /// Units of `index` removed per second once the trigger is released.
    decay_rate: f32,
    cooldown: f32,
}

/// Vertical climb in degrees for each bullet of a spray.
const CLIMB: [f32; 11] = [0.0, 0.0, 0.55, 1.2, 1.9, 2.5, 3.0, 3.4, 3.7, 3.9, 4.0];

/// Offset of a bullet at spray position `index` in degrees (+x right, +y up).
/// Fractional positions (a partly reset spray) interpolate.
pub fn spray_offset_deg(index: f32) -> Vec2 {
    let i = index.max(0.0);
    let lo = i.floor() as usize;
    let f = i - i.floor();
    let climb = |n: usize| CLIMB[n.min(CLIMB.len() - 1)];
    let y = climb(lo) + (climb(lo + 1) - climb(lo)) * f;
    // Side sway starts once the climb tops out.
    let x = if i > 6.0 { 0.9 * ((i - 6.0) * 0.9).sin() } else { 0.0 };
    Vec2::new(x, y)
}

#[allow(clippy::too_many_arguments)]
pub fn fire(
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    drill: Res<ActiveDrill>,
    cam: Single<(&GlobalTransform, &PlayerCamera)>,
    player: Res<PlayerMotion>,
    clock: Res<DrillClock>,
    mut recoil: ResMut<Recoil>,
    mut hud: ResMut<DrillHud>,
    mut kick: ResMut<ViewKick>,
    ads: Res<Ads>,
    mut shots: MessageWriter<ShotFired>,
) {
    let (cam_tf, aim) = *cam;
    // Bullets leave along the aim, not the kicked view.
    let (origin, aim) = (cam_tf.translation(), aim.aim());
    let (deadzone, bloom) = match &drill.0.kind {
        DrillKind::CounterStrafe(s) => (s.deadzone_speed, s.bloom_deg),
        _ => (f32::INFINITY, 0.0),
    };
    let spread_on = drill.0.spread;
    let mut shoot = |recoil_deg: Vec2, spread_deg: f32| {
        let moving = player.speed() > deadzone;
        let mut offset = recoil_deg;
        if spread_on && spread_deg > 0.0 {
            offset += random_in_disc(spread_deg);
        }
        if moving {
            offset += random_in_disc(bloom);
            hud.move_error_until = clock.elapsed + 0.25;
        }
        let local = Quat::from_euler(EulerRot::YXZ, -offset.x.to_radians(), offset.y.to_radians(), 0.0) * Vec3::NEG_Z;
        let dir = (aim * local).normalize();
        shots.write(ShotFired { origin, dir, moving });
    };

    match drill.0.weapon {
        None => {
            if mouse.just_pressed(MouseButton::Left) {
                shoot(Vec2::ZERO, 0.0);
            }
        }
        Some(weapon) => {
            let held = mouse.pressed(MouseButton::Left);
            if recoil.trigger_held && !held {
                recoil.decay_rate = recoil.index / weapon.recoil_reset_s();
            }
            recoil.trigger_held = held;
            recoil.cooldown -= time.delta_secs();
            if held {
                // Low frame rates fire several rounds in one frame, never more than the rate allows.
                while recoil.cooldown <= 0.0 {
                    let offset = spray_offset_deg(recoil.index);
                    shoot(offset, weapon.spread_deg(recoil.index, ads.held));
                    kick.shake_deg += Vec2::new(rand::random_range(-0.08..0.08), rand::random_range(0.05..0.15));
                    recoil.index += 1.0;
                    recoil.cooldown += 1.0 / weapon.rounds_per_second();
                }
            } else {
                recoil.cooldown = recoil.cooldown.max(0.0);
            }
        }
    }
}

/// Uniform over a disc of radius `r` degrees.
fn random_in_disc(r: f32) -> Vec2 {
    let d = r * rand::random::<f32>().sqrt();
    let a = rand::random_range(0.0..std::f32::consts::TAU);
    Vec2::new(d * a.cos(), d * a.sin())
}

/// Right mouse aims down sights in rifle drills; zoom eases in over ~0.1 s.
pub fn update_ads(time: Res<Time>, mouse: Res<ButtonInput<MouseButton>>, drill: Res<ActiveDrill>, mut ads: ResMut<Ads>) {
    let target = match drill.0.weapon {
        Some(w) if mouse.pressed(MouseButton::Right) => w.ads_zoom(),
        _ => 1.0,
    };
    ads.held = target > 1.0;
    let step = time.delta_secs() / 0.1 * 0.25;
    ads.zoom = if ads.zoom < target { (ads.zoom + step).min(target) } else { (ads.zoom - step).max(target) };
}

/// View climb follows the spray position, so it falls back as the recoil resets.
pub fn view_kick(drill: Res<ActiveDrill>, recoil: Res<Recoil>, mut kick: ResMut<ViewKick>) {
    kick.recoil_deg = if drill.0.weapon.is_some() { spray_offset_deg(recoil.index) * VIEW_KICK_FRACTION } else { Vec2::ZERO };
}

/// Crosshair error lines open up with the real inaccuracy: spray position while
/// firing, and movement bloom above the accuracy threshold.
pub fn crosshair_spread(
    drill: Res<ActiveDrill>,
    recoil: Res<Recoil>,
    player: Res<PlayerMotion>,
    ads: Res<Ads>,
    mut spread: ResMut<CrosshairSpread>,
) {
    let firing_deg = match drill.0.weapon {
        Some(w) if recoil.index > 0.0 => {
            let grown = if drill.0.spread { w.spread_deg(recoil.index, ads.held) - w.spread_deg(0.0, ads.held) } else { 0.0 };
            spray_offset_deg(recoil.index).length() * 0.5 + recoil.index.min(1.0) * 0.25 + grown
        }
        _ => 0.0,
    };
    let moving_deg = match &drill.0.kind {
        DrillKind::CounterStrafe(s) if player.speed() > s.deadzone_speed => s.bloom_deg * (player.speed() / s.max_speed).min(1.0) * 0.5,
        _ => 0.0,
    };
    if spread.firing_deg != firing_deg || spread.moving_deg != moving_deg {
        *spread = CrosshairSpread { firing_deg, moving_deg };
    }
}

/// Linear reset after releasing the trigger (fixed tick).
pub fn decay(time: Res<Time>, mut recoil: ResMut<Recoil>) {
    if !recoil.trigger_held && recoil.index > 0.0 {
        let rate = recoil.decay_rate;
        recoil.index = (recoil.index - rate * time.delta_secs()).max(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_two_bullets_exact_then_climb() {
        assert_eq!(spray_offset_deg(0.0), Vec2::ZERO);
        assert_eq!(spray_offset_deg(1.0), Vec2::ZERO);
        assert!(spray_offset_deg(2.0).y > 0.0);
        let ys: Vec<f32> = (0..11).map(|i| spray_offset_deg(i as f32).y).collect();
        assert!(ys.windows(2).all(|w| w[1] >= w[0]));
        assert!(spray_offset_deg(12.0).x != 0.0);
    }

    #[test]
    fn partial_reset_interpolates() {
        let half = spray_offset_deg(2.5).y;
        assert!(half > spray_offset_deg(2.0).y && half < spray_offset_deg(3.0).y);
    }
}
