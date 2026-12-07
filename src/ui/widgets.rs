//! Styled widgets on top of Bevy's headless `ui_widgets`, and the binding
//! between controls and settings / crosshair values.

use bevy::{
    input_focus::InputFocus,
    picking::hover::Hovered,
    prelude::*,
    text::{EditableText, TextEdit},
    ui::Pressed,
    ui_widgets::{Activate, Button as WidgetButton, Slider, SliderRange, SliderThumb, SliderValue, TextInput, ValueChange},
};

use super::{FontKind, Fonts, theme};
use crate::{
    camera::fov::cm_per_360,
    crosshair::code::{self, PRESET_COLORS, Profile},
    settings::{ActiveCrosshair, Settings},
};

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Sidebar navigation entry.
    Nav,
    /// Filled accent button (main action).
    Primary,
    /// Outlined button.
    Secondary,
    /// Drill card.
    Card,
    /// Settings tab.
    Tab,
    /// One option of an on/off or multi-choice control.
    Segment,
    /// Color swatch.
    Swatch,
}

#[derive(Component, Debug)]
pub struct UiButton {
    pub kind: Kind,
    pub selected: bool,
}

/// Text inside a button that follows its state.
#[derive(Component)]
pub struct ButtonLabel;

/// Accent bar of a nav entry or underline of a tab.
#[derive(Component)]
pub struct ButtonBar;

pub fn button_base(kind: Kind) -> impl Bundle {
    (UiButton { kind, selected: false }, WidgetButton, Hovered::default())
}

/// Sidebar entry: accent bar + big condensed caps.
pub fn nav(fonts: &Fonts, label: &str) -> impl Bundle {
    (
        button_base(Kind::Nav),
        Node { align_items: AlignItems::Center, column_gap: px(14), padding: UiRect::axes(px(0), px(6)), ..default() },
        BackgroundColor(Color::NONE),
        children![
            (ButtonBar, Node { width: px(4), height: px(30), ..default() }, BackgroundColor(Color::NONE)),
            (ButtonLabel, fonts.text(label.to_uppercase(), FontKind::Display, 38.0, theme::MUTED)),
        ],
    )
}

pub fn primary(fonts: &Fonts, label: &str) -> impl Bundle {
    (
        button_base(Kind::Primary),
        Node { padding: UiRect::axes(px(34), px(12)), justify_content: JustifyContent::Center, min_width: px(200), ..default() },
        BackgroundColor(theme::ACCENT),
        children![(ButtonLabel, fonts.text(label.to_uppercase(), FontKind::Heading, 24.0, theme::TEXT))],
    )
}

pub fn secondary(fonts: &Fonts, label: &str) -> impl Bundle {
    (
        button_base(Kind::Secondary),
        Node {
            padding: UiRect::axes(px(26), px(10)),
            justify_content: JustifyContent::Center,
            min_width: px(160),
            border: UiRect::all(px(1)),
            ..default()
        },
        BackgroundColor(Color::NONE),
        BorderColor::all(theme::LINE),
        children![(ButtonLabel, fonts.text(label.to_uppercase(), FontKind::Heading, 20.0, theme::TEXT))],
    )
}

pub fn tab(fonts: &Fonts, label: &str) -> impl Bundle {
    (
        button_base(Kind::Tab),
        Node { flex_direction: FlexDirection::Column, row_gap: px(6), padding: UiRect::axes(px(2), px(4)), ..default() },
        BackgroundColor(Color::NONE),
        children![
            (ButtonLabel, fonts.text(label.to_uppercase(), FontKind::Heading, 24.0, theme::MUTED)),
            (ButtonBar, Node { height: px(3), ..default() }, BackgroundColor(Color::NONE)),
        ],
    )
}

type ButtonParts<'a> = (&'a UiButton, &'a Hovered, Has<Pressed>, &'a mut BackgroundColor, Option<&'a mut BorderColor>, Option<&'a Children>);

