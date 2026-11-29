//! Humanoid bots. One function defines the body for both rendering and hit
//! tests, so what you see is exactly what you can hit.

use bevy::prelude::*;

use super::{Hitbox, Target, hitbox};
use crate::state::Zone;

pub const HEAD_RADIUS: f32 = 0.11;
pub const TORSO_RADIUS: f32 = 0.22;
const LEG_RADIUS: f32 = 0.15;

/// Parts relative to the bot's feet; `crouch` blends standing (0) to crouched (1).
#[derive(Debug, Clone, Copy)]
pub struct Shape {
    pub head: Vec3,
    /// Capsule segment ends.
    pub torso: (Vec3, Vec3),
    pub legs: (Vec3, Vec3),
}

pub fn shape(crouch: f32) -> Shape {
    let c = crouch.clamp(0.0, 1.0);
    let lerp = |stand: f32, crouched: f32| stand + (crouched - stand) * c;
    // Standing torso spans 0.40–1.50 m (1.10 m tall); crouched 0.30–1.00 m.
    let torso_lo = lerp(0.40, 0.30) + TORSO_RADIUS;
    let torso_hi = lerp(1.50, 1.00) - TORSO_RADIUS;
    let legs_hi = lerp(0.50, 0.38) - LEG_RADIUS;
    Shape {
        head: Vec3::Y * lerp(1.68, 1.15),
        torso: (Vec3::Y * torso_lo, Vec3::Y * torso_hi.max(torso_lo)),
        legs: (Vec3::Y * LEG_RADIUS, Vec3::Y * legs_hi.max(LEG_RADIUS)),
    }
}

/// Nearest hit on a humanoid at `feet`, with the zone it struck.
pub fn ray_humanoid(origin: Vec3, dir: Vec3, feet: Vec3, crouch: f32) -> Option<(f32, Zone)> {
    let s = shape(crouch);
    let parts = [
        (hitbox::ray_sphere(origin, dir, feet + s.head, HEAD_RADIUS), Zone::Head),
        (hitbox::ray_capsule(origin, dir, feet + s.torso.0, feet + s.torso.1, TORSO_RADIUS), Zone::Body),
        (hitbox::ray_capsule(origin, dir, feet + s.legs.0, feet + s.legs.1, LEG_RADIUS), Zone::Body),
    ];
    parts
        .into_iter()
        .filter_map(|(t, z)| t.map(|t| (t, z)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

#[derive(Component, Clone, Copy)]
pub enum BotPart {
    Head,
    Torso,
    Legs,
}

#[derive(Resource)]
pub struct BotAssets {
    head: Handle<Mesh>,
    torso: Handle<Mesh>,
    legs: Handle<Mesh>,
    body_mat: Handle<StandardMaterial>,
    head_mat: Handle<StandardMaterial>,
}

pub fn setup_assets(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let stand = shape(0.0);
    commands.insert_resource(BotAssets {
        head: meshes.add(Sphere::new(HEAD_RADIUS).mesh().ico(3).expect("ico subdivisions in range")),
        torso: meshes.add(Capsule3d::new(TORSO_RADIUS, stand.torso.1.y - stand.torso.0.y)),
        legs: meshes.add(Capsule3d::new(LEG_RADIUS, stand.legs.1.y - stand.legs.0.y)),
        body_mat: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(0x5B, 0x6B, 0x80),
            perceptual_roughness: 0.7,
            ..default()
        }),
        head_mat: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(0xF0, 0x5A, 0x60),
            emissive: LinearRgba::rgb(0.6, 0.1, 0.12),
            perceptual_roughness: 0.6,
            ..default()
        }),
    });
}

/// Spawns a bot (inactive and hidden until a drill shows it).
pub fn spawn(commands: &mut Commands, assets: &BotAssets, feet: Vec3, extra: impl Bundle) -> Entity {
    commands
        .spawn((
            super::DrillEntity,
            Target { active: false, ready_at: 0.0 },
            Hitbox::Humanoid { crouch: 0.0 },
            super::sim::Sim::at(feet),
            Transform::from_translation(feet),
            Visibility::Hidden,
            extra,
        ))
        .with_children(|p| {
            p.spawn((BotPart::Head, Mesh3d(assets.head.clone()), MeshMaterial3d(assets.head_mat.clone()), Transform::default()));
            p.spawn((BotPart::Torso, Mesh3d(assets.torso.clone()), MeshMaterial3d(assets.body_mat.clone()), Transform::default()));
            p.spawn((BotPart::Legs, Mesh3d(assets.legs.clone()), MeshMaterial3d(assets.body_mat.clone()), Transform::default()));
        })
        .id()
}

/// Places the meshes from the same shape the hit test uses.
pub fn pose(bots: Query<(&Hitbox, &Children)>, mut parts: Query<(&BotPart, &mut Transform)>) {
    let stand = shape(0.0);
    let stand_torso = stand.torso.1.y - stand.torso.0.y;
    let stand_legs = stand.legs.1.y - stand.legs.0.y;
    for (hb, children) in &bots {
        let Hitbox::Humanoid { crouch } = *hb else { continue };
        let s = shape(crouch);
        for child in children {
            let Ok((part, mut tf)) = parts.get_mut(*child) else { continue };
            let (pos, scale_y) = match part {
                BotPart::Head => (s.head, 1.0),
                BotPart::Torso => ((s.torso.0 + s.torso.1) * 0.5, (s.torso.1.y - s.torso.0.y).max(0.01) / stand_torso),
                BotPart::Legs => ((s.legs.0 + s.legs.1) * 0.5, (s.legs.1.y - s.legs.0.y).max(0.01) / stand_legs),
            };
            tf.translation = pos;
            tf.scale = Vec3::new(1.0, scale_y.clamp(0.05, 1.0), 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: Vec3 = Vec3::new(0.0, 1.7, 0.0);

    #[test]
    fn head_and_body_zones() {
        let feet = Vec3::new(0.0, 0.0, -10.0);
        let at = |y: f32, crouch: f32| ray_humanoid(EYE, (Vec3::new(0.0, y, -10.0) - EYE).normalize(), feet, crouch);
        assert_eq!(at(1.68, 0.0).unwrap().1, Zone::Head);
        assert_eq!(at(1.0, 0.0).unwrap().1, Zone::Body);
        assert_eq!(at(0.2, 0.0).unwrap().1, Zone::Body);
        assert!(at(1.85, 0.0).is_none());
        // Crouched: standing head height is now empty air, head sits at 1.15.
        assert!(at(1.68, 1.0).is_none());
        assert_eq!(at(1.15, 1.0).unwrap().1, Zone::Head);
    }

    #[test]
    fn spec_dimensions() {
        let s = shape(0.0);
        assert_eq!(s.head.y, 1.68);
        let torso_height = (s.torso.1.y + TORSO_RADIUS) - (s.torso.0.y - TORSO_RADIUS);
        assert!((torso_height - 1.10).abs() < 1e-5);
        assert!((shape(1.0).head.y - 1.15).abs() < 1e-5);
    }
}
