//! Crosshair page: live preview, profile code import/copy, and an editor for
//! the primary crosshair.

use bevy::{
    clipboard::Clipboard,
    input_focus::InputFocus,
    prelude::*,
    text::EditableText,
    ui_widgets::{Activate, TextInput},
    window::PrimaryWindow,
};

use super::{
    FontKind, Fonts, settings_panel::row, theme,
    widgets::{self, Bind, UiButton, Xh},
};
use crate::{
    crosshair::{self, code},
    settings::{ActiveCrosshair, Settings},
};

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
enum EditorTab {
    #[default]
    General,
    Inner,
    Outer,
}

#[derive(Component)]
struct EditorTabButton(EditorTab);
#[derive(Component)]
struct EditorRows;
#[derive(Component)]
struct Preview;
#[derive(Component)]
struct CodeInput;
#[derive(Component)]
struct CodeStatus;

const PREVIEW: Vec2 = Vec2::new(440.0, 260.0);

pub fn plugin(app: &mut App) {
    app.init_resource::<EditorTab>()
        .add_systems(Update, (select_tabs, rebuild_rows, draw_preview, submit_code_on_enter))
        .add_systems(PostUpdate, sync_code);
}

pub fn spawn(parent: &mut ChildSpawnerCommands, fonts: &Fonts) {
    parent.spawn(widgets::scroll_area()).with_children(|area| {
    area.spawn(Node { column_gap: px(40), row_gap: px(28), flex_wrap: FlexWrap::Wrap, align_items: AlignItems::FlexStart, padding: UiRect::bottom(px(24)), ..default() }).with_children(|cols| {
        // Left: preview + code.
        cols.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(14), width: px(PREVIEW.x), ..default() }).with_children(|left| {
            left.spawn((
                Preview,
                Node { width: px(PREVIEW.x), height: px(PREVIEW.y), border: UiRect::all(px(1)), overflow: Overflow::clip(), ..default() },
                BackgroundColor(Color::srgb_u8(0x3A, 0x41, 0x4D)),
                BorderColor::all(theme::LINE),
            ));
            left.spawn(fonts.text("PROFILE CODE", FontKind::Heading, 16.0, theme::MUTED));
            left.spawn((
                CodeInput,
                TextInput,
                code_editable(""),
                TextLayout::no_wrap(),
                fonts.font(FontKind::Body, 16.0),
                TextColor(theme::TEXT),
                Node { width: px(PREVIEW.x), padding: UiRect::axes(px(10), px(8)), border: UiRect::all(px(1)), overflow: Overflow::clip(), ..default() },
                BorderColor::all(theme::LINE),
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)),
            ));
            // Three equal buttons that always fit the column width.
            let fit = || Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_width: px(0),
                padding: UiRect::axes(px(12), px(10)),
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1)),
                ..default()
            };
            left.spawn(Node { width: percent(100), column_gap: px(10), ..default() }).with_children(|b| {
                b.spawn(widgets::primary(fonts, "Import")).insert(fit()).observe(import);
                b.spawn(widgets::secondary(fonts, "Copy")).insert(fit()).observe(copy);
                b.spawn(widgets::secondary(fonts, "Reset")).insert(fit()).observe(reset);
            });
            left.spawn((CodeStatus, fonts.text("Paste a code (Ctrl+V) and press Import or Enter.", FontKind::Body, 15.0, theme::DIM)));
        });
        // Right: editor.
        cols.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(16), flex_grow: 1.0, min_width: px(520), max_width: px(660), ..default() }).with_children(|right| {
            right.spawn(Node { column_gap: px(28), border: UiRect::bottom(px(1)), ..default() }).insert(BorderColor::all(theme::LINE)).with_children(|tabs| {
                for (t, label) in [(EditorTab::General, "General"), (EditorTab::Inner, "Inner Lines"), (EditorTab::Outer, "Outer Lines")] {
                    tabs.spawn((widgets::tab(fonts, label), EditorTabButton(t))).observe(move |_: On<Activate>, mut tab: ResMut<EditorTab>| {
                        *tab = t;
                    });
                }
            });
            right.spawn((EditorRows, Node { flex_direction: FlexDirection::Column, row_gap: px(2), ..default() }));
        });
    });
    });
}

