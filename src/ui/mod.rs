mod crosshair_page;
mod hud;
mod menu;
mod pause;
mod results;
mod settings_panel;
mod shot_inset;
pub mod widgets;

use bevy::{
    audio::Volume,
    diagnostic::FrameTimeDiagnosticsPlugin,
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::Activate,
};

use crate::{settings::Settings, state::AppState};

pub mod theme {
    use bevy::prelude::*;

    /// Screen dim behind menus.
    pub const SCRIM: Color = Color::srgba(0.035, 0.045, 0.06, 0.78);
    pub const SIDEBAR: Color = Color::srgba(0.045, 0.055, 0.075, 0.94);
    pub const PANEL: Color = Color::srgba(0.09, 0.105, 0.13, 0.92);
    pub const PANEL_HOVER: Color = Color::srgba(0.13, 0.15, 0.18, 0.95);
    pub const LINE: Color = Color::srgba(0.93, 0.92, 0.89, 0.14);
    pub const TEXT: Color = Color::srgb(0.93, 0.92, 0.89);
    pub const MUTED: Color = Color::srgb(0.55, 0.58, 0.63);
    pub const DIM: Color = Color::srgb(0.36, 0.39, 0.44);
    pub const ACCENT: Color = Color::srgb(0.94, 0.35, 0.38);
    pub const ACCENT_HOVER: Color = Color::srgb(1.0, 0.45, 0.47);
    pub const ACCENT_PRESS: Color = Color::srgb(0.78, 0.27, 0.30);
    pub const OK: Color = Color::srgb(0.40, 0.85, 0.62);
    pub const INK: Color = Color::srgb(0.07, 0.08, 0.10);
}

#[derive(Clone, Copy)]
pub enum FontKind {
    /// Condensed bold: titles, big numbers.
    Display,
    /// Condensed semibold: navigation, buttons, labels in caps.
    Heading,
    Body,
    BodyMedium,
}

#[derive(Resource, Clone)]
pub struct Fonts {
    display: Handle<Font>,
    heading: Handle<Font>,
    body: Handle<Font>,
    body_medium: Handle<Font>,
}

impl Fonts {
    pub fn font(&self, kind: FontKind, size: f32) -> TextFont {
        let handle = match kind {
            FontKind::Display => &self.display,
            FontKind::Heading => &self.heading,
            FontKind::Body => &self.body,
            FontKind::BodyMedium => &self.body_medium,
        };
        TextFont { font: handle.clone().into(), font_size: size.into(), ..default() }
    }

    pub fn text(&self, s: impl Into<String>, kind: FontKind, size: f32, color: Color) -> impl Bundle {
        (Text::new(s), self.font(kind, size), TextColor(color))
    }
}

#[derive(Resource)]
struct UiSounds {
    hover: Handle<AudioSource>,
    click: Handle<AudioSource>,
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        let assets = app.world().resource::<AssetServer>().clone();
        app.insert_resource(Fonts {
            display: assets.load("fonts/BarlowCondensed-Bold.ttf"),
            heading: assets.load("fonts/BarlowCondensed-SemiBold.ttf"),
            body: assets.load("fonts/Barlow-Regular.ttf"),
            body_medium: assets.load("fonts/Barlow-Medium.ttf"),
        })
        .insert_resource(UiSounds { hover: assets.load("sounds/ui_hover.wav"), click: assets.load("sounds/ui_click.wav") })
        .add_plugins(FrameTimeDiagnosticsPlugin::default())
        .add_plugins((widgets::plugin, menu::plugin, settings_panel::plugin, crosshair_page::plugin, pause::plugin, results::plugin, hud::plugin, shot_inset::plugin))
        .add_observer(click_sound)
        .add_systems(Update, hover_sound);
    }
}

fn play_ui(commands: &mut Commands, handle: &Handle<AudioSource>, settings: &Settings, gain: f32) {
    if settings.volume > 0.0 {
        commands.spawn((
            AudioPlayer::new(handle.clone()),
            PlaybackSettings::DESPAWN.with_volume(Volume::Linear(settings.volume * gain)),
        ));
    }
}

fn click_sound(_: On<Activate>, mut commands: Commands, sounds: Res<UiSounds>, settings: Res<Settings>) {
    play_ui(&mut commands, &sounds.click, &settings, 1.0);
}

fn hover_sound(
    mut commands: Commands,
    hovered: Query<&Hovered, (Changed<Hovered>, With<widgets::UiButton>)>,
    sounds: Res<UiSounds>,
    settings: Res<Settings>,
    state: Res<State<AppState>>,
) {
    if state.get().is_live() {
        return;
    }
    if hovered.iter().any(|h| h.get()) {
        play_ui(&mut commands, &sounds.hover, &settings, 1.0);
    }
}

/// Full-screen layer despawned when `state` is left.
pub fn layer<S: States>(state: S, background: Color) -> impl Bundle {
    (
        DespawnOnExit(state),
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        BackgroundColor(background),
    )
}
