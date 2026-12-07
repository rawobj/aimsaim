pub mod bot;
pub mod burst;
pub mod def;
pub mod gridshot;
pub mod hitbox;
pub mod micro;
pub mod peek;
pub mod recoil;
pub mod sim;
pub mod strafe;
pub mod timed;
pub mod longrange;

use bevy::{asset::io::file::FileAssetReader, prelude::*, window::PrimaryWindow};

use crate::{
    camera::PlayerCamera,
    state::{
        AppState, DrillCompleted, Frame, ShotFired, TargetHit, TargetKilled, TargetMissed, Zone,
    },
};
use def::{DrillDef, DrillKind};
use sim::PlayerMotion;

/// Everything a drill spawns; cleared when a run ends or is abandoned.
#[derive(Component)]
pub struct DrillEntity;

#[derive(Component, Debug, Clone, Copy)]
pub enum Hitbox {
    Sphere { radius: f32 },
    Humanoid { crouch: f32 },
}

#[derive(Component, Debug)]
pub struct Target {
    /// Only active targets can be hit.
    pub active: bool,
    /// Drill time at which the target became shootable.
    pub ready_at: f32,
}

#[derive(Component, Debug)]
pub struct Health {
    pub hp: f32,
    pub max: f32,
}

/// Solid box that stops bullets (`Transform` translation ± `half`).
#[derive(Component, Debug)]
pub struct Blocker {
    pub half: Vec3,
}

#[derive(Resource, Debug, Default)]
pub struct DrillLibrary {
    pub drills: Vec<DrillDef>,
    pub errors: Vec<String>,
    pub selected: usize,
}

#[derive(Resource, Debug, Clone)]
pub struct ActiveDrill(pub DrillDef);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tag {
    Gridshot,
    Micro,
    Peek,
    Strafe,
    Burst,
    Timed,
    Long,
}

impl ActiveDrill {
    pub fn tag(&self) -> Tag {
        match self.0.kind {
            DrillKind::Gridshot(_) => Tag::Gridshot,
            DrillKind::MicroCorrection(_) => Tag::Micro,
            DrillKind::WideSwing(_) => Tag::Peek,
            DrillKind::CounterStrafe(_) => Tag::Strafe,
            DrillKind::BurstReset(_) => Tag::Burst,
            DrillKind::Timed(_) => Tag::Timed,
            DrillKind::LongRange(_) => Tag::Long,
        }
    }
}

pub fn drill_is(tag: Tag) -> impl Fn(Option<Res<ActiveDrill>>) -> bool + Clone {
    move |d: Option<Res<ActiveDrill>>| d.is_some_and(|d| d.tag() == tag)
}

#[derive(Resource)]
pub struct DrillClock {
    pub countdown: Timer,
    pub remaining: f32,
    /// Seconds since the drill went live (paused time excluded).
    pub elapsed: f32,
    last_kill_at: f32,
}

/// Prompt and flash the HUD shows on behalf of the running drill.
#[derive(Resource, Default)]
pub struct DrillHud {
    pub prompt: Option<&'static str>,
    pub move_error_until: f32,
}

#[derive(Resource)]
pub struct ArenaAssets {
    pub sphere_material: Handle<StandardMaterial>,
    pub wall_material: Handle<StandardMaterial>,
}

/// Front face of the back wall; every target must be closer than this.
pub const BACK_WALL_Z: f32 = -18.0;

const IMPACT_POOL: usize = 48;
const IMPACT_LIFE: f32 = 1.2;

#[derive(Component)]
struct Impact {
    age: f32,
    /// Scale at placement (larger far away to keep the on-screen size).
    size: f32,
}

#[derive(Resource)]
struct ImpactPool {
    entities: Vec<Entity>,
    next: usize,
}

pub struct DrillPlugin;