fn style(
    mut buttons: Query<ButtonParts>,
    mut labels: Query<&mut TextColor, With<ButtonLabel>>,
    mut bars: Query<&mut BackgroundColor, (With<ButtonBar>, Without<UiButton>)>,
) {
    for (b, hovered, pressed, mut bg, border, children) in &mut buttons {
        let (hover, sel) = (hovered.get(), b.selected);
        let (fill, edge, text, bar) = match b.kind {
            Kind::Nav => (
                if sel { Color::srgba(1.0, 1.0, 1.0, 0.06) } else if hover { Color::srgba(1.0, 1.0, 1.0, 0.03) } else { Color::NONE },
                None,
                if sel || hover { theme::TEXT } else { theme::MUTED },
                if sel || hover { theme::ACCENT } else { Color::NONE },
            ),
            Kind::Primary => (
                if pressed { theme::ACCENT_PRESS } else if hover { theme::ACCENT_HOVER } else { theme::ACCENT },
                None,
                theme::TEXT,
                Color::NONE,
            ),
            Kind::Secondary => (
                if pressed { Color::srgba(1.0, 1.0, 1.0, 0.12) } else if hover { Color::srgba(1.0, 1.0, 1.0, 0.06) } else { Color::NONE },
                Some(if hover { theme::TEXT } else { theme::LINE }),
                theme::TEXT,
                Color::NONE,
            ),
            Kind::Card => (
                if hover { theme::PANEL_HOVER } else { theme::PANEL },
                Some(if hover || sel { theme::ACCENT } else { theme::LINE }),
                theme::TEXT,
                Color::NONE,
            ),
            Kind::Tab => (Color::NONE, None, if sel || hover { theme::TEXT } else { theme::MUTED }, if sel { theme::ACCENT } else { Color::NONE }),
            Kind::Segment => (
                if sel { theme::TEXT } else if hover { Color::srgba(1.0, 1.0, 1.0, 0.14) } else { Color::srgba(1.0, 1.0, 1.0, 0.06) },
                None,
                if sel { theme::INK } else { theme::TEXT },
                Color::NONE,
            ),
            Kind::Swatch => (bg.0, Some(if sel { theme::TEXT } else if hover { theme::MUTED } else { Color::NONE }), theme::TEXT, Color::NONE),
        };
        if bg.0 != fill {
            bg.0 = fill;
        }
        if let (Some(mut border), Some(edge)) = (border, edge)
            && border.top != edge
        {
            border.set_all(edge);
        }
        for child in children.into_iter().flatten() {
            if let Ok(mut c) = labels.get_mut(*child)
                && c.0 != text
            {
                c.0 = text;
            }
            if let Ok(mut c) = bars.get_mut(*child)
                && c.0 != bar
            {
                c.0 = bar;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Bindings
// ---------------------------------------------------------------------------

/// Which crosshair line set: 0 inner, 1 outer.
pub type LineSet = usize;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Xh {
    Color,
    Outlines,
    OutlineOpacity,
    OutlineThickness,
    Dot,
    DotThickness,
    DotOpacity,
    Lines(LineSet),
    Length(LineSet),
    Thickness(LineSet),
    Offset(LineSet),
    Opacity(LineSet),
    FiringError(LineSet),
    MovementError(LineSet),
}

/// A value a control edits. Booleans are 0 / 1.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Bind {
    Sensitivity,
    Dpi,
    Volume,
    ShowFps,
    Fullscreen,
    Crosshair(Xh),
}

impl Bind {
    /// Slider range, keyboard step, and how the value is shown.
    pub fn range(self) -> (f32, f32, f32) {
        match self {
            Bind::Sensitivity => (0.05, 2.0, 0.001),
            Bind::Dpi => (100.0, 6400.0, 50.0),
            Bind::Volume => (0.0, 1.0, 0.01),
            Bind::Crosshair(Xh::OutlineOpacity | Xh::DotOpacity | Xh::Opacity(_)) => (0.0, 1.0, 0.01),
            Bind::Crosshair(Xh::OutlineThickness | Xh::DotThickness) => (1.0, 6.0, 1.0),
            Bind::Crosshair(Xh::Length(_) | Xh::Offset(_)) => (0.0, 20.0, 1.0),
            Bind::Crosshair(Xh::Thickness(_)) => (0.0, 10.0, 1.0),
            _ => (0.0, 1.0, 1.0),
        }
    }

    pub fn format(self, v: f32) -> String {
        match self {
            Bind::Sensitivity => format!("{v:.3}"),
            Bind::Dpi => format!("{v:.0}"),
            Bind::Volume => format!("{:.0}%", v * 100.0),
            Bind::Crosshair(Xh::OutlineOpacity | Xh::DotOpacity | Xh::Opacity(_)) => format!("{v:.2}"),
            _ => format!("{v:.0}"),
        }
    }

    fn snap(self, v: f32) -> f32 {
        let (lo, hi, step) = self.range();
        ((v / step).round() * step).clamp(lo, hi)
    }

    pub fn read(self, s: &Settings, p: &Profile) -> f32 {
        let b = |x: bool| x as u8 as f32;
        let line = |i: LineSet| if i == 0 { &p.inner } else { &p.outer };
        match self {
            Bind::Sensitivity => s.sensitivity,
            Bind::Dpi => s.dpi,
            Bind::Volume => s.volume,
            Bind::ShowFps => b(s.show_fps),
            Bind::Fullscreen => b(s.fullscreen),
            Bind::Crosshair(x) => match x {
                Xh::Color => p.color as f32,
                Xh::Outlines => b(p.outlines),
                Xh::OutlineOpacity => p.outline_opacity,
                Xh::OutlineThickness => p.outline_thickness as f32,
                Xh::Dot => b(p.center_dot),
                Xh::DotThickness => p.dot_thickness as f32,
                Xh::DotOpacity => p.dot_opacity,
                Xh::Lines(i) => b(line(i).enabled),
                Xh::Length(i) => line(i).length as f32,
                Xh::Thickness(i) => line(i).thickness as f32,
                Xh::Offset(i) => line(i).offset as f32,
                Xh::Opacity(i) => line(i).opacity,
                Xh::FiringError(i) => b(line(i).firing_error),
                Xh::MovementError(i) => b(line(i).movement_error),
            },
        }
    }

    pub fn write(self, v: f32, s: &mut Settings, crosshair: &ActiveCrosshair) {
        let v = self.snap(v);
        let on = v >= 0.5;
        match self {
            Bind::Sensitivity => s.sensitivity = v,
            Bind::Dpi => s.dpi = v,
            Bind::Volume => s.volume = v,
            Bind::ShowFps => s.show_fps = on,
            Bind::Fullscreen => s.fullscreen = on,
            Bind::Crosshair(x) => {
                let mut c = crosshair.code.clone();
                let p = &mut c.primary;
                let n = v.round() as u8;
                let line = line_mut;
                match x {
                    Xh::Color => p.color = n.min(7),
                    Xh::Outlines => p.outlines = on,
                    Xh::OutlineOpacity => p.outline_opacity = v,
                    Xh::OutlineThickness => p.outline_thickness = n,
                    Xh::Dot => p.center_dot = on,
                    Xh::DotThickness => p.dot_thickness = n,
                    Xh::DotOpacity => p.dot_opacity = v,
                    Xh::Lines(i) => line(p, i).enabled = on,
                    Xh::Length(i) => {
                        let l = line(p, i);
                        l.length = n;
                        l.vertical_length = None;
                    }
                    Xh::Thickness(i) => line(p, i).thickness = n,
                    Xh::Offset(i) => line(p, i).offset = n,
                    Xh::Opacity(i) => line(p, i).opacity = v,
                    Xh::FiringError(i) => line(p, i).firing_error = on,
                    Xh::MovementError(i) => line(p, i).movement_error = on,
                }
                s.crosshair = code::to_code(&c);
            }
        }
    }
}

fn line_mut(p: &mut Profile, i: LineSet) -> &mut code::Lines {
    if i == 0 { &mut p.inner } else { &mut p.outer }
}

/// One choice of a segmented control or a swatch.
#[derive(Component, Clone, Copy)]
pub struct Choice {
    pub bind: Bind,
    pub value: f32,
}

/// Text that shows a bound value.
#[derive(Component)]
pub struct ValueText(pub Bind);

/// Fill bar of a slider track.
#[derive(Component)]
struct SliderFill;

/// Live cm/360 readout.
#[derive(Component)]
pub struct Cm360Text;

/// Numeric text box bound to a value (applied on Enter or when focus leaves).
#[derive(Component)]
pub struct NumberBox(pub Bind);

pub fn slider(bind: Bind) -> impl Bundle {
    let (lo, hi, _) = bind.range();
    (
        bind,
        Slider::default(),
        SliderValue(lo),
        SliderRange::new(lo, hi),
        Hovered::default(),
        Node { width: px(260), height: px(18), justify_content: JustifyContent::Center, flex_direction: FlexDirection::Column, ..default() },
        children![
            (Node { height: px(4), width: percent(100), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.14))),
            (
                SliderFill,
                Node { position_type: PositionType::Absolute, height: px(4), width: percent(0), top: px(7), ..default() },
                BackgroundColor(theme::ACCENT),
            ),
            (
                Node { position_type: PositionType::Absolute, left: px(0), right: px(12), top: px(0), bottom: px(0), ..default() },
                children![(
                    SliderThumb,
                    Node { position_type: PositionType::Absolute, width: px(12), height: px(18), left: percent(0), ..default() },
                    BackgroundColor(theme::TEXT),
                )],
            ),
        ],
    )
}

pub fn value_text(fonts: &Fonts, bind: Bind) -> impl Bundle {
    (
        ValueText(bind),
        Node { width: px(64), justify_content: JustifyContent::FlexEnd, ..default() },
        fonts.text("", FontKind::BodyMedium, 18.0, theme::TEXT),
    )
}

pub fn number_box(fonts: &Fonts, bind: Bind, width: f32) -> impl Bundle {
    (
        NumberBox(bind),
        TextInput,
        number_editable(""),
        TextLayout::no_wrap(),
        fonts.font(FontKind::BodyMedium, 18.0),
        TextColor(theme::TEXT),
        Node { width: px(width), padding: UiRect::axes(px(10), px(5)), border: UiRect::all(px(1)), ..default() },
        BorderColor::all(theme::LINE),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)),
    )
}

