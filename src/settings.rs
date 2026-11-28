use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    crosshair::code::{self, CrosshairCode},
    storage,
};

#[derive(Resource, Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Same number as Valorant's in-game sensitivity.
    pub sensitivity: f32,
    pub dpi: f32,
    /// Valorant crosshair profile code.
    pub crosshair: String,
    pub volume: f32,
    pub show_fps: bool,
    pub fullscreen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sensitivity: 0.4,
            dpi: 800.0,
            crosshair: "0;P;c;5;h;0;0l;4;0o;2;0a;1;0f;0;1b;0".into(),
            volume: 0.6,
            show_fps: true,
            fullscreen: false,
        }
    }
}

/// Parsed crosshair, kept separate so a bad code in the file never wipes the
/// last good one.
#[derive(Resource, Debug, Clone, Default)]
pub struct ActiveCrosshair {
    pub code: CrosshairCode,
    pub error: Option<String>,
}

#[derive(Resource, Debug, Default)]
pub struct SettingsStatus {
    pub path: String,
    pub error: Option<String>,
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        let mut status = SettingsStatus::default();
        let settings = load(&mut status);
        let mut crosshair = ActiveCrosshair::default();
        apply_crosshair(&settings, &mut crosshair);
        app.insert_resource(settings)
            .insert_resource(crosshair)
            .insert_resource(status)
            .add_systems(Update, (on_change.run_if(resource_changed::<Settings>), apply_window_mode, autosave));
    }
}

pub fn load(status: &mut SettingsStatus) -> Settings {
    let path = match storage::config_file("settings.json") {
        Ok(p) => p,
        Err(e) => {
            status.error = Some(e.to_string());
            return Settings::default();
        }
    };
    status.path = path.display().to_string();
    match storage::load_json::<Settings>(&path) {
        Ok(Some(s)) => {
            status.error = None;
            s
        }
        Ok(None) => {
            let s = Settings::default();
            status.error = storage::save_json(&path, &s).err().map(|e| e.to_string());
            s
        }
        Err(e) => {
            status.error = Some(e.to_string());
            Settings::default()
        }
    }
}

pub fn save(settings: &Settings, status: &mut SettingsStatus) {
    let result = storage::config_file("settings.json").and_then(|p| storage::save_json(&p, settings));
    status.error = result.err().map(|e| e.to_string());
}

fn apply_crosshair(settings: &Settings, active: &mut ActiveCrosshair) {
    match code::parse(&settings.crosshair) {
        Ok(c) => {
            active.code = c;
            active.error = None;
        }
        Err(e) => active.error = Some(e.to_string()),
    }
}

fn on_change(settings: Res<Settings>, mut active: ResMut<ActiveCrosshair>) {
    apply_crosshair(&settings, &mut active);
}

fn apply_window_mode(settings: Res<Settings>, mut window: Single<&mut Window, With<bevy::window::PrimaryWindow>>) {
    use bevy::window::{MonitorSelection, WindowMode};
    let want = if settings.fullscreen { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
    if window.mode != want {
        window.mode = want;
    }
}

/// Saves shortly after the last change, so dragging a slider writes once.
fn autosave(
    settings: Res<Settings>,
    mut status: ResMut<SettingsStatus>,
    time: Res<Time<Real>>,
    mut pending: Local<Option<f32>>,
    mut seen_first: Local<bool>,
) {
    if settings.is_changed() {
        if *seen_first {
            *pending = Some(0.4);
        }
        *seen_first = true;
    }
    if let Some(left) = pending.as_mut() {
        *left -= time.delta_secs();
        if *left <= 0.0 {
            *pending = None;
            save(&settings, &mut status);
        }
    }
}
