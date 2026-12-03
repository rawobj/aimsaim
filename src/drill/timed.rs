//! Timed Shots: one head at a time with a time limit. The head shrinks as its
//! time runs out (hitbox included). Each kill shortens the limit by one step and
//! each miss or timeout gives one step back, so the pace settles where the
//! player can keep up instead of spiralling into nothing but timeouts.

use bevy::prelude::*;

use super::{ActiveDrill, ArenaAssets, DrillClock, DrillEntity, Hitbox, Target, def::{DrillKind, TimedDef}, rand_in};
use crate::state::{TargetExpired, TargetKilled, TargetMissed};

/// Size left at the moment time runs out, as a share of the full radius.
const MIN_SCALE: f32 = 0.35;

#[derive(Resource, Debug)]
pub struct TimedState {
    target: Entity,
    limit: f32,
    left: f32,
}

fn def(d: &ActiveDrill) -> &TimedDef {
    match &d.0.kind {
        DrillKind::Timed(t) => t,
        _ => unreachable!("timed systems run only for timed drills"),
    }
}

/// Next spot, at least a metre from the last so every target needs a flick.
fn next_spot(def: &TimedDef, last: Vec3) -> Vec3 {
    let mut p = last;
    for _ in 0..8 {
        p = Vec3::new(rand_in(def.x_range), rand_in(def.y_range), def.z);
        if p.distance(last) >= 1.0 {
            break;
        }
    }
    p
}

/// Radius at `left` seconds of `limit`: full size when fresh, `MIN_SCALE` at zero.
pub fn scale_at(left: f32, limit: f32) -> f32 {
    MIN_SCALE + (1.0 - MIN_SCALE) * (left / limit.max(1e-3)).clamp(0.0, 1.0)
}

/// One step faster after a kill, never below the floor.
pub fn tighten(limit: f32, def: &TimedDef) -> f32 {
    (limit * def.limit_decay).max(def.min_limit_s)
}

/// One step slower after a miss or timeout, never above the starting limit.
pub fn ease(limit: f32, def: &TimedDef) -> f32 {
    (limit / def.limit_decay).min(def.start_limit_s)
}

pub fn spawn(mut commands: Commands, drill: Res<ActiveDrill>, arena: Res<ArenaAssets>, mut meshes: ResMut<Assets<Mesh>>) {
    let def = def(&drill);
    let mesh = meshes.add(Sphere::new(def.radius).mesh().ico(4).expect("ico subdivisions in range"));
    let start = next_spot(def, Vec3::new(0.0, 1.68, def.z));
    let target = commands
        .spawn((
            DrillEntity,
            Target { active: true, ready_at: 0.0 },
            Hitbox::Sphere { radius: def.radius },
            Mesh3d(mesh),
            MeshMaterial3d(arena.sphere_material.clone()),
            Transform::from_translation(start),
        ))
        .id();
    commands.insert_resource(TimedState { target, limit: def.start_limit_s, left: def.start_limit_s });
}

fn place(tf: &mut Transform, hb: &mut Hitbox, target: &mut Target, def: &TimedDef, now: f32) {
    tf.translation = next_spot(def, tf.translation);
    tf.scale = Vec3::ONE;
    *hb = Hitbox::Sphere { radius: def.radius };
    target.active = true;
    target.ready_at = now;
}

/// Runs the clock on the current target; a timeout moves it on and counts as a lost target.
pub fn tick(
    time: Res<Time>,
    drill: Res<ActiveDrill>,
    clock: Res<DrillClock>,
    mut st: ResMut<TimedState>,
    mut q: Query<(&mut Transform, &mut Hitbox, &mut Target)>,
    mut expired: MessageWriter<TargetExpired>,
) {
    let def = def(&drill);
    let Ok((mut tf, mut hb, mut target)) = q.get_mut(st.target) else { return };
    st.left -= time.delta_secs();
    if st.left <= 0.0 {
        expired.write(TargetExpired);
        st.limit = ease(st.limit, def);
        st.left = st.limit;
        place(&mut tf, &mut hb, &mut target, def, clock.elapsed);
        return;
    }
    let s = scale_at(st.left, st.limit);
    tf.scale = Vec3::splat(s);
    *hb = Hitbox::Sphere { radius: def.radius * s };
}

pub fn react(
    mut kills: MessageReader<TargetKilled>,
    mut misses: MessageReader<TargetMissed>,
    drill: Res<ActiveDrill>,
    clock: Res<DrillClock>,
    mut st: ResMut<TimedState>,
    mut q: Query<(&mut Transform, &mut Hitbox, &mut Target)>,
) {
    let def = def(&drill);
    for _ in misses.read() {
        // Stretch the current target's clock too, keeping its shrink continuous.
        let eased = ease(st.limit, def);
        st.left *= eased / st.limit;
        st.limit = eased;
    }
    for kill in kills.read() {
        if kill.target != st.target {
            continue;
        }
        st.limit = tighten(st.limit, def);
        st.left = st.limit;
        if let Ok((mut tf, mut hb, mut target)) = q.get_mut(st.target) {
            place(&mut tf, &mut hb, &mut target, def, clock.elapsed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinks_with_time_left() {
        assert_eq!(scale_at(1.0, 1.0), 1.0);
        assert!((scale_at(0.0, 1.0) - MIN_SCALE).abs() < 1e-6);
        assert!(scale_at(0.5, 1.0) < 1.0 && scale_at(0.5, 1.0) > MIN_SCALE);
    }

    fn def() -> TimedDef {
        TimedDef {
            z: -12.0,
            radius: 0.11,
            x_range: (-4.5, 4.5),
            y_range: (1.3, 2.1),
            start_limit_s: 1.4,
            min_limit_s: 0.45,
            limit_decay: 0.97,
        }
    }

    #[test]
    fn limit_decays_to_floor() {
        let d = def();
        let mut limit = d.start_limit_s;
        for _ in 0..200 {
            limit = tighten(limit, &d);
        }
        assert_eq!(limit, d.min_limit_s);
    }

    #[test]
    fn misses_give_time_back() {
        let d = def();
        let fast = tighten(tighten(d.start_limit_s, &d), &d);
        assert!((ease(ease(fast, &d), &d) - d.start_limit_s).abs() < 1e-5);
        assert_eq!(ease(d.start_limit_s, &d), d.start_limit_s);
    }
}
