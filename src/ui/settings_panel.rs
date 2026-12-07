//! Settings: tabs over rows of label + control. Shared by the main menu and
//! the pause menu.

use bevy::{prelude::*, ui_widgets::Activate};

use super::{
    FontKind, Fonts, theme,
    widgets::{self, Bind, Cm360Text, UiButton},
};

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsTab {
    #[default]
    General,
    Video,
    Audio,
    Controls,
}

impl SettingsTab {
    const ALL: [SettingsTab; 4] = [SettingsTab::General, SettingsTab::Video, SettingsTab::Audio, SettingsTab::Controls];

    fn label(self) -> &'static str {
        match self {
            SettingsTab::General => "General",
            SettingsTab::Video => "Video",
            SettingsTab::Audio => "Audio",
            SettingsTab::Controls => "Controls",
        }
    }
}

#[derive(Component)]
struct TabButton(SettingsTab);

/// Container whose children are the rows of the selected tab.
#[derive(Component)]
struct SettingsContent;

pub fn plugin(app: &mut App) {
    app.init_resource::<SettingsTab>().add_systems(Update, (select_tab_buttons, rebuild_content));
}

/// Tabs and an empty content area; rows are filled in by `rebuild_content`.
pub fn spawn(parent: &mut ChildSpawnerCommands, fonts: &Fonts) {
    parent
        .spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(24), width: percent(100), max_width: px(860), ..default() })
        .with_children(|col| {
            col.spawn(Node { column_gap: px(32), border: UiRect::bottom(px(1)), ..default() })
                .insert(BorderColor::all(theme::LINE))
                .with_children(|tabs| {
                    for t in SettingsTab::ALL {
                        tabs.spawn((widgets::tab(fonts, t.label()), TabButton(t))).observe(
                            move |_: On<Activate>, mut tab: ResMut<SettingsTab>| {
                                *tab = t;
                            },
                        );
                    }
                });
            col.spawn((SettingsContent, Node { flex_direction: FlexDirection::Column, row_gap: px(2), ..default() }));
        });
}

fn select_tab_buttons(tab: Res<SettingsTab>, mut q: Query<(&TabButton, &mut UiButton)>, added: Query<(), Added<TabButton>>) {
    if !tab.is_changed() && added.is_empty() {
        return;
    }
    for (t, mut b) in &mut q {
        let sel = t.0 == *tab;
        if b.selected != sel {
            b.selected = sel;
        }
    }
}

fn rebuild_content(
    mut commands: Commands,
    tab: Res<SettingsTab>,
    fonts: Res<Fonts>,
    content: Query<Entity, With<SettingsContent>>,
    added: Query<(), Added<SettingsContent>>,
) {
    if !tab.is_changed() && added.is_empty() {
        return;
    }
    for e in &content {
        commands.entity(e).despawn_related::<Children>();
        commands.entity(e).with_children(|p| match *tab {
            SettingsTab::General => {
                row(p, &fonts, "Sensitivity", |r| {
                    r.spawn(widgets::slider(Bind::Sensitivity));
                    r.spawn(widgets::number_box(&fonts, Bind::Sensitivity, 96.0));
                });
                row(p, &fonts, "Mouse DPI", |r| {
                    r.spawn(widgets::number_box(&fonts, Bind::Dpi, 96.0));
                });
                row(p, &fonts, "Turn distance", |r| {
                    r.spawn((Cm360Text, fonts.text("", FontKind::BodyMedium, 18.0, theme::TEXT)));
                });
                note(p, &fonts, "Same number as your Valorant sensitivity: 0.07° per mouse count, no smoothing.");
                row(p, &fonts, "Field of view", |r| {
                    r.spawn(fonts.text("103° horizontal, locked", FontKind::BodyMedium, 18.0, theme::MUTED));
                });
            }
            SettingsTab::Video => {
                row(p, &fonts, "Fullscreen", |r| widgets::on_off(r, &fonts, Bind::Fullscreen));
                row(p, &fonts, "Show FPS", |r| widgets::on_off(r, &fonts, Bind::ShowFps));
                row(p, &fonts, "VSync", |r| {
                    r.spawn(fonts.text("Off, for the lowest input latency", FontKind::BodyMedium, 18.0, theme::MUTED));
                });
            }
            SettingsTab::Audio => {
                row(p, &fonts, "Master volume", |r| {
                    r.spawn(widgets::slider(Bind::Volume));
                    r.spawn(widgets::value_text(&fonts, Bind::Volume));
                });
            }
            SettingsTab::Controls => {
                for (action, key) in [
                    ("Fire", "Left mouse"),
                    ("Strafe", "A / D"),
                    ("Restart drill", "R"),
                    ("Pause", "Esc"),
                    ("Fullscreen", "F11"),
                ] {
                    row(p, &fonts, action, |r| {
                        r.spawn((
                            Node { padding: UiRect::axes(px(14), px(5)), border: UiRect::all(px(1)), min_width: px(120), justify_content: JustifyContent::Center, ..default() },
                            BorderColor::all(theme::LINE),
                            children![fonts.text(key, FontKind::Heading, 18.0, theme::TEXT)],
                        ));
                    });
                }
            }
        });
    }
}

/// Label on the left, controls on the right.
pub fn row(parent: &mut ChildSpawnerCommands, fonts: &Fonts, label: &str, controls: impl FnOnce(&mut ChildSpawnerCommands)) {
    parent
        .spawn((
            Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: UiRect::axes(px(18), px(10)),
                min_height: px(54),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.03)),
        ))
        .with_children(|r| {
            r.spawn((fonts.text(label, FontKind::BodyMedium, 19.0, theme::TEXT), TextLayout::no_wrap(), Node { margin: UiRect::right(px(24)), flex_shrink: 0.0, ..default() }));
            r.spawn(Node { align_items: AlignItems::Center, column_gap: px(14), ..default() }).with_children(controls);
        });
}

pub fn note(parent: &mut ChildSpawnerCommands, fonts: &Fonts, text: &str) {
    parent
        .spawn(Node { padding: UiRect::new(px(18), px(18), px(2), px(10)), ..default() })
        .with_child(fonts.text(text, FontKind::Body, 15.0, theme::DIM));
}
