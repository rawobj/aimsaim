use bevy::prelude::*;

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppState {
    #[default]
    MainMenu,
    Countdown,
    InDrill,
    Paused,
    PostRun,
}

impl AppState {
    /// States in which the mouse drives the camera.
    pub fn is_live(self) -> bool {
        matches!(self, AppState::Countdown | AppState::InDrill)
    }
}

/// Order of work inside one rendered frame.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum Frame {
    /// Interpolate simulated positions, apply mouse look.
    Pose,
    Fire,
    Resolve,
    Damage,
    /// Drill reactions, scoring, clock.
    React,
    /// Audio, impacts, HUD.
    Feedback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Head,
    Body,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct ShotFired {
    pub origin: Vec3,
    pub dir: Vec3,
    /// The shot was fired above the movement-accuracy threshold.
    pub moving: bool,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct TargetHit {
    pub target: Entity,
    pub point: Vec3,
    pub zone: Zone,
    /// Shot direction relative to the target's head, degrees (+x right, +y up).
    pub offset_deg: Vec2,
    /// Distance to the target's head.
    pub range_m: f32,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct TargetKilled {
    pub target: Entity,
    pub zone: Zone,
    /// From the target becoming shootable (or the previous kill) to this kill.
    pub reaction_ms: f32,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct TargetMissed {
    /// Yaw/pitch error to the nearest target in degrees (+x right, +y up).
    pub offset_deg: Vec2,
    /// Distance to that target's head (0 when there is none).
    pub range_m: f32,
    /// Where the bullet stopped, if it struck geometry.
    pub impact: Option<Vec3>,
}

/// A bot left without being killed (a lost duel).
#[derive(Message, Debug, Clone, Copy)]
pub struct TargetExpired;

#[derive(Message, Debug, Clone, Copy)]
pub struct DrillCompleted;

pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>()
            .configure_sets(
                Update,
                (Frame::Pose, Frame::Fire, Frame::Resolve, Frame::Damage, Frame::React, Frame::Feedback).chain(),
            )
            .add_message::<ShotFired>()
            .add_message::<TargetHit>()
            .add_message::<TargetKilled>()
            .add_message::<TargetMissed>()
            .add_message::<TargetExpired>()
            .add_message::<DrillCompleted>();
    }
}
