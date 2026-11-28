pub mod fov;

use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

use crate::{settings::Settings, state::{AppState, Frame}};

pub const EYE_HEIGHT: f32 = 1.70;
const PITCH_LIMIT: f32 = 89.0_f32.to_radians();

/// Where the player aims. The rendered view adds `ViewKick` on top.
#[derive(Component, Default)]
pub struct PlayerCamera {
    pub yaw: f32,
    pub pitch: f32,
}

impl PlayerCamera {
    pub fn aim(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }
}

/// Aim-down-sights state: `zoom` eases toward the weapon's ADS zoom while the
/// right mouse button is held (drills with a rifle only).
#[derive(Resource, Debug)]
pub struct Ads {
    pub held: bool,
    pub zoom: f32,
}

impl Default for Ads {
    fn default() -> Self {
        Self { held: false, zoom: 1.0 }
    }
}

/// Temporary view offset in degrees (+x right, +y up): recoil climb that the
/// spray drives, plus a short per-shot shake. It moves what you see, not where
/// you aim, so it disappears as the recoil resets.
#[derive(Resource, Default, Debug)]
pub struct ViewKick {
    pub recoil_deg: Vec2,
    pub shake_deg: Vec2,
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ViewKick>()
            .init_resource::<Ads>()
            .add_systems(Startup, spawn_camera)
            .add_systems(Update, (look.run_if(live).in_set(Frame::Pose), apply_view.in_set(Frame::Pose).after(look), lock_fov))
            .add_systems(OnEnter(AppState::Countdown), (grab_cursor, reset_view))
            .add_systems(OnEnter(AppState::InDrill), grab_cursor)
            .add_systems(OnEnter(AppState::MainMenu), release_cursor)
            .add_systems(OnEnter(AppState::Paused), release_cursor)
            .add_systems(OnEnter(AppState::PostRun), release_cursor);
    }
}

/// Aim only moves once the drill is running: the 3-2-1 countdown holds the view
/// still so every run starts from the same spot.
fn live(state: Res<State<AppState>>) -> bool {
    *state.get() == AppState::InDrill
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Projection::from(PerspectiveProjection {
            fov: fov::vertical_fov(fov::VALORANT_HFOV_DEG, 16.0 / 9.0),
            near: 0.02,
            ..default()
        }),
        Transform::from_xyz(0.0, EYE_HEIGHT, 0.0),
        PlayerCamera::default(),
    ));
}

/// Raw device deltas straight to angles: no smoothing, no acceleration, no
/// frame-time scaling.
fn look(
    motion: Res<AccumulatedMouseMotion>,
    settings: Res<Settings>,
    ads: Res<Ads>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut pc: Single<&mut PlayerCamera>,
) {
    let d = motion.delta;
    if d == Vec2::ZERO {
        return;
    }
    let mut sens = settings.sensitivity;
    if ads.zoom > 1.0 {
        let base = fov::vertical_fov(fov::VALORANT_HFOV_DEG, window.width() / window.height().max(1.0));
        sens *= fov::zoom_sens_scale(base, ads.zoom, 1.0);
    }
    pc.yaw -= fov::counts_to_radians(d.x, sens);
    pc.pitch = (pc.pitch - fov::counts_to_radians(d.y, sens)).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    pc.yaw = pc.yaw.rem_euclid(std::f32::consts::TAU);
}

/// Shake settles in ~40 ms.
const SHAKE_TAU: f32 = 0.04;

pub fn apply_view(time: Res<Time>, mut kick: ResMut<ViewKick>, mut cam: Single<(&mut Transform, &PlayerCamera)>) {
    if kick.shake_deg != Vec2::ZERO {
        kick.shake_deg *= (-time.delta_secs() / SHAKE_TAU).exp();
        if kick.shake_deg.length_squared() < 1e-6 {
            kick.shake_deg = Vec2::ZERO;
        }
    }
    let k = kick.recoil_deg + kick.shake_deg;
    let (transform, pc) = &mut *cam;
    let pitch = (pc.pitch + k.y.to_radians()).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    transform.rotation = Quat::from_euler(EulerRot::YXZ, pc.yaw - k.x.to_radians(), pitch, 0.0);
}

/// Keeps horizontal FOV at 103° whatever the window shape, narrowed by ADS zoom.
fn lock_fov(window: Single<&Window, With<PrimaryWindow>>, ads: Res<Ads>, mut proj: Single<&mut Projection, With<PlayerCamera>>) {
    let aspect = window.width() / window.height().max(1.0);
    if let Projection::Perspective(p) = proj.as_mut() {
        let base = fov::vertical_fov(fov::VALORANT_HFOV_DEG, aspect);
        let v = 2.0 * ((base * 0.5).tan() / ads.zoom.max(1.0)).atan();
        if (p.fov - v).abs() > 1e-6 {
            p.fov = v;
        }
    }
}

fn reset_view(mut cam: Single<(&mut Transform, &mut PlayerCamera)>, mut kick: ResMut<ViewKick>) {
    let (transform, pc) = &mut *cam;
    pc.yaw = 0.0;
    pc.pitch = 0.0;
    transform.rotation = Quat::IDENTITY;
    *kick = ViewKick::default();
}

fn grab_cursor(mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>) {
    cursor.visible = false;
    cursor.grab_mode = CursorGrabMode::Locked;
}

fn release_cursor(mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>) {
    cursor.visible = true;
    cursor.grab_mode = CursorGrabMode::None;
}