impl Plugin for DrillPlugin {
    fn build(&self, app: &mut App) {
        let (drills, errors) = def::load_all(&FileAssetReader::get_base_path().join("assets/drills"));
        info!("loaded {} drills", drills.len());
        for e in &errors {
            warn!("drill file: {e}");
        }
        app.insert_resource(DrillLibrary { drills, errors, selected: 0 })
            .init_resource::<PlayerMotion>()
            .init_resource::<DrillHud>()
            .init_resource::<recoil::Recoil>()
            .add_systems(Startup, (spawn_arena, bot::setup_assets))
            .add_systems(
                OnEnter(AppState::Countdown),
                (
                    start_run,
                    (
                        gridshot::spawn.run_if(drill_is(Tag::Gridshot)),
                        micro::spawn.run_if(drill_is(Tag::Micro)),
                        peek::spawn.run_if(drill_is(Tag::Peek)),
                        strafe::spawn.run_if(drill_is(Tag::Strafe)),
                        burst::spawn.run_if(drill_is(Tag::Burst)),
                        timed::spawn.run_if(drill_is(Tag::Timed)),
                        longrange::spawn.run_if(drill_is(Tag::Long)),
                    ),
                )
                    .chain(),
            )
            .add_systems(OnExit(AppState::InDrill), |mut ads: ResMut<crate::camera::Ads>| *ads = default())
            .add_systems(OnEnter(AppState::MainMenu), clear_drill)
            .add_systems(OnEnter(AppState::PostRun), clear_drill)
            .add_systems(Update, countdown.run_if(in_state(AppState::Countdown)))
            .add_systems(
                Update,
                (sim::interpolate, bot::pose).chain().in_set(Frame::Pose).run_if(|s: Res<State<AppState>>| s.get().is_live()),
            )
            .add_systems(
                Update,
                (
                    (recoil::update_ads, recoil::view_kick).chain().in_set(Frame::Pose).before(crate::camera::apply_view),
                    recoil::crosshair_spread.in_set(Frame::Feedback),
                )
                    .run_if(in_state(AppState::InDrill)),
            )
            .add_systems(
                Update,
                (
                    recoil::fire.in_set(Frame::Fire),
                    resolve_shots.in_set(Frame::Resolve),
                    apply_damage.in_set(Frame::Damage),
                    (
                        gridshot::react.run_if(drill_is(Tag::Gridshot)),
                        micro::react.run_if(drill_is(Tag::Micro)),
                        peek::react.run_if(drill_is(Tag::Peek)),
                        strafe::react.run_if(drill_is(Tag::Strafe)),
                        burst::react.run_if(drill_is(Tag::Burst)),
                        (timed::react, timed::tick).chain().run_if(drill_is(Tag::Timed)),
                        longrange::react.run_if(drill_is(Tag::Long)),
                        tick_clock,
                    )
                        .in_set(Frame::React),
                    place_impacts.in_set(Frame::Feedback),
                    pause_on_focus_loss,
                )
                    .run_if(in_state(AppState::InDrill)),
            )
            .add_systems(
                FixedUpdate,
                (
                    sim::snapshot,
                    (
                        recoil::decay,
                        peek::step.run_if(drill_is(Tag::Peek)),
                        strafe::step.run_if(drill_is(Tag::Strafe)),
                        longrange::step.run_if(drill_is(Tag::Long)),
                    ),
                )
                    .chain()
                    .run_if(in_state(AppState::InDrill)),
            )
            .add_systems(Update, (fade_impacts, escape));
    }
}

fn spawn_arena(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let wall = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(0x2A, 0x2F, 0x38),
        perceptual_roughness: 0.95,
        ..default()
    });
    let floor = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(0x1C, 0x20, 0x27),
        perceptual_roughness: 1.0,
        ..default()
    });
    let stripe = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(0x3A, 0x41, 0x4D),
        perceptual_roughness: 0.9,
        ..default()
    });

    let room = RoomMaterials { wall, floor, stripe };
    spawn_room(&mut commands, &mut meshes, &room, BACK_WALL_Z);
    commands.insert_resource(room);

    commands.spawn((
        DirectionalLight { illuminance: 6_000.0, shadow_maps_enabled: false, ..default() },
        Transform::from_xyz(4.0, 10.0, 6.0).looking_at(Vec3::new(0.0, 0.0, -10.0), Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight { brightness: 600.0, ..default() });

    let impact_mesh = meshes.add(Sphere::new(0.025).mesh().ico(1).expect("ico subdivisions in range"));
    let impact_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.05, 0.05, 0.06),
        unlit: true,
        ..default()
    });
    let entities = (0..IMPACT_POOL)
        .map(|_| {
            commands
                .spawn((
                    Impact { age: IMPACT_LIFE, size: 1.0 },
                    Mesh3d(impact_mesh.clone()),
                    MeshMaterial3d(impact_material.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id()
        })
        .collect();
    commands.insert_resource(ImpactPool { entities, next: 0 });
    commands.insert_resource(ArenaAssets {
        sphere_material: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(0xF0, 0x5A, 0x60),
            emissive: LinearRgba::rgb(1.4, 0.25, 0.3),
            perceptual_roughness: 0.6,
            ..default()
        }),
        wall_material: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(0x46, 0x4E, 0x5B),
            perceptual_roughness: 0.9,
            ..default()
        }),
    });
}

