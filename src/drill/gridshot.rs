//! Headshot Gridshot: head-sized spheres in a strict eye-level band.

use bevy::prelude::*;

use super::{ActiveDrill, ArenaAssets, DrillClock, DrillEntity, Hitbox, Target, def::{DrillKind, GridshotDef}, rand_in};
use crate::state::TargetKilled;

const MAX_TARGETS: usize = 16;

fn def(d: &ActiveDrill) -> &GridshotDef {
    match &d.0.kind {
        DrillKind::Gridshot(g) => g,
        _ => unreachable!("gridshot systems run only for gridshot drills"),
    }
}

/// Random spot in the band at least `min_gap` from every `other` target.
pub fn pick_position(def: &GridshotDef, others: &[Vec3]) -> Vec3 {
    let mut candidate = Vec3::ZERO;
    let mut best_gap = -1.0;
    for _ in 0..64 {
        let p = Vec3::new(rand_in(def.x_range), rand_in(def.y_range), def.z);
        let gap = others.iter().map(|o| o.distance(p)).fold(f32::INFINITY, f32::min);
        if gap >= def.min_gap {
            return p;
        }
        // Only reachable with an over-packed band; never loop forever.
        if gap > best_gap {
            best_gap = gap;
            candidate = p;
        }
    }
    candidate
}

pub fn spawn(mut commands: Commands, drill: Res<ActiveDrill>, arena: Res<ArenaAssets>, mut meshes: ResMut<Assets<Mesh>>) {
    let def = def(&drill);
    let mesh = meshes.add(Sphere::new(def.radius).mesh().ico(4).expect("ico subdivisions in range"));
    let count = def.count.min(MAX_TARGETS);
    let mut placed = [Vec3::ZERO; MAX_TARGETS];
    for i in 0..count {
        placed[i] = pick_position(def, &placed[..i]);
        commands.spawn((
            DrillEntity,
            Target { active: true, ready_at: 0.0 },
            Hitbox::Sphere { radius: def.radius },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(arena.sphere_material.clone()),
            Transform::from_translation(placed[i]),
        ));
    }
}

/// Moves the killed target instead of despawning it, so a kill never allocates.
pub fn react(
    mut kills: MessageReader<TargetKilled>,
    drill: Res<ActiveDrill>,
    clock: Res<DrillClock>,
    mut targets: Query<(Entity, &mut Transform, &mut Target)>,
) {
    let def = def(&drill);
    for kill in kills.read() {
        let mut others = [Vec3::ZERO; MAX_TARGETS];
        let mut n = 0;
        for (e, tf, _) in &targets {
            if e != kill.target && n < MAX_TARGETS {
                others[n] = tf.translation;
                n += 1;
            }
        }
        let p = pick_position(def, &others[..n]);
        if let Ok((_, mut tf, mut target)) = targets.get_mut(kill.target) {
            tf.translation = p;
            target.active = true;
            target.ready_at = clock.elapsed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> GridshotDef {
        GridshotDef { count: 6, radius: 0.11, z: -12.0, x_range: (-4.0, 4.0), y_range: (1.55, 1.80), min_gap: 0.6 }
    }

    #[test]
    fn positions_respect_band_and_gap() {
        let d = spec();
        for _ in 0..200 {
            let mut placed = Vec::new();
            for _ in 0..d.count {
                let p = pick_position(&d, &placed);
                assert!((d.x_range.0..=d.x_range.1).contains(&p.x));
                assert!((d.y_range.0..=d.y_range.1).contains(&p.y));
                assert_eq!(p.z, d.z);
                for o in &placed {
                    assert!(o.distance(p) >= d.min_gap);
                }
                placed.push(p);
            }
        }
    }
}
