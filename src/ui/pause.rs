//! In-drill pause menu: resume, restart, settings, quit.

use bevy::{input_focus::InputFocus, prelude::*, text::EditableText, ui_widgets::Activate};

use super::{FontKind, Fonts, layer, menu::title, settings_panel, theme, widgets};
use crate::{drill::ActiveDrill, state::AppState};

#[derive(SubStates, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[source(AppState = AppState::Paused)]
pub enum PausePage {
    #[default]
    Main,
    Settings,
}

pub fn plugin(app: &mut App) {
    app.add_sub_state::<PausePage>()
        .add_systems(OnEnter(PausePage::Main), spawn_main)
        .add_systems(OnEnter(PausePage::Settings), spawn_settings)
        .add_systems(Update, keys.run_if(in_state(AppState::Paused)));
}

fn spawn_main(mut commands: Commands, fonts: Res<Fonts>, drill: Option<Res<ActiveDrill>>) {
    commands.spawn(layer(PausePage::Main, theme::SCRIM)).with_children(|root| {
        root.spawn((
            Node {
                width: px(380),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::horizontal(px(48)),
                row_gap: px(6),
                ..default()
            },
            BackgroundColor(theme::SIDEBAR),
        ))
        .with_children(|side| {
            side.spawn(fonts.text("PAUSED", FontKind::Display, 64.0, theme::TEXT));
            if let Some(d) = drill {
                side.spawn((Node { margin: UiRect::bottom(px(36)), ..default() }, children![fonts.text(d.0.name.to_uppercase(), FontKind::Heading, 18.0, theme::ACCENT)]));
            }
            side.spawn(widgets::nav(&fonts, "Resume")).observe(|_: On<Activate>, mut next: ResMut<NextState<AppState>>| {
                next.set(AppState::InDrill);
            });
            side.spawn(widgets::nav(&fonts, "Restart")).observe(|_: On<Activate>, mut next: ResMut<NextState<AppState>>| {
                next.set(AppState::Countdown);
            });
            side.spawn(widgets::nav(&fonts, "Settings")).observe(|_: On<Activate>, mut next: ResMut<NextState<PausePage>>| {
                next.set(PausePage::Settings);
            });
            side.spawn(widgets::nav(&fonts, "Quit drill")).observe(|_: On<Activate>, mut next: ResMut<NextState<AppState>>| {
                next.set(AppState::MainMenu);
            });
            side.spawn((Node { margin: UiRect::top(px(36)), ..default() }, children![fonts.text("ESC  RESUME", FontKind::Heading, 16.0, theme::DIM)]));
        });
    });
}

fn spawn_settings(mut commands: Commands, fonts: Res<Fonts>) {
    commands.spawn(layer(PausePage::Settings, theme::SCRIM)).with_children(|root| {
        root.spawn(Node {
            flex_grow: 1.0,
            flex_direction: FlexDirection::Column,
            padding: UiRect::new(px(64), px(64), px(56), px(48)),
            row_gap: px(28),
            ..default()
        })
        .with_children(|p| {
            title(p, &fonts, "Settings", "Saved automatically.");
            settings_panel::spawn(p, &fonts);
            p.spawn(Node { margin: UiRect::top(px(8)), ..default() }).with_children(|b| {
                b.spawn(widgets::secondary(&fonts, "Back")).observe(|_: On<Activate>, mut next: ResMut<NextState<PausePage>>| {
                    next.set(PausePage::Main);
                });
            });
        });
    });
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut focus: ResMut<InputFocus>,
    editing: Query<(), With<EditableText>>,
    page: Res<State<PausePage>>,
    mut next_page: ResMut<NextState<PausePage>>,
    mut next: ResMut<NextState<AppState>>,
) {
    if focus.get().is_some_and(|e| editing.contains(e)) {
        if keys.just_pressed(KeyCode::Escape) {
            focus.clear();
        }
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        match page.get() {
            PausePage::Main => next.set(AppState::InDrill),
            PausePage::Settings => next_page.set(PausePage::Main),
        }
    }
}
