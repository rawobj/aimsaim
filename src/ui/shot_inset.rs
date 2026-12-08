//! Shot inset for spread drills: a magnified view of the head with the last
//! shots around it, and a recoil-reset meter that turns green when the next tap
//! will be accurate.

use bevy::prelude::*;

use super::{FontKind, Fonts, theme};
use crate::{
    drill::{ActiveDrill, recoil::Recoil},
    state::{AppState, Frame, TargetHit, TargetMissed, Zone},
};

const SHOTS: usize = 8;
const SIZE: f32 = 170.0;
/// Inset scale: degrees from the head centre to the inset edge.
const HALF_DEG: f32 = 0.6;
const FADE_S: f32 = 2.5;
const HEAD_RADIUS_M: f32 = 0.11;

#[derive(Component)]
struct Inset;
#[derive(Component)]
struct HeadRing;
#[derive(Component)]
struct ShotDot(usize);
#[derive(Component)]
struct ResetFill;
#[derive(Component)]
struct ResetLabel;

#[derive(Clone, Copy, Default)]
struct Shot {
    offset_deg: Vec2,
    zone: Option<Zone>,
    age: f32,
}

#[derive(Resource, Default)]
struct Trail {
    shots: [Shot; SHOTS],
    next: usize,
    count: usize,
    head_deg: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Trail>()
        .add_systems(OnEnter(AppState::InDrill), spawn)
        .add_systems(OnExit(AppState::InDrill), despawn)
        .add_systems(Update, (record, draw).chain().in_set(Frame::Feedback).run_if(in_state(AppState::InDrill)))
        .add_systems(OnEnter(AppState::Countdown), |mut t: ResMut<Trail>| *t = Trail::default());
}

fn spawn(mut commands: Commands, fonts: Res<Fonts>, drill: Res<ActiveDrill>) {
    if !drill.0.spread {
        return;
    }
    commands
        .spawn((
            Inset,
            Node {
                position_type: PositionType::Absolute,
                right: px(24),
                bottom: px(24),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                padding: UiRect::all(px(12)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.05, 0.07, 0.72)),
        ))
        .with_children(|p| {
            p.spawn(fonts.text("LAST SHOTS", FontKind::Heading, 14.0, theme::MUTED));
            p.spawn((
                Node { width: px(SIZE), height: px(SIZE), overflow: Overflow::clip(), ..default() },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.04)),
            ))
            .with_children(|plot| {
                // Crosshairs through the head centre.
                plot.spawn((Node { position_type: PositionType::Absolute, left: px(SIZE / 2.0), width: px(1), height: percent(100), ..default() }, BackgroundColor(theme::LINE)));
                plot.spawn((Node { position_type: PositionType::Absolute, top: px(SIZE / 2.0), height: px(1), width: percent(100), ..default() }, BackgroundColor(theme::LINE)));
                plot.spawn((
                    HeadRing,
                    Node { position_type: PositionType::Absolute, border: UiRect::all(px(2)), border_radius: BorderRadius::MAX, ..default() },
                    BorderColor::all(theme::TEXT.with_alpha(0.8)),
                ));
                for i in 0..SHOTS {
                    plot.spawn((
                        ShotDot(i),
                        Node { position_type: PositionType::Absolute, width: px(6), height: px(6), border_radius: BorderRadius::MAX, ..default() },
                        BackgroundColor(Color::NONE),
                    ));
                }
            });
            p.spawn((Node { width: px(SIZE), height: px(6), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.1))))
                .with_child((ResetFill, Node { height: percent(100), width: percent(100), ..default() }, BackgroundColor(theme::OK)));
            p.spawn((ResetLabel, fonts.text("READY", FontKind::Heading, 14.0, theme::OK)));
        });
}

fn despawn(mut commands: Commands, q: Query<Entity, With<Inset>>) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

fn record(time: Res<Time>, mut hits: MessageReader<TargetHit>, mut misses: MessageReader<TargetMissed>, mut trail: ResMut<Trail>) {
    for s in trail.shots.iter_mut() {
        s.age += time.delta_secs();
    }
    let push = |trail: &mut Trail, offset_deg: Vec2, zone: Option<Zone>, range_m: f32| {
        let i = trail.next;
        trail.shots[i] = Shot { offset_deg, zone, age: 0.0 };
        trail.next = (i + 1) % SHOTS;
        trail.count = (trail.count + 1).min(SHOTS);
        if range_m > 0.0 {
            trail.head_deg = (HEAD_RADIUS_M / range_m).atan().to_degrees();
        }
    };
    for h in hits.read() {
        push(&mut trail, h.offset_deg, Some(h.zone), h.range_m);
    }
    for m in misses.read() {
        push(&mut trail, m.offset_deg, None, m.range_m);
    }
}

#[allow(clippy::type_complexity)]
fn draw(
    trail: Res<Trail>,
    recoil: Res<Recoil>,
    mut ring: Query<&mut Node, (With<HeadRing>, Without<ShotDot>, Without<ResetFill>)>,
    mut dots: Query<(&ShotDot, &mut Node, &mut BackgroundColor), (Without<HeadRing>, Without<ResetFill>)>,
    mut fill: Query<(&mut Node, &mut BackgroundColor), (With<ResetFill>, Without<HeadRing>, Without<ShotDot>)>,
    mut label: Query<(&mut Text, &mut TextColor), With<ResetLabel>>,
) {
    let px_per_deg = SIZE / 2.0 / HALF_DEG;
    let centre = SIZE / 2.0;
    if let Ok(mut n) = ring.single_mut() {
        let r = (trail.head_deg.max(0.03) * px_per_deg).max(3.0);
        n.left = px(centre - r);
        n.top = px(centre - r);
        n.width = px(2.0 * r);
        n.height = px(2.0 * r);
    }
    for (dot, mut n, mut bg) in &mut dots {
        let s = trail.shots[dot.0];
        let alive = dot.0 < trail.count && s.age < FADE_S;
        let fade = (1.0 - s.age / FADE_S).clamp(0.0, 1.0);
        let color = match s.zone {
            Some(Zone::Head) => theme::OK,
            Some(Zone::Body) => Color::srgb(0.95, 0.78, 0.30),
            None => theme::ACCENT,
        };
        bg.0 = if alive { color.with_alpha(0.25 + 0.75 * fade) } else { Color::NONE };
        // Screen y grows downward; offsets are +y up.
        let x = (centre + s.offset_deg.x * px_per_deg).clamp(0.0, SIZE) - 3.0;
        let y = (centre - s.offset_deg.y * px_per_deg).clamp(0.0, SIZE) - 3.0;
        n.left = px(x);
        n.top = px(y);
    }
    // Recoil-reset meter: full and green when the next shot is first-shot accurate.
    let ready = recoil.index < 0.05;
    let level = 1.0 - (recoil.index / 3.0).clamp(0.0, 1.0);
    if let Ok((mut n, mut bg)) = fill.single_mut() {
        n.width = percent(level * 100.0);
        bg.0 = if ready { theme::OK } else { theme::ACCENT };
    }
    if let Ok((mut t, mut c)) = label.single_mut() {
        let (s, col) = if ready { ("READY", theme::OK) } else { ("RESETTING", theme::ACCENT) };
        if t.0 != s {
            t.0 = s.into();
            c.0 = col;
        }
    }
}
