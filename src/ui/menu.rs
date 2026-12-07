//! Main menu: sidebar navigation over the live 3D range, pages on the right.

use bevy::{input_focus::InputFocus, prelude::*, text::EditableText, ui_widgets::Activate};

use super::{
    FontKind, Fonts, crosshair_page, layer, settings_panel, theme,
    widgets::{self, Kind, UiButton},
};
use crate::{
    camera::{PlayerCamera, fov::cm_per_360},
    drill::DrillLibrary,
    settings::Settings,
    state::AppState,
};

#[derive(SubStates, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[source(AppState = AppState::MainMenu)]
pub enum MenuPage {
    #[default]
    Play,
    Crosshair,
    Settings,
}

#[derive(Component)]
struct NavTo(MenuPage);

#[derive(Component)]
struct PageContent;

#[derive(Component)]
struct SensSummary;

const DIGITS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

pub fn plugin(app: &mut App) {
    app.add_sub_state::<MenuPage>()
        .add_systems(OnEnter(AppState::MainMenu), (spawn, autostart).chain())
        .add_systems(
            Update,
            (build_page, select_nav, keys, sens_summary, drift_camera).run_if(in_state(AppState::MainMenu)),
        );
}

fn spawn(mut commands: Commands, fonts: Res<Fonts>) {
    commands.spawn(layer(AppState::MainMenu, Color::NONE)).with_children(|root| {
        // Sidebar.
        root.spawn((
            Node {
                width: px(320),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                padding: UiRect::new(px(44), px(32), px(48), px(40)),
                row_gap: px(6),
                ..default()
            },
            BackgroundColor(theme::SIDEBAR),
        ))
        .with_children(|side| {
            side.spawn(fonts.text("AIMSAIM", FontKind::Display, 64.0, theme::TEXT));
            side.spawn((Node { margin: UiRect::bottom(px(48)), ..default() }, children![fonts.text("AIM TRAINER", FontKind::Heading, 18.0, theme::ACCENT)]));
            for (page, label) in [(MenuPage::Play, "Play"), (MenuPage::Crosshair, "Crosshair"), (MenuPage::Settings, "Settings")] {
                side.spawn((widgets::nav(&fonts, label), NavTo(page))).observe(
                    move |_: On<Activate>, mut next: ResMut<NextState<MenuPage>>| {
                        next.set(page);
                    },
                );
            }
            side.spawn(Node { flex_grow: 1.0, ..default() });
            side.spawn(widgets::nav(&fonts, "Quit")).observe(|_: On<Activate>, mut exit: MessageWriter<AppExit>| {
                exit.write(AppExit::Success);
            });
            side.spawn((SensSummary, Node { margin: UiRect::top(px(20)), ..default() }, fonts.text("", FontKind::Body, 15.0, theme::DIM)));
        });
        // Page area over a soft scrim, so the range stays visible behind.
        root.spawn((
            PageContent,
            Node {
                flex_grow: 1.0,
                height: percent(100),
                flex_direction: FlexDirection::Column,
                padding: UiRect::new(px(64), px(64), px(56), px(48)),
                row_gap: px(28),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(theme::SCRIM.with_alpha(0.55)),
        ));
    });
}

#[allow(clippy::too_many_arguments)]
fn build_page(
    mut commands: Commands,
    page: Res<State<MenuPage>>,
    fonts: Res<Fonts>,
    library: Res<DrillLibrary>,
    content: Query<Entity, With<PageContent>>,
    added: Query<(), Added<PageContent>>,
) {
    if !page.is_changed() && added.is_empty() {
        return;
    }
    let Ok(root) = content.single() else { return };
    commands.entity(root).despawn_related::<Children>();
    commands.entity(root).with_children(|p| match page.get() {
        MenuPage::Play => {
            title(p, &fonts, "Drills", "Pick a drill. Each run is 60 seconds and ranks you from Iron to Radiant.");
            p.spawn(widgets::scroll_area()).with_children(|area| {
            area.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(18), row_gap: px(18), padding: UiRect::bottom(px(24)), ..default() }).with_children(|grid| {
                for (i, d) in library.drills.iter().enumerate() {
                    grid.spawn((
                        widgets::button_base(Kind::Card),
                        Node {
                            width: px(330),
                            min_height: px(178),
                            flex_direction: FlexDirection::Column,
                            padding: UiRect::all(px(20)),
                            row_gap: px(6),
                            border: UiRect::all(px(1)),
                            ..default()
                        },
                        BackgroundColor(theme::PANEL),
                        BorderColor::all(theme::LINE),
                    ))
                    .with_children(|card| {
                        card.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|top| {
                            top.spawn(fonts.text(d.category.clone(), FontKind::Heading, 16.0, theme::ACCENT));
                            top.spawn(fonts.text(format!("{}", i + 1), FontKind::Heading, 16.0, theme::DIM));
                        });
                        card.spawn(fonts.text(d.name.to_uppercase(), FontKind::Display, 32.0, theme::TEXT));
                        card.spawn(fonts.text(d.description.clone(), FontKind::Body, 15.0, theme::MUTED));
                        card.spawn(Node { flex_grow: 1.0, ..default() });
                        card.spawn(fonts.text(format!("{:.0} S", d.duration_s), FontKind::Heading, 16.0, theme::DIM));
                    })
                    .observe(move |_: On<Activate>, mut library: ResMut<DrillLibrary>, mut next: ResMut<NextState<AppState>>| {
                        library.selected = i;
                        next.set(AppState::Countdown);
                    });
                }
            });
            });
            if library.drills.is_empty() {
                p.spawn(fonts.text("No drills found in assets/drills.", FontKind::BodyMedium, 18.0, theme::ACCENT));
            }
            for e in &library.errors {
                p.spawn(fonts.text(e.clone(), FontKind::Body, 14.0, theme::ACCENT));
            }
        }
        MenuPage::Crosshair => {
            title(p, &fonts, "Crosshair", "Paste a Valorant profile code or build one. Changes apply instantly.");
            crosshair_page::spawn(p, &fonts);
        }
        MenuPage::Settings => {
            title(p, &fonts, "Settings", "Saved automatically.");
            settings_panel::spawn(p, &fonts);
        }
    });
}