fn code_editable(text: &str) -> EditableText {
    EditableText { visible_width: Some(40.0), allow_newlines: false, max_characters: Some(400), ..EditableText::new(text) }
}

fn select_tabs(tab: Res<EditorTab>, mut q: Query<(&EditorTabButton, &mut UiButton)>, added: Query<(), Added<EditorTabButton>>) {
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

fn rebuild_rows(mut commands: Commands, tab: Res<EditorTab>, fonts: Res<Fonts>, rows: Query<Entity, With<EditorRows>>, added: Query<(), Added<EditorRows>>) {
    if !tab.is_changed() && added.is_empty() {
        return;
    }
    let slider_row = |p: &mut ChildSpawnerCommands, label: &str, bind: Bind| {
        row(p, &fonts, label, |r| {
            r.spawn(widgets::slider(bind));
            r.spawn(widgets::value_text(&fonts, bind));
        });
    };
    for e in &rows {
        commands.entity(e).despawn_related::<Children>();
        commands.entity(e).with_children(|p| match *tab {
            EditorTab::General => {
                row(p, &fonts, "Color", |r| {
                    for i in 0..8 {
                        r.spawn(widgets::swatch(i));
                    }
                });
                row(p, &fonts, "Outlines", |r| widgets::on_off(r, &fonts, Bind::Crosshair(Xh::Outlines)));
                slider_row(p, "Outline opacity", Bind::Crosshair(Xh::OutlineOpacity));
                slider_row(p, "Outline thickness", Bind::Crosshair(Xh::OutlineThickness));
                row(p, &fonts, "Center dot", |r| widgets::on_off(r, &fonts, Bind::Crosshair(Xh::Dot)));
                slider_row(p, "Center dot opacity", Bind::Crosshair(Xh::DotOpacity));
                slider_row(p, "Center dot thickness", Bind::Crosshair(Xh::DotThickness));
            }
            EditorTab::Inner | EditorTab::Outer => {
                let i = if *tab == EditorTab::Inner { 0 } else { 1 };
                row(p, &fonts, "Show lines", |r| widgets::on_off(r, &fonts, Bind::Crosshair(Xh::Lines(i))));
                slider_row(p, "Opacity", Bind::Crosshair(Xh::Opacity(i)));
                slider_row(p, "Length", Bind::Crosshair(Xh::Length(i)));
                slider_row(p, "Thickness", Bind::Crosshair(Xh::Thickness(i)));
                slider_row(p, "Offset", Bind::Crosshair(Xh::Offset(i)));
                row(p, &fonts, "Movement error", |r| widgets::on_off(r, &fonts, Bind::Crosshair(Xh::MovementError(i))));
                row(p, &fonts, "Firing error", |r| widgets::on_off(r, &fonts, Bind::Crosshair(Xh::FiringError(i))));
            }
        });
    }
}

/// Draws the crosshair inside the preview at true pixel size.
fn draw_preview(
    mut commands: Commands,
    crosshair: Res<ActiveCrosshair>,
    window: Single<&Window, With<PrimaryWindow>>,
    preview: Query<Entity, With<Preview>>,
    added: Query<(), Added<Preview>>,
) {
    if !crosshair.is_changed() && added.is_empty() {
        return;
    }
    let Ok(root) = preview.single() else { return };
    let scale = window.scale_factor();
    let p = &crosshair.code.primary;
    let [r, g, b, a] = p.rgba();
    let base = Color::srgba_u8(r, g, b, a);
    let center = IVec2::new((PREVIEW.x * scale) as i32 / 2, (PREVIEW.y * scale) as i32 / 2);
    let lpx = |v: i32| Val::Px(v as f32 / scale);
    commands.entity(root).despawn_related::<Children>();
    commands.entity(root).with_children(|parent| {
        let pieces = crosshair::layout(p, center);
        if p.outlines && p.outline_thickness > 0 {
            let t = p.outline_thickness as i32;
            for piece in &pieces {
                let r = piece.rect;
                parent.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: lpx(r.x - t),
                        top: lpx(r.y - t),
                        width: lpx(r.w + 2 * t),
                        height: lpx(r.h + 2 * t),
                        border: UiRect::all(lpx(t)),
                        ..default()
                    },
                    BorderColor::all(Color::srgba(0.0, 0.0, 0.0, p.outline_opacity)),
                ));
            }
        }
        for piece in &pieces {
            let r = piece.rect;
            parent.spawn((
                Node { position_type: PositionType::Absolute, left: lpx(r.x), top: lpx(r.y), width: lpx(r.w), height: lpx(r.h), ..default() },
                BackgroundColor(base.with_alpha(base.alpha() * piece.opacity)),
            ));
        }
    });
}