#[derive(Resource)]
struct RoomMaterials {
    wall: Handle<StandardMaterial>,
    floor: Handle<StandardMaterial>,
    stripe: Handle<StandardMaterial>,
}

/// Part of the room shell; rebuilt when a drill needs a different length.
#[derive(Component)]
struct RoomPart {
    back_wall_z: f32,
}

/// Room: 24 m wide, 6 m tall, from 7 m behind the player to the back wall.
fn spawn_room(commands: &mut Commands, meshes: &mut Assets<Mesh>, m: &RoomMaterials, back_wall_z: f32) {
    let depth = 7.0 - back_wall_z;
    let mid_z = (7.0 + back_wall_z) * 0.5;
    let mut solid = |size: Vec3, mat: &Handle<StandardMaterial>, pos: Vec3| {
        commands.spawn((
            RoomPart { back_wall_z },
            Mesh3d(meshes.add(Cuboid::from_size(size))),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(pos),
            Blocker { half: size * 0.5 },
        ));
    };
    solid(Vec3::new(24.0, 0.2, depth), &m.floor, Vec3::new(0.0, -0.1, mid_z));
    solid(Vec3::new(24.0, 0.2, depth), &m.wall, Vec3::new(0.0, 6.1, mid_z));
    solid(Vec3::new(24.0, 6.0, 0.2), &m.wall, Vec3::new(0.0, 3.0, back_wall_z - 0.1));
    solid(Vec3::new(24.0, 6.0, 0.2), &m.wall, Vec3::new(0.0, 3.0, 7.1));
    solid(Vec3::new(0.2, 6.0, depth), &m.wall, Vec3::new(-12.1, 3.0, mid_z));
    solid(Vec3::new(0.2, 6.0, depth), &m.wall, Vec3::new(12.1, 3.0, mid_z));
    // Head-height line on the back wall: a constant reminder of crosshair placement.
    commands.spawn((
        RoomPart { back_wall_z },
        Mesh3d(meshes.add(Cuboid::new(24.0, 0.04, 0.02))),
        MeshMaterial3d(m.stripe.clone()),
        Transform::from_xyz(0.0, 1.68, back_wall_z + 0.01),
    ));
}

#[allow(clippy::too_many_arguments)]
fn start_run(
    mut commands: Commands,
    library: Res<DrillLibrary>,
    room: Res<RoomMaterials>,
    parts: Query<(Entity, &RoomPart)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ads: ResMut<crate::camera::Ads>,
    existing: Query<Entity, With<DrillEntity>>,
    mut player: ResMut<PlayerMotion>,
    mut recoil: ResMut<recoil::Recoil>,
    mut hud: ResMut<DrillHud>,
    mut spread: ResMut<crate::crosshair::CrosshairSpread>,
) {
    for e in &existing {
        commands.entity(e).despawn();
    }
    let def = library.drills[library.selected.min(library.drills.len().saturating_sub(1))].clone();
    let want = def.back_wall_z.unwrap_or(BACK_WALL_Z);
    if parts.iter().next().is_some_and(|(_, p)| p.back_wall_z != want) {
        for (e, _) in &parts {
            commands.entity(e).despawn();
        }
        spawn_room(&mut commands, &mut meshes, &room, want);
    }
    *ads = default();
    commands.insert_resource(DrillClock {
        countdown: Timer::from_seconds(3.0, TimerMode::Once),
        remaining: def.duration_s,
        elapsed: 0.0,
        last_kill_at: 0.0,
    });
    commands.insert_resource(ActiveDrill(def));
    *player = PlayerMotion::default();
    *recoil = recoil::Recoil::default();
    *hud = DrillHud::default();
    *spread = default();
}