fn number_editable(text: &str) -> EditableText {
    EditableText { visible_width: Some(8.0), allow_newlines: false, max_characters: Some(8), ..EditableText::new(text) }
}

/// Replaces a text box's contents through its edit queue. Swapping the whole
/// `EditableText` component instead leaves the box blank until it is touched.
pub fn set_text(ed: &mut EditableText, text: &str) {
    ed.clear();
    ed.queue_edit(TextEdit::Insert(text.into()));
    ed.queue_edit(TextEdit::TextStart(false));
}

pub fn segment(fonts: &Fonts, bind: Bind, value: f32, label: &str) -> impl Bundle {
    (
        button_base(Kind::Segment),
        Choice { bind, value },
        Node { padding: UiRect::axes(px(18), px(6)), min_width: px(72), justify_content: JustifyContent::Center, ..default() },
        BackgroundColor(Color::NONE),
        children![(ButtonLabel, fonts.text(label.to_uppercase(), FontKind::Heading, 18.0, theme::TEXT))],
    )
}

/// On / Off pair for a boolean.
pub fn on_off(parent: &mut ChildSpawnerCommands, fonts: &Fonts, bind: Bind) {
    parent.spawn(Node { column_gap: px(2), ..default() }).with_children(|p| {
        p.spawn(segment(fonts, bind, 1.0, "On"));
        p.spawn(segment(fonts, bind, 0.0, "Off"));
    });
}