/// Shows the current code in the box unless the player is typing in it.
fn sync_code(
    settings: Res<Settings>,
    focus: Res<InputFocus>,
    mut input: Query<(Entity, Ref<CodeInput>, &mut EditableText)>,
    added: Query<(), Added<CodeInput>>,
) {
    if !settings.is_changed() && added.is_empty() {
        return;
    }
    for (e, marker, mut ed) in &mut input {
        if marker.is_added() {
            // Not laid out yet: the edit queue would scroll against a zero-width box.
            *ed = code_editable(&settings.crosshair);
        } else if focus.get() != Some(e) && ed.value().to_string() != settings.crosshair {
            widgets::set_text(&mut ed, &settings.crosshair);
        }
    }
}

fn apply_code(text: &str, settings: &mut Settings, status: &mut Text) {
    match code::parse(text) {
        Ok(c) => {
            settings.crosshair = code::to_code(&c);
            status.0 = "Crosshair imported.".into();
        }
        Err(e) => status.0 = format!("Not a valid crosshair code: {e}."),
    }
}

fn submit_code_on_enter(
    keys: Res<ButtonInput<KeyCode>>,
    mut focus: ResMut<InputFocus>,
    input: Query<&EditableText, With<CodeInput>>,
    mut settings: ResMut<Settings>,
    mut status: Query<&mut Text, With<CodeStatus>>,
) {
    let Some(e) = focus.get() else { return };
    if keys.just_pressed(KeyCode::Enter)
        && let Ok(ed) = input.get(e)
        && let Ok(mut st) = status.single_mut()
    {
        apply_code(ed.value().to_string().trim(), &mut settings, &mut st);
        focus.clear();
    }
}

/// Imports what is in the box; with an empty box, straight from the clipboard.
fn import(
    _: On<Activate>,
    input: Query<&EditableText, With<CodeInput>>,
    mut clipboard: ResMut<Clipboard>,
    mut settings: ResMut<Settings>,
    mut status: Query<&mut Text, With<CodeStatus>>,
) {
    let Ok(mut st) = status.single_mut() else { return };
    let typed = input.single().map(|e| e.value().to_string()).unwrap_or_default();
    let text = if typed.trim().is_empty() || typed.trim() == settings.crosshair {
        match clipboard.fetch_text().poll_result() {
            Some(Ok(t)) => t,
            _ => {
                st.0 = "Clipboard is empty or unreadable. Paste the code into the box.".into();
                return;
            }
        }
    } else {
        typed
    };
    apply_code(text.trim(), &mut settings, &mut st);
}

fn copy(_: On<Activate>, settings: Res<Settings>, mut clipboard: ResMut<Clipboard>, mut status: Query<&mut Text, With<CodeStatus>>) {
    let Ok(mut st) = status.single_mut() else { return };
    st.0 = match clipboard.set_text(settings.crosshair.clone()) {
        Ok(()) => "Code copied. Paste it into Valorant: Settings > Crosshair > Import.".into(),
        Err(e) => format!("Could not copy: {e}"),
    };
}

fn reset(_: On<Activate>, mut settings: ResMut<Settings>, mut status: Query<&mut Text, With<CodeStatus>>) {
    settings.crosshair = Settings::default().crosshair;
    if let Ok(mut st) = status.single_mut() {
        st.0 = "Crosshair reset to default.".into();
    }
}
