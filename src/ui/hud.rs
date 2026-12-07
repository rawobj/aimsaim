use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
};

use super::{FontKind, Fonts, layer, theme};
use crate::{
    drill::{DrillClock, DrillHud, DrillLibrary},
    scoring::RunStats,
    settings::Settings,
    state::AppState,
};

#[derive(Component)]
struct Hud;
#[derive(Component)]
struct KillsText;
#[derive(Component)]
struct TimeText;
#[derive(Component)]
struct AccText;
#[derive(Component)]
struct PromptText;
/// Red frame shown when a shot was fired too fast to be accurate.
#[derive(Component)]
struct MoveErrorFrame;
#[derive(Component)]
struct CountdownText;
#[derive(Component)]
struct FpsText;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn_fps)
        .add_systems(OnEnter(AppState::InDrill), spawn_hud)
        .add_systems(OnExit(AppState::InDrill), despawn_hud)
        .add_systems(OnEnter(AppState::Countdown), spawn_countdown)
        .add_systems(Update, update_hud.run_if(in_state(AppState::InDrill)))
        .add_systems(Update, update_countdown.run_if(in_state(AppState::Countdown)))
        .add_systems(Update, update_fps);
}

fn chip(parent: &mut ChildSpawnerCommands, fonts: &Fonts, label: &str, marker: impl Component, width: f32, big: bool) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                min_width: px(width),
                padding: UiRect::axes(px(16), px(6)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.05, 0.07, if big { 0.78 } else { 0.6 })),
        ))
        .with_children(|c| {
            c.spawn((marker, fonts.text("", FontKind::Display, if big { 40.0 } else { 30.0 }, theme::TEXT)));
            c.spawn(fonts.text(label, FontKind::Heading, 13.0, theme::MUTED));
        });
}

fn spawn_hud(mut commands: Commands, fonts: Res<Fonts>) {
    commands
        .spawn((
            Hud,
            Node {
                position_type: PositionType::Absolute,
                top: px(14),
                width: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::FlexStart,
                column_gap: px(4),
                ..default()
            },
        ))
        .with_children(|bar| {
            chip(bar, &fonts, "KILLS", KillsText, 110.0, false);
            chip(bar, &fonts, "TIME", TimeText, 130.0, true);
            chip(bar, &fonts, "ACCURACY", AccText, 110.0, false);
        });
    commands
        .spawn((
            Hud,
            Node { position_type: PositionType::Absolute, bottom: percent(26), width: percent(100), justify_content: JustifyContent::Center, ..default() },
        ))
        .with_child((PromptText, fonts.text("", FontKind::Display, 34.0, theme::OK)));
    commands.spawn((
        Hud,
        MoveErrorFrame,
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), border: UiRect::all(px(6)), ..default() },
        BorderColor::all(theme::ACCENT.with_alpha(0.85)),
        Visibility::Hidden,
    ));
}

fn despawn_hud(mut commands: Commands, q: Query<Entity, With<Hud>>) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

#[allow(clippy::type_complexity)]
fn update_hud(
    clock: Res<DrillClock>,
    stats: Res<RunStats>,
    drill_hud: Res<DrillHud>,
    mut texts: ParamSet<(
        Single<&mut Text, With<KillsText>>,
        Single<&mut Text, With<TimeText>>,
        Single<&mut Text, With<AccText>>,
        Single<&mut Text, With<PromptText>>,
    )>,
    mut frame: Single<&mut Visibility, With<MoveErrorFrame>>,
) {
    let set = |t: &mut Text, s: String| {
        if t.0 != s {
            t.0 = s;
        }
    };
    let secs = clock.remaining.ceil() as u32;
    set(&mut texts.p0(), stats.kills.to_string());
    set(&mut texts.p1(), format!("{}:{:02}", secs / 60, secs % 60));
    set(&mut texts.p2(), if stats.shots == 0 { "-".into() } else { format!("{:.0}%", stats.accuracy() * 100.0) });
    set(&mut texts.p3(), drill_hud.prompt.unwrap_or("").into());
    **frame = if clock.elapsed < drill_hud.move_error_until { Visibility::Inherited } else { Visibility::Hidden };
}

/// Reads the library: `ActiveDrill` is inserted by commands in this same transition.
fn spawn_countdown(mut commands: Commands, fonts: Res<Fonts>, library: Res<DrillLibrary>) {
    let Some(drill) = library.drills.get(library.selected) else { return };
    commands.spawn(layer(AppState::Countdown, Color::NONE)).with_children(|root| {
        root.spawn(Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(4),
            ..default()
        })
        .with_children(|c| {
            c.spawn(fonts.text(drill.name.to_uppercase(), FontKind::Heading, 24.0, theme::TEXT));
            c.spawn((CountdownText, fonts.text("3", FontKind::Display, 120.0, theme::ACCENT)));
            c.spawn(fonts.text(drill.description.clone(), FontKind::Body, 17.0, theme::MUTED));
        });
    });
}

fn update_countdown(clock: Res<DrillClock>, mut t: Single<&mut Text, With<CountdownText>>) {
    let left = clock.countdown.remaining_secs().ceil().max(1.0) as u32;
    let s = left.to_string();
    if t.0 != s {
        t.0 = s;
    }
}

fn spawn_fps(mut commands: Commands, fonts: Res<Fonts>) {
    commands.spawn((
        FpsText,
        Node { position_type: PositionType::Absolute, top: px(8), right: px(12), ..default() },
        GlobalZIndex(50),
        fonts.text("", FontKind::Heading, 15.0, theme::MUTED),
    ));
}

fn update_fps(
    diagnostics: Res<DiagnosticsStore>,
    settings: Res<Settings>,
    mut q: Single<(&mut Text, &mut Visibility), With<FpsText>>,
    mut since: Local<f32>,
    time: Res<Time<Real>>,
) {
    let (text, vis) = &mut *q;
    let want = if settings.show_fps { Visibility::Inherited } else { Visibility::Hidden };
    if **vis != want {
        **vis = want;
    }
    *since += time.delta_secs();
    if *since < 0.25 {
        return;
    }
    *since = 0.0;
    if let Some(fps) = diagnostics.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.smoothed()) {
        text.0 = format!("{fps:.0} FPS");
    }
}
