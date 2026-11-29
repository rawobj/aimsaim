//! Simulation runs in `FixedUpdate` at 128 Hz; rendering interpolates between
//! the last two ticks so moving bots stay smooth at any frame rate.

use bevy::prelude::*;

use super::Hitbox;
use crate::{camera::{EYE_HEIGHT, PlayerCamera}, drill::def::StrafeDef};

#[derive(Component, Debug, Clone, Copy)]
pub struct Sim {
    pub prev: Vec3,
    pub pos: Vec3,
    pub prev_crouch: f32,
    pub crouch: f32,
}

impl Sim {
    pub fn at(p: Vec3) -> Self {
        Self { prev: p, pos: p, prev_crouch: 0.0, crouch: 0.0 }
    }

    /// Jump without interpolating from the old spot.
    pub fn teleport(&mut self, p: Vec3) {
        self.prev = p;
        self.pos = p;
    }
}

/// The player's lateral movement (Counter-Strafe Duel); x only.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct PlayerMotion {
    pub prev_x: f32,
    pub x: f32,
    pub vx: f32,
}

impl PlayerMotion {
    pub fn speed(&self) -> f32 {
        self.vx.abs()
    }
}

/// Start of each tick: the current state becomes the interpolation origin.
pub fn snapshot(mut q: Query<&mut Sim>, mut player: ResMut<PlayerMotion>) {
    for mut s in &mut q {
        s.prev = s.pos;
        s.prev_crouch = s.crouch;
    }
    player.prev_x = player.x;
}

pub fn interpolate(
    time: Res<Time<Fixed>>,
    mut q: Query<(&Sim, &mut Transform, Option<&mut Hitbox>)>,
    player: Res<PlayerMotion>,
    mut cam: Single<&mut Transform, (With<PlayerCamera>, Without<Sim>)>,
) {
    let a = time.overstep_fraction().clamp(0.0, 1.0);
    for (s, mut tf, hb) in &mut q {
        tf.translation = s.prev.lerp(s.pos, a);
        if let Some(mut hb) = hb
            && let Hitbox::Humanoid { crouch } = hb.as_mut()
        {
            *crouch = s.prev_crouch + (s.crouch - s.prev_crouch) * a;
        }
    }
    let x = player.prev_x + (player.x - player.prev_x) * a;
    cam.translation = Vec3::new(x, EYE_HEIGHT, 0.0);
}

/// One fixed tick of A/D movement. Valorant-style: quick acceleration, and
/// pressing the opposite key brakes harder than letting go (counter-strafe).
pub fn step_player(m: &mut PlayerMotion, input: f32, def: &StrafeDef, dt: f32) {
    let v = m.vx;
    let accel = if input != 0.0 && v != 0.0 && input.signum() != v.signum() {
        def.accel + def.friction
    } else if input != 0.0 {
        def.accel
    } else {
        def.friction
    };
    let target = input * def.max_speed;
    let dv = target - v;
    let step = accel * dt;
    m.vx = if dv.abs() <= step { target } else { v + step * dv.signum() };
    m.x += m.vx * dt;
    if m.x.abs() > def.lane_half_width {
        m.x = m.x.clamp(-def.lane_half_width, def.lane_half_width);
        m.vx = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def() -> StrafeDef {
        StrafeDef {
            max_speed: 5.4,
            accel: 45.0,
            friction: 40.0,
            deadzone_speed: 1.62,
            bloom_deg: 4.5,
            lane_half_width: 30.0,
            bot_z: -14.0,
            bot_x_range: (-4.0, 4.0),
            move_before_s: 0.25,
            bot_window_s: 1.5,
            gap_s: (0.3, 1.0),
            hp: 150.0,
        }
    }

    fn ticks_until(m: &mut PlayerMotion, input: f32, pred: impl Fn(&PlayerMotion) -> bool) -> u32 {
        let d = def();
        for n in 1..1000 {
            step_player(m, input, &d, 1.0 / 128.0);
            if pred(m) {
                return n;
            }
        }
        panic!("never reached");
    }

    #[test]
    fn reaches_and_caps_run_speed() {
        let mut m = PlayerMotion::default();
        ticks_until(&mut m, 1.0, |m| m.vx >= 5.4);
        assert_eq!(m.vx, 5.4);
        step_player(&mut m, 1.0, &def(), 1.0 / 128.0);
        assert_eq!(m.vx, 5.4);
    }

    #[test]
    fn counter_strafe_stops_faster_than_release() {
        let below = |m: &PlayerMotion| m.vx <= 1.62;
        let mut a = PlayerMotion { vx: 5.4, ..default() };
        let release = ticks_until(&mut a, 0.0, below);
        let mut b = PlayerMotion { vx: 5.4, ..default() };
        let counter = ticks_until(&mut b, -1.0, below);
        assert!(counter < release, "counter {counter} vs release {release}");
    }
}
