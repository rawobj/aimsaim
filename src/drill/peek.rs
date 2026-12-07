//! Wide-Swing & Jiggle: a bot peeks a corner at run speed. Jiggles show a sliver
//! and pull back; wide swings run out, stop, crouch, and "win the duel" if not
//! killed within `hold_s`.

use bevy::prelude::*;

use super::{
    ActiveDrill, ArenaAssets, Blocker, DrillClock, DrillEntity, Health, Target,
    bot::{self, BotAssets, TORSO_RADIUS},
    def::{DrillKind, PeekDef},
    rand_in,
    sim::Sim,
};
use crate::state::{TargetExpired, TargetKilled};

const CROUCH_SPEED: f32 = 1.0 / 0.12;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Waiting,
    Out,
    Holding,
    Back,
}

#[derive(Resource, Debug)]
pub struct PeekState {
    bot: Entity,
    /// +1: cover on the left, bot swings right. -1: mirrored.
    side: f32,
    phase: Phase,
    timer: f32,
    wide: bool,
    /// Bot position along the swing; 0 is the corner, negative is behind cover.
    along: f32,
    vel: f32,
    exposed: bool,
}

fn def(d: &ActiveDrill) -> &PeekDef {
    match &d.0.kind {
        DrillKind::WideSwing(p) => p,
        _ => unreachable!("peek systems run only for wide-swing drills"),
    }
}

pub fn spawn(
    mut commands: Commands,
    drill: Res<ActiveDrill>,
    bots: Res<BotAssets>,
    arena: Res<ArenaAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let def = def(&drill);
    let side = if rand::random::<bool>() { 1.0 } else { -1.0 };
    // Cover wall: 8 m wide, its edge (the corner) on the center line.
    let size = Vec3::new(8.0, 3.0, 0.3);
    commands.spawn((
        DrillEntity,
        Mesh3d(meshes.add(Cuboid::from_size(size))),
        MeshMaterial3d(arena.wall_material.clone()),
        Transform::from_xyz(-side * size.x * 0.5, size.y * 0.5, def.cover_z),
        Blocker { half: size * 0.5 },
    ));
    let feet = Vec3::new(-side * def.start_offset, 0.0, def.bot_z);
    let bot = bot::spawn(&mut commands, &bots, feet, Health { hp: def.hp, max: def.hp });
    commands.insert_resource(PeekState {
        bot,
        side,
        phase: Phase::Waiting,
        timer: rand_in(def.gap_s),
        wide: false,
        along: -def.start_offset,
        vel: 0.0,
        exposed: false,
    });
}

/// One fixed tick of the peek.
pub fn step(
    time: Res<Time>,
    drill: Res<ActiveDrill>,
    clock: Res<DrillClock>,
    mut st: ResMut<PeekState>,
    mut bots: Query<(&mut Sim, &mut Target, &mut Health, &mut Visibility)>,
    mut expired: MessageWriter<TargetExpired>,
) {
    let def = def(&drill);
    let dt = time.delta_secs();
    let Ok((mut sim, mut target, mut health, mut vis)) = bots.get_mut(st.bot) else { return };
    let st = &mut *st;
    match st.phase {
        Phase::Waiting => {
            st.timer -= dt;
            if st.timer <= 0.0 {
                st.wide = rand::random::<f32>() >= def.jiggle_chance;
                st.along = -def.start_offset;
                st.vel = 0.0;
                st.exposed = false;
                st.phase = Phase::Out;
                sim.teleport(Vec3::new(st.side * st.along, 0.0, def.bot_z));
                sim.crouch = 0.0;
                sim.prev_crouch = 0.0;
                health.hp = health.max;
                target.active = true;
                target.ready_at = f32::INFINITY;
                *vis = Visibility::Inherited;
            }
        }
        Phase::Out => {
            let stop = if st.wide { def.wide_exposure } else { def.jiggle_exposure };
            if move_to(&mut st.along, &mut st.vel, stop, def.run_speed, def.accel, dt) {
                st.phase = if st.wide { Phase::Holding } else { Phase::Back };
                st.timer = 0.0;
            }
        }
        Phase::Holding => {
            st.timer += dt;
            if st.timer * 1000.0 >= def.crouch_delay_ms {
                sim.crouch = (sim.crouch + CROUCH_SPEED * dt).min(1.0);
            }
            if st.timer >= def.hold_s {
                expired.write(TargetExpired);
                st.phase = Phase::Back;
            }
        }
        Phase::Back => {
            sim.crouch = (sim.crouch - CROUCH_SPEED * dt).max(0.0);
            if move_to(&mut st.along, &mut st.vel, -def.start_offset, def.run_speed, def.accel, dt) {
                hide(st, &mut target, &mut vis, def);
            }
        }
    }
    if st.phase != Phase::Waiting {
        if !st.exposed && st.along + TORSO_RADIUS > 0.0 {
            st.exposed = true;
            target.ready_at = clock.elapsed;
        }
        sim.pos = Vec3::new(st.side * st.along, 0.0, def.bot_z);
    }
}

