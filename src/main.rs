mod camera;
mod crosshair;
mod drill;
mod fx;
mod scoring;
mod settings;
mod state;
mod storage;
mod ui;

use bevy::{prelude::*, window::PresentMode};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "AimsAim".into(),
                // VSync adds a frame or more of input latency.
                present_mode: PresentMode::AutoNoVsync,
                resolution: (1600, 900).into(),
                ..default()
            }),
            ..default()
        }))
        // Simulation (bots, strafing, recoil) ticks like a 128-tick server.
        .insert_resource(Time::<Fixed>::from_hz(128.0))
        .insert_resource(ClearColor(Color::srgb_u8(0x11, 0x15, 0x1C)))
        .add_plugins((
            state::StatePlugin,
            settings::SettingsPlugin,
            camera::CameraPlugin,
            crosshair::CrosshairPlugin,
            drill::DrillPlugin,
            scoring::ScoringPlugin,
            fx::FxPlugin,
            ui::UiPlugin,
        ))
        .add_systems(Update, toggle_fullscreen)
        .run();
}

fn toggle_fullscreen(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<settings::Settings>) {
    if keys.just_pressed(KeyCode::F11) {
        settings.fullscreen = !settings.fullscreen;
    }
}