pub fn title(p: &mut ChildSpawnerCommands, fonts: &Fonts, title: &str, subtitle: &str) {
    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(4), ..default() }).with_children(|t| {
        t.spawn(fonts.text(title.to_uppercase(), FontKind::Display, 56.0, theme::TEXT));
        t.spawn(fonts.text(subtitle, FontKind::Body, 17.0, theme::MUTED));
    });
}

fn select_nav(page: Res<State<MenuPage>>, mut q: Query<(&NavTo, &mut UiButton)>, added: Query<(), Added<NavTo>>) {
    if !page.is_changed() && added.is_empty() {
        return;
    }
    for (nav, mut b) in &mut q {
        let sel = nav.0 == *page.get();
        if b.selected != sel {
            b.selected = sel;
        }
    }
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut focus: ResMut<InputFocus>,
    editing: Query<(), With<EditableText>>,
    page: Res<State<MenuPage>>,
    mut next_page: ResMut<NextState<MenuPage>>,
    mut library: ResMut<DrillLibrary>,
    mut next: ResMut<NextState<AppState>>,
) {
    // While typing in a text box, keys belong to the box; Esc just leaves it.
    if focus.get().is_some_and(|e| editing.contains(e)) {
        if keys.just_pressed(KeyCode::Escape) {
            focus.clear();
        }
        return;
    }
    if keys.just_pressed(KeyCode::Escape) && *page.get() != MenuPage::Play {
        next_page.set(MenuPage::Play);
    }
    if *page.get() == MenuPage::Play
        && let Some(i) = DIGITS.iter().position(|k| keys.just_pressed(*k)).filter(|i| *i < library.drills.len())
    {
        library.selected = i;
        next.set(AppState::Countdown);
    }
}

fn sens_summary(settings: Res<Settings>, mut q: Query<&mut Text, With<SensSummary>>, added: Query<(), Added<SensSummary>>) {
    if !settings.is_changed() && added.is_empty() {
        return;
    }
    for mut t in &mut q {
        t.0 = format!(
            "SENS {:.3}  ·  {:.0} DPI  ·  {:.1} CM/360",
            settings.sensitivity,
            settings.dpi,
            cm_per_360(settings.sensitivity, settings.dpi)
        );
    }
}

/// Slow look-around behind the menu.
fn drift_camera(time: Res<Time<Real>>, mut cam: Single<&mut PlayerCamera>) {
    let t = time.elapsed_secs();
    cam.yaw = (t * 0.06).sin() * 0.35;
    cam.pitch = -0.04 + (t * 0.045).sin() * 0.03;
}

/// Debug builds only: `AIMSAIM_AUTOSTART=<n>` jumps straight into drill n once,
/// `AIMSAIM_PAGE=crosshair|settings` opens that page; for checks without clicking.
fn autostart(
    mut library: ResMut<DrillLibrary>,
    mut next: ResMut<NextState<AppState>>,
    mut next_page: ResMut<NextState<MenuPage>>,
    mut done: Local<bool>,
) {
    if !cfg!(debug_assertions) || *done {
        return;
    }
    *done = true;
    match std::env::var("AIMSAIM_PAGE").as_deref() {
        Ok("crosshair") => next_page.set(MenuPage::Crosshair),
        Ok("settings") => next_page.set(MenuPage::Settings),
        _ => {}
    }
    let Some(n) = std::env::var("AIMSAIM_AUTOSTART").ok().and_then(|v| v.parse::<usize>().ok()) else { return };
    if (1..=library.drills.len()).contains(&n) {
        library.selected = n - 1;
        next.set(AppState::Countdown);
    }
}
