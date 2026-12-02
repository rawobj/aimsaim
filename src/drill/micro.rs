//! Micro-Correction: one head at a time, a small angular step from the last.

use bevy::prelude::*;

use super::{ActiveDrill, ArenaAssets, DrillClock, DrillEntity, Hitbox, Target, def::{DrillKind, MicroDef, StepFrom}, rand_in};
use crate::{
    camera::{EYE_HEIGHT, PlayerCamera},
    state::TargetKilled,
};

const EYE: Vec3 = Vec3::new(0.0, EYE_HEIGHT, 0.0);

fn def(d: &ActiveDrill) -> &MicroDef {
    match &d.0.kind {
        DrillKind::MicroCorrection(m) => m,
        _ => unreachable!("micro systems run only for micro drills"),
    }
}

/// Next target: `step_deg` away from `prev` (as seen from the eye) in a random
/// direction, projected onto the target plane and clamped to the area. Clamping
/// can shrink the step at an edge, so a few directions are tried and the one
/// closest to the requested step wins.
pub fn next_position(def: &MicroDef, prev: Vec3) -> Vec3 {
    let d = (prev - EYE).normalize();
    let yaw = (-d.x).atan2(-d.z);
    let pitch = d.y.atan2(d.x.hypot(d.z));
    let mut best = prev;
    let mut best_err = f32::INFINITY;
    for _ in 0..12 {
        let step = rand_in(def.step_deg).to_radians();
        let phi = rand::random_range(0.0..std::f32::consts::TAU);
        let (y2, p2) = (yaw + step * phi.cos(), pitch + step * phi.sin());
        let dir = Quat::from_euler(EulerRot::YXZ, y2, p2, 0.0) * Vec3::NEG_Z;
        let t = (def.z - EYE.z) / dir.z;
        if t.is_nan() || t <= 0.0 {
            continue;
        }
        let mut p = EYE + dir * t;
        p.x = p.x.clamp(def.x_range.0, def.x_range.1);
        p.y = p.y.clamp(def.y_range.0, def.y_range.1);
        p.z = def.z;
        let actual = d.angle_between((p - EYE).normalize()).to_degrees();
        let err = if actual < def.step_deg.0 { def.step_deg.0 - actual } else if actual > def.step_deg.1 { actual - def.step_deg.1 } else { 0.0 };
        if err < best_err {
            best_err = err;
            best = p;
            if err == 0.0 {
                break;
            }
        }
    }
    best
}

pub fn spawn(mut commands: Commands, drill: Res<ActiveDrill>, arena: Res<ArenaAssets>, mut meshes: ResMut<Assets<Mesh>>) {
    let def = def(&drill);
    let mesh = meshes.add(Sphere::new(def.radius).mesh().ico(4).expect("ico subdivisions in range"));
    let start = Vec3::new(0.0, (def.y_range.0 + def.y_range.1) * 0.5, def.z);
    commands.spawn((
        DrillEntity,
        Target { active: true, ready_at: 0.0 },
        Hitbox::Sphere { radius: def.radius },
        Mesh3d(mesh),
        MeshMaterial3d(arena.sphere_material.clone()),
        Transform::from_translation(next_position(def, start)),
    ));
}

/// Where the aim ray meets the target plane (falls back to the plane center
/// when aiming away from it).
fn aim_point(def: &MicroDef, aim: Quat) -> Vec3 {
    let dir = aim * Vec3::NEG_Z;
    let t = (def.z - EYE.z) / dir.z;
    if t.is_nan() || t <= 0.0 {
        return Vec3::new(0.0, EYE.y, def.z);
    }
    let mut p = EYE + dir * t;
    p.z = def.z;
    p
}

pub fn react(
    mut kills: MessageReader<TargetKilled>,
    drill: Res<ActiveDrill>,
    clock: Res<DrillClock>,
    cam: Single<&PlayerCamera>,
    mut targets: Query<(&mut Transform, &mut Target)>,
) {
    let def = def(&drill);
    for kill in kills.read() {
        if let Ok((mut tf, mut target)) = targets.get_mut(kill.target) {
            let from = match def.step_from {
                StepFrom::LastTarget => tf.translation,
                StepFrom::Aim => aim_point(def, cam.aim()),
            };
            tf.translation = next_position(def, from);
            target.active = true;
            target.ready_at = clock.elapsed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_stay_in_area_and_mostly_in_range() {
        let def = MicroDef { z: -15.0, radius: 0.11, step_deg: (5.0, 15.0), step_from: StepFrom::LastTarget, x_range: (-5.0, 5.0), y_range: (1.45, 1.85) };
        let mut p = Vec3::new(0.0, 1.65, -15.0);
        let mut in_range = 0;
        for _ in 0..500 {
            let n = next_position(&def, p);
            assert!((def.x_range.0..=def.x_range.1).contains(&n.x));
            assert!((def.y_range.0..=def.y_range.1).contains(&n.y));
            assert_eq!(n.z, def.z);
            let step = (p - EYE).normalize().angle_between((n - EYE).normalize()).to_degrees();
            if (4.9..=15.1).contains(&step) {
                in_range += 1;
            }
            p = n;
        }
        assert!(in_range > 450, "{in_range}/500 steps in 5-15 degrees");
    }

    #[test]
    fn micro_steps_from_aim_are_tiny() {
        let def = MicroDef { z: -12.0, radius: 0.08, step_deg: (0.5, 2.5), step_from: StepFrom::Aim, x_range: (-4.0, 4.0), y_range: (1.40, 1.95) };
        let aim = Quat::from_euler(EulerRot::YXZ, 0.05, -0.01, 0.0);
        let from = aim_point(&def, aim);
        for _ in 0..200 {
            let n = next_position(&def, from);
            let step = (from - EYE).normalize().angle_between((n - EYE).normalize()).to_degrees();
            assert!((0.45..=2.55).contains(&step), "{step}");
        }
    }
}
