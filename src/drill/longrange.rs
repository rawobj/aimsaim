//! Long Range Taps: one bot at a time far down a long lane, head about the size
//! of a crosshair dot. With rifle spread on, spamming taps faster than the
//! recoil resets widens the error until shots miss; patient taps (or ADS) hit.

use bevy::prelude::*;

use super::{
    ActiveDrill, DrillClock, Health, Target,
    bot::{self, BotAssets},
    def::{DrillKind, LongRangeDef},
    rand_in,
    sim::Sim,
};
use crate::state::TargetKilled;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Waiting(f32),
    Live,
}

#[derive(Resource, Debug)]
pub struct LongRangeState {
    bot: Entity,
    phase: Phase,
    /// Strafe: current velocity (m/s along x), lane centre, time to next turn.
    vel: f32,
    centre: f32,
    turn_in: f32,
}

fn def(d: &ActiveDrill) -> &LongRangeDef {
    match &d.0.kind {
        DrillKind::LongRange(l) => l,
        _ => unreachable!("long-range systems run only for long-range drills"),
    }
}

/// A spot `distance` away, up to `spread_deg` left or right of straight ahead.
pub fn spot(def: &LongRangeDef) -> Vec3 {
    let d = rand_in(def.distance);
    let a = rand_in((-def.spread_deg, def.spread_deg)).to_radians();
    Vec3::new(d * a.tan(), 0.0, -d)
}

pub fn spawn(mut commands: Commands, drill: Res<ActiveDrill>, bots: Res<BotAssets>, clock: Option<Res<DrillClock>>) {
    let def = def(&drill);
    let feet = spot(def);
    let bot = bot::spawn(&mut commands, &bots, feet, Health { hp: def.hp, max: def.hp });
    commands.entity(bot).insert((Visibility::Inherited, Target { active: true, ready_at: clock.map_or(0.0, |c| c.elapsed) }));
    commands.insert_resource(LongRangeState { bot, phase: Phase::Live, vel: 0.0, centre: feet.x, turn_in: 0.0 });
}

/// Fixed tick: respawn after the gap, and move strafing bots side to side.
pub fn step(
    time: Res<Time>,
    drill: Res<ActiveDrill>,
    clock: Res<DrillClock>,
    mut st: ResMut<LongRangeState>,
    mut bots: Query<(&mut Sim, &mut Target, &mut Health, &mut Visibility)>,
) {
    let def = def(&drill);
    let dt = time.delta_secs();
    let Ok((mut sim, mut target, mut health, mut vis)) = bots.get_mut(st.bot) else { return };
    match st.phase {
        Phase::Waiting(left) => {
            let left = left - dt;
            if left > 0.0 {
                st.phase = Phase::Waiting(left);
                return;
            }
            let feet = spot(def);
            sim.teleport(feet);
            health.hp = health.max;
            target.active = true;
            target.ready_at = clock.elapsed;
            *vis = Visibility::Inherited;
            st.centre = feet.x;
            st.vel = if rand::random::<f32>() < def.strafe_chance {
                rand_in(def.strafe_speed) * if rand::random::<bool>() { 1.0 } else { -1.0 }
            } else {
                0.0
            };
            st.turn_in = rand_in((0.35, 0.9));
            st.phase = Phase::Live;
        }
        Phase::Live => {
            if st.vel == 0.0 {
                return;
            }
            st.turn_in -= dt;
            let mut x = sim.pos.x + st.vel * dt;
            // Turn on a timer like a player's ADAD, and never wander more than 1.5 m.
            if st.turn_in <= 0.0 || (x - st.centre).abs() > 1.5 {
                st.vel = -st.vel;
                st.turn_in = rand_in((0.35, 0.9));
                x = x.clamp(st.centre - 1.5, st.centre + 1.5);
            }
            sim.pos.x = x;
        }
    }
}

pub fn react(
    mut kills: MessageReader<TargetKilled>,
    drill: Res<ActiveDrill>,
    mut st: ResMut<LongRangeState>,
    mut bots: Query<&mut Visibility>,
) {
    let def = def(&drill);
    for kill in kills.read() {
        if kill.target != st.bot {
            continue;
        }
        if let Ok(mut vis) = bots.get_mut(st.bot) {
            *vis = Visibility::Hidden;
        }
        st.phase = Phase::Waiting(rand_in(def.gap_s));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_are_far_and_inside_the_room() {
        let def = LongRangeDef {
            distance: (55.0, 85.0),
            spread_deg: 6.0,
            strafe_chance: 0.3,
            strafe_speed: (1.5, 3.0),
            gap_s: (0.3, 0.8),
            hp: 150.0,
        };
        for _ in 0..500 {
            let p = spot(&def);
            assert!((55.0..=85.0).contains(&-p.z));
            assert!(p.x.abs() < 10.0, "{p:?} outside the 24 m wide lane");
        }
    }
}