fn clear_drill(mut commands: Commands, q: Query<Entity, With<DrillEntity>>) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

fn countdown(time: Res<Time>, mut clock: ResMut<DrillClock>, mut next: ResMut<NextState<AppState>>) {
    if clock.countdown.tick(time.delta()).is_finished() {
        debug!("drill live");
        next.set(AppState::InDrill);
    }
}

fn tick_clock(
    time: Res<Time>,
    mut clock: ResMut<DrillClock>,
    mut next: ResMut<NextState<AppState>>,
    mut done: MessageWriter<DrillCompleted>,
) {
    clock.elapsed += time.delta_secs();
    clock.remaining -= time.delta_secs();
    if clock.remaining <= 0.0 {
        clock.remaining = 0.0;
        done.write(DrillCompleted);
        next.set(AppState::PostRun);
    }
}

fn resolve_shots(
    mut shots: MessageReader<ShotFired>,
    targets: Query<(Entity, &Transform, &Hitbox, &Target)>,
    blockers: Query<(&Transform, &Blocker)>,
    mut hits: MessageWriter<TargetHit>,
    mut misses: MessageWriter<TargetMissed>,
) {
    for shot in shots.read() {
        let wall = blockers
            .iter()
            .filter_map(|(tf, b)| hitbox::ray_aabb(shot.origin, shot.dir, tf.translation, b.half))
            .min_by(f32::total_cmp);
        let mut best: Option<(f32, Entity, Zone, Vec3)> = None;
        let mut nearest: Option<(f32, Vec3)> = None;
        for (e, tf, hb, target) in &targets {
            if !target.active {
                continue;
            }
            let p = tf.translation;
            let (hit, aim_point) = match *hb {
                Hitbox::Sphere { radius } => (hitbox::ray_sphere(shot.origin, shot.dir, p, radius).map(|t| (t, Zone::Head)), p),
                Hitbox::Humanoid { crouch } => (bot::ray_humanoid(shot.origin, shot.dir, p, crouch), p + bot::shape(crouch).head),
            };
            if let Some((t, zone)) = hit
                && wall.is_none_or(|w| t < w)
                && best.is_none_or(|(bt, _, _, _)| t < bt)
            {
                best = Some((t, e, zone, aim_point));
            }
            let angle = shot.dir.angle_between((aim_point - shot.origin).normalize_or_zero());
            if nearest.is_none_or(|(a, _)| angle < a) {
                nearest = Some((angle, aim_point));
            }
        }
        match best {
            Some((t, target, zone, head)) => {
                hits.write(TargetHit {
                    target,
                    point: shot.origin + shot.dir * t,
                    zone,
                    offset_deg: aim_error_deg(shot.dir, head - shot.origin),
                    range_m: head.distance(shot.origin),
                });
            }
            None => {
                let (offset_deg, range_m) =
                    nearest.map_or((Vec2::ZERO, 0.0), |(_, c)| (aim_error_deg(shot.dir, c - shot.origin), c.distance(shot.origin)));
                misses.write(TargetMissed { offset_deg, range_m, impact: wall.map(|t| shot.origin + shot.dir * t) });
            }
        }
    }
}

fn apply_damage(
    mut hits: MessageReader<TargetHit>,
    mut targets: Query<(&mut Target, Option<&mut Health>)>,
    mut clock: ResMut<DrillClock>,
    drill: Res<ActiveDrill>,
    mut kills: MessageWriter<TargetKilled>,
) {
    for hit in hits.read() {
        let Ok((mut target, health)) = targets.get_mut(hit.target) else { continue };
        if !target.active {
            continue;
        }
        let lethal = match health {
            None => true,
            Some(mut h) => {
                h.hp -= match hit.zone {
                    Zone::Head => drill.0.damage.head,
                    Zone::Body => drill.0.damage.body,
                };
                h.hp <= 0.0
            }
        };
        if lethal {
            let since = target.ready_at.max(clock.last_kill_at);
            let reaction_ms = (clock.elapsed - since).max(0.0) * 1000.0;
            clock.last_kill_at = clock.elapsed;
            target.active = false;
            kills.write(TargetKilled { target: hit.target, zone: hit.zone, reaction_ms });
        }
    }
}