pub fn swatch(index: u8) -> impl Bundle {
    let [r, g, b] = PRESET_COLORS[index as usize];
    (
        button_base(Kind::Swatch),
        Choice { bind: Bind::Crosshair(Xh::Color), value: index as f32 },
        Node { width: px(30), height: px(30), border: UiRect::all(px(2)), ..default() },
        BackgroundColor(Color::srgb_u8(r, g, b)),
        BorderColor::all(Color::NONE),
    )
}

// ---------------------------------------------------------------------------
// Systems
// ---------------------------------------------------------------------------

/// Container that scrolls vertically with the mouse wheel while hovered.
#[derive(Component)]
#[require(Hovered, ScrollPosition)]
pub struct Scroll;

pub fn scroll_area() -> impl Bundle {
    (Scroll, Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, min_height: px(0), overflow: Overflow::scroll_y(), ..default() })
}

fn scroll(wheel: Res<bevy::input::mouse::AccumulatedMouseScroll>, mut q: Query<(&Hovered, &mut ScrollPosition, &ComputedNode), With<Scroll>>) {
    if wheel.delta.y == 0.0 {
        return;
    }
    let step = match wheel.unit {
        bevy::input::mouse::MouseScrollUnit::Line => 60.0,
        bevy::input::mouse::MouseScrollUnit::Pixel => 1.0,
    };
    for (hovered, mut pos, node) in &mut q {
        if hovered.get() {
            let max = (node.content_size().y - node.size().y).max(0.0) * node.inverse_scale_factor();
            pos.y = (pos.y - wheel.delta.y * step).clamp(0.0, max);
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_observer(on_slider_change)
        .add_observer(on_choice)
        .add_systems(Update, (style, commit_number_boxes, scroll))
        .add_systems(PostUpdate, sync);
}

fn on_slider_change(
    change: On<ValueChange<f32>>,
    binds: Query<&Bind>,
    mut settings: ResMut<Settings>,
    crosshair: Res<ActiveCrosshair>,
) {
    if let Ok(bind) = binds.get(change.source) {
        bind.write(change.value, &mut settings, &crosshair);
    }
}

fn on_choice(activate: On<Activate>, choices: Query<&Choice>, mut settings: ResMut<Settings>, crosshair: Res<ActiveCrosshair>) {
    if let Ok(c) = choices.get(activate.entity) {
        c.bind.write(c.value, &mut settings, &crosshair);
    }
}

fn commit_number_boxes(
    keys: Res<ButtonInput<KeyCode>>,
    mut focus: ResMut<InputFocus>,
    mut last_focus: Local<Option<Entity>>,
    boxes: Query<(Entity, &NumberBox, &EditableText)>,
    mut settings: ResMut<Settings>,
    crosshair: Res<ActiveCrosshair>,
) {
    let now = focus.get();
    let commit = |e: Entity, settings: &mut Settings| {
        if let Ok((_, nb, text)) = boxes.get(e)
            && let Ok(v) = text.value().to_string().trim().parse::<f32>()
        {
            nb.0.write(v, settings, &crosshair);
        }
    };
    if let Some(e) = now
        && keys.just_pressed(KeyCode::Enter)
        && boxes.contains(e)
    {
        commit(e, &mut settings);
        focus.clear();
    }
    if *last_focus != now
        && let Some(prev) = *last_focus
    {
        commit(prev, &mut settings);
    }
    *last_focus = focus.get();
}

/// Pushes the current values into every bound control.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync(
    settings: Res<Settings>,
    crosshair: Res<ActiveCrosshair>,
    focus: Res<InputFocus>,
    mut commands: Commands,
    sliders: Query<(Entity, &Bind, &SliderValue, &SliderRange), With<Slider>>,
    descendants: Query<&Children>,
    mut fills: Query<&mut Node, (With<SliderFill>, Without<SliderThumb>)>,
    mut thumbs: Query<&mut Node, (With<SliderThumb>, Without<SliderFill>)>,
    mut choices: Query<(&Choice, &mut UiButton)>,
    mut values: Query<(&ValueText, &mut Text), Without<Cm360Text>>,
    mut cm360: Query<&mut Text, With<Cm360Text>>,
    mut boxes: Query<(Entity, Ref<NumberBox>, &mut EditableText)>,
    added: Query<(), Or<(Added<Bind>, Added<Choice>, Added<ValueText>, Added<NumberBox>, Added<Cm360Text>)>>,
) {
    if !settings.is_changed() && !crosshair.is_changed() && added.is_empty() {
        return;
    }
    let p = &crosshair.code.primary;
    for (e, bind, value, range) in &sliders {
        let v = bind.read(&settings, p);
        if value.0 != v {
            commands.entity(e).insert(SliderValue(v));
        }
        let at = percent(range.thumb_position(v) * 100.0);
        for child in descendants.iter_descendants(e) {
            if let Ok(mut n) = fills.get_mut(child) {
                n.width = at;
            }
            if let Ok(mut n) = thumbs.get_mut(child) {
                n.left = at;
            }
        }
    }
    for (choice, mut b) in &mut choices {
        let sel = (choice.bind.read(&settings, p) - choice.value).abs() < 0.5;
        if b.selected != sel {
            b.selected = sel;
        }
    }
    for (vt, mut text) in &mut values {
        let s = vt.0.format(vt.0.read(&settings, p));
        if text.0 != s {
            text.0 = s;
        }
    }
    for mut text in &mut cm360 {
        text.0 = format!("{:.1} cm / 360°", cm_per_360(settings.sensitivity, settings.dpi));
    }
    for (e, nb, mut editable) in &mut boxes {
        if focus.get() == Some(e) {
            continue;
        }
        let s = nb.0.format(nb.0.read(&settings, p));
        if nb.is_added() {
            // Not laid out yet: the edit queue would scroll against a zero-width box.
            *editable = number_editable(&s);
        } else if editable.value().to_string() != s {
            set_text(&mut editable, &s);
        }
    }
}
