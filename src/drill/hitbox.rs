//! Exact ray tests against the analytic hitbox shapes. Targets are not tested
//! against their render meshes, so a hit is never decided by polygon edges.

use bevy::math::Vec3;

/// Distance along a unit-length `dir` to the first intersection with a sphere.
pub fn ray_sphere(origin: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let oc = origin - center;
    let b = oc.dot(dir);
    let c = oc.length_squared() - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let sq = disc.sqrt();
    let t = if -b - sq >= 0.0 { -b - sq } else { -b + sq };
    (t >= 0.0).then_some(t)
}

/// Distance to a capsule with segment `a`–`b` and `radius`.
pub fn ray_capsule(origin: Vec3, dir: Vec3, a: Vec3, b: Vec3, radius: f32) -> Option<f32> {
    let ab = b - a;
    let ao = origin - a;
    let ab_ab = ab.dot(ab);
    let ab_d = ab.dot(dir);
    let ab_ao = ab.dot(ao);
    let qa = ab_ab - ab_d * ab_d;
    let qb = ab_ab * ao.dot(dir) - ab_ao * ab_d;
    let qc = ab_ab * ao.dot(ao) - ab_ao * ab_ao - radius * radius * ab_ab;

    let mut best: Option<f32> = None;
    if qa.abs() > f32::EPSILON {
        let disc = qb * qb - qa * qc;
        if disc >= 0.0 {
            let t = (-qb - disc.sqrt()) / qa;
            let y = ab_ao + t * ab_d;
            if t >= 0.0 && y > 0.0 && y < ab_ab {
                best = Some(t);
            }
        }
    }
    for cap in [a, b] {
        if let Some(t) = ray_sphere(origin, dir, cap, radius) {
            best = Some(best.map_or(t, |bt| bt.min(t)));
        }
    }
    best
}

/// Distance to an axis-aligned box (`center` ± `half`); `None` if the ray starts inside.
pub fn ray_aabb(origin: Vec3, dir: Vec3, center: Vec3, half: Vec3) -> Option<f32> {
    let inv = dir.recip();
    let t1 = (center - half - origin) * inv;
    let t2 = (center + half - origin) * inv;
    let tmin = t1.min(t2).max_element();
    let tmax = t1.max(t2).min_element();
    (tmax >= tmin.max(0.0) && tmin >= 0.0).then_some(tmin)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: Vec3 = Vec3::new(0.0, 1.7, 0.0);

    #[test]
    fn sphere_hit_and_miss() {
        let c = Vec3::new(0.0, 1.7, -12.0);
        let t = ray_sphere(EYE, Vec3::NEG_Z, c, 0.11).unwrap();
        assert!((t - 11.89).abs() < 1e-4);
        // Aim 0.12 m beside a 0.11 m head: miss.
        let dir = (c + Vec3::X * 0.12 - EYE).normalize();
        assert!(ray_sphere(EYE, dir, c, 0.11).is_none());
        // 0.10 m beside: hit.
        let dir = (c + Vec3::X * 0.10 - EYE).normalize();
        assert!(ray_sphere(EYE, dir, c, 0.11).is_some());
    }

    #[test]
    fn sphere_behind_is_miss() {
        assert!(ray_sphere(EYE, Vec3::Z, Vec3::new(0.0, 1.7, -5.0), 0.2).is_none());
    }

    #[test]
    fn capsule_body_and_caps() {
        let a = Vec3::new(0.0, 0.5, -10.0);
        let b = Vec3::new(0.0, 1.4, -10.0);
        let at = |p: Vec3| ray_capsule(EYE, (p - EYE).normalize(), a, b, 0.22);
        assert!(at(Vec3::new(0.0, 1.0, -10.0)).is_some());
        assert!(at(Vec3::new(0.21, 1.0, -10.0)).is_some());
        assert!(at(Vec3::new(0.30, 1.0, -10.0)).is_none());
        // Top cap rounds off: just above b inside the radius is still a hit.
        assert!(at(Vec3::new(0.0, 1.55, -10.0)).is_some());
        assert!(at(Vec3::new(0.0, 1.70, -10.0)).is_none());
    }

    #[test]
    fn aabb() {
        let wall = Vec3::new(0.0, 3.0, -14.1);
        let half = Vec3::new(12.0, 3.0, 0.1);
        let t = ray_aabb(EYE, Vec3::NEG_Z, wall, half).unwrap();
        assert!((t - 14.0).abs() < 1e-4);
        assert!(ray_aabb(EYE, Vec3::Z, wall, half).is_none());
        // Axis-parallel ray beside the box.
        assert!(ray_aabb(Vec3::new(13.0, 1.7, 0.0), Vec3::NEG_Z, wall, half).is_none());
    }
}