/// Where the shot went relative to the target, in yaw/pitch degrees
/// (+x = shot right of target, +y = shot above).
pub fn aim_error_deg(shot_dir: Vec3, to_target: Vec3) -> Vec2 {
    let yaw = |d: Vec3| (-d.x).atan2(-d.z);
    let pitch = |d: Vec3| d.y.atan2(d.x.hypot(d.z));
    let mut dyaw = yaw(to_target) - yaw(shot_dir);
    dyaw = (dyaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    Vec2::new(dyaw.to_degrees(), (pitch(shot_dir) - pitch(to_target)).to_degrees())
}

fn place_impacts(
    mut misses: MessageReader<TargetMissed>,
    mut pool: ResMut<ImpactPool>,
    mut q: Query<(&mut Impact, &mut Transform, &mut Visibility)>,
    cam: Single<&GlobalTransform, With<PlayerCamera>>,
) {
    for miss in misses.read() {
        let Some(p) = miss.impact else { continue };
        let e = pool.entities[pool.next];
        pool.next = (pool.next + 1) % pool.entities.len();
        if let Ok((mut imp, mut tf, mut vis)) = q.get_mut(e) {
            // Pull slightly toward the camera so the mark sits on the wall surface.
            tf.translation = p + (cam.translation() - p).normalize_or_zero() * 0.02;
            // Same on-screen size as at 12 m, so marks stay visible down a long lane.
            imp.size = (cam.translation().distance(p) / 12.0).max(1.0);
            tf.scale = Vec3::splat(imp.size);
            imp.age = 0.0;
            *vis = Visibility::Inherited;
        }
    }
}

fn fade_impacts(time: Res<Time>, mut q: Query<(&mut Impact, &mut Transform, &mut Visibility)>) {
    for (mut imp, mut tf, mut vis) in &mut q {
        if imp.age >= IMPACT_LIFE {
            continue;
        }
        imp.age += time.delta_secs();
        if imp.age >= IMPACT_LIFE {
            *vis = Visibility::Hidden;
        } else {
            tf.scale = Vec3::splat(imp.size * (1.0 - (imp.age / IMPACT_LIFE).powi(3)));
        }
    }
}

fn pause_on_focus_loss(window: Single<&Window, With<PrimaryWindow>>, mut next: ResMut<NextState<AppState>>) {
    if !window.focused {
        next.set(AppState::Paused);
    }
}

/// Esc pauses, R restarts. Menus own their own keys.
fn escape(keys: Res<ButtonInput<KeyCode>>, state: Res<State<AppState>>, mut next: ResMut<NextState<AppState>>) {
    match state.get() {
        AppState::InDrill if keys.just_pressed(KeyCode::Escape) => next.set(AppState::Paused),
        AppState::InDrill | AppState::Countdown if keys.just_pressed(KeyCode::KeyR) => next.set(AppState::Countdown),
        AppState::Countdown if keys.just_pressed(KeyCode::Escape) => next.set(AppState::MainMenu),
        _ => {}
    }
}

/// Random value in an inclusive range given as a tuple; tolerates lo == hi.
pub fn rand_in((lo, hi): (f32, f32)) -> f32 {
    if hi > lo { rand::random_range(lo..=hi) } else { lo }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aim_error_signs() {
        let to_target = Vec3::new(0.0, 0.0, -10.0);
        // Shot to the right and above the target.
        let shot = Vec3::new(0.5, 0.3, -10.0).normalize();
        let e = aim_error_deg(shot, to_target);
        assert!(e.x > 0.0 && e.y > 0.0, "{e:?}");
        assert!((e.x - 0.5f32.atan2(10.0).to_degrees()).abs() < 1e-3);
    }
}