/// One tick of 1-D movement toward `target`: accelerate up to `max_speed`,
/// brake in time to stop on it. Returns true once stopped there.
pub fn move_to(pos: &mut f32, vel: &mut f32, target: f32, max_speed: f32, accel: f32, dt: f32) -> bool {
    let d = target - *pos;
    if d.abs() < 1e-3 && vel.abs() < accel * dt {
        *pos = target;
        *vel = 0.0;
        return true;
    }
    // Fastest speed from which we can still stop at the target, judged from
    // where this tick will leave us so braking never starts a tick late.
    let ahead = (d.abs() - vel.abs() * dt).max(0.0);
    let want = d.signum() * max_speed.min((2.0 * accel * ahead).sqrt());
    let dv = want - *vel;
    let step = accel * dt;
    *vel += dv.clamp(-step, step);
    let next = *pos + *vel * dt;
    // Never overshoot within a tick.
    if (target - next).signum() != d.signum() {
        *pos = target;
        *vel = 0.0;
        return true;
    }
    *pos = next;
    false
}

fn hide(st: &mut PeekState, target: &mut Target, vis: &mut Visibility, def: &PeekDef) {
    st.phase = Phase::Waiting;
    st.timer = rand_in(def.gap_s);
    target.active = false;
    *vis = Visibility::Hidden;
}

pub fn react(
    mut kills: MessageReader<TargetKilled>,
    drill: Res<ActiveDrill>,
    mut st: ResMut<PeekState>,
    mut bots: Query<(&mut Target, &mut Visibility)>,
) {
    let def = def(&drill);
    for kill in kills.read() {
        if kill.target != st.bot {
            continue;
        }
        if let Ok((mut target, mut vis)) = bots.get_mut(st.bot) {
            hide(&mut st, &mut target, &mut vis, def);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 128.0;

    /// Ticks to arrive, peak speed, speed on the tick before arriving.
    fn run(from: f32, v0: f32, to: f32) -> (u32, f32, f32) {
        let (mut p, mut v, mut peak) = (from, v0, 0.0f32);
        for n in 1..5000 {
            let before = v.abs();
            if move_to(&mut p, &mut v, to, 5.4, 30.0, DT) {
                assert_eq!(p, to);
                return (n, peak, before);
            }
            peak = peak.max(v.abs());
            assert!(v.abs() <= 5.4 + 1e-4);
        }
        panic!("never arrived");
    }

    #[test]
    fn wide_swing_reaches_run_speed_and_stops() {
        let (ticks, peak, _) = run(-1.5, 0.0, 1.8);
        assert!((peak - 5.4).abs() < 0.05, "peak {peak}");
        // 3.3 m with ramps: slower than the 0.61 s an instant 5.4 m/s would take.
        let secs = ticks as f32 * DT;
        assert!(secs > 0.7 && secs < 1.0, "{secs}");
    }

    #[test]
    fn jiggle_brakes_before_reversing() {
        let (_, _, arriving) = run(-1.5, 0.0, 0.35);
        assert!(arriving < 0.5, "still at {arriving} m/s when reversing");
        let (ticks, _, _) = run(0.35, 0.0, -1.5);
        assert!(ticks > 1);
    }
}
