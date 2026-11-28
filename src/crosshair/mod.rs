pub mod code;

use bevy::{prelude::*, window::PrimaryWindow};

use crate::{camera::fov, settings::ActiveCrosshair, state::AppState};
use code::{Lines, Profile};

/// Root of the crosshair overlay. Children are rebuilt whenever the code or
/// the window size changes; spread only moves existing nodes.
#[derive(Component)]
struct CrosshairRoot;

#[derive(Resource, Default, PartialEq)]
struct BuiltFor {
    physical: UVec2,
    scale_bits: u32,
    generation: u64,
}

/// Current inaccuracy the error lines show, in degrees. Lines with firing error
/// open by `firing_deg`, lines with movement error by `moving_deg`.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq)]
pub struct CrosshairSpread {
    pub firing_deg: f32,
    pub moving_deg: f32,
}

/// A line (or its outline) that slides outward with spread.
#[derive(Component)]
struct ArmNode {
    /// Outward direction in screen space (y down).
    dir: IVec2,
    /// Resting position in physical px.
    rest: IVec2,
    firing: bool,
    moving: bool,
}

pub struct CrosshairPlugin;

impl Plugin for CrosshairPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BuiltFor>()
            .init_resource::<CrosshairSpread>()
            .add_systems(Startup, spawn_root)
            .add_systems(PostUpdate, (rebuild, apply_spread).chain())
            .add_systems(Update, show_when_live.run_if(state_changed::<AppState>));
    }
}

fn show_when_live(state: Res<State<AppState>>, mut root: Single<&mut Visibility, With<CrosshairRoot>>) {
    let want = if state.get().is_live() { Visibility::Inherited } else { Visibility::Hidden };
    if **root != want {
        **root = want;
    }
}

fn spawn_root(mut commands: Commands) {
    commands.spawn((
        CrosshairRoot,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        GlobalZIndex(100),
        Visibility::Hidden,
        Pickable::IGNORE,
    ));
}

/// One axis-aligned rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PxRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub rect: PxRect,
    pub opacity: f32,
    /// Outward direction for line arms; `None` for the center dot.
    pub dir: Option<IVec2>,
    pub firing_error: bool,
    pub movement_error: bool,
}

/// Pieces making up the crosshair, centered on `center` (physical px).
/// Arms of even thickness straddle the center pixel boundary symmetrically.
pub fn layout(p: &Profile, center: IVec2) -> Vec<Piece> {
    let mut out = Vec::with_capacity(9);
    let (cx, cy) = (center.x, center.y);
    for l in [&p.inner, &p.outer] {
        if !l.enabled || l.opacity <= 0.0 || l.thickness == 0 {
            continue;
        }
        let t = l.thickness as i32;
        let (len, vlen, off) = (l.length as i32, l.vertical() as i32, l.offset as i32);
        let arm = |rect: PxRect, dir: IVec2, l: &Lines| Piece {
            rect,
            opacity: l.opacity,
            dir: Some(dir),
            firing_error: l.firing_error,
            movement_error: l.movement_error,
        };
        if len > 0 {
            out.push(arm(PxRect { x: cx + off, y: cy - t / 2, w: len, h: t }, IVec2::X, l));
            out.push(arm(PxRect { x: cx - off - len, y: cy - t / 2, w: len, h: t }, IVec2::NEG_X, l));
        }
        if vlen > 0 {
            out.push(arm(PxRect { x: cx - t / 2, y: cy - off - vlen, w: t, h: vlen }, IVec2::NEG_Y, l));
            out.push(arm(PxRect { x: cx - t / 2, y: cy + off, w: t, h: vlen }, IVec2::Y, l));
        }
    }
    if p.center_dot && p.dot_thickness > 0 && p.dot_opacity > 0.0 {
        let z = p.dot_thickness as i32;
        out.push(Piece {
            rect: PxRect { x: cx - z / 2, y: cy - z / 2, w: z, h: z },
            opacity: p.dot_opacity,
            dir: None,
            firing_error: false,
            movement_error: false,
        });
    }
    out
}

fn rebuild(
    mut commands: Commands,
    mut built: ResMut<BuiltFor>,
    crosshair: Res<ActiveCrosshair>,
    window: Single<&Window, With<PrimaryWindow>>,
    root: Single<Entity, With<CrosshairRoot>>,
    mut generation: Local<u64>,
) {
    if crosshair.is_changed() {
        *generation += 1;
    }
    let want = BuiltFor {
        physical: UVec2::new(window.physical_width(), window.physical_height()),
        scale_bits: window.scale_factor().to_bits(),
        generation: *generation,
    };
    if *built == want {
        return;
    }
    *built = want;

    let scale = window.scale_factor();
    let p = &crosshair.code.primary;
    let [r, g, b, a] = p.rgba();
    let base = Color::srgba_u8(r, g, b, a);
    let center = IVec2::new(window.physical_width() as i32 / 2, window.physical_height() as i32 / 2);
    // Logical px = physical / scale, so every edge lands on a whole physical pixel.
    let px = |v: i32| Val::Px(v as f32 / scale);
    let arm = |piece: &Piece, rest: IVec2| {
        piece.dir.map(|dir| ArmNode { dir, rest, firing: piece.firing_error, moving: piece.movement_error })
    };

    commands.entity(*root).despawn_related::<Children>();
    commands.entity(*root).with_children(|parent| {
        let pieces = layout(p, center);
        if p.outlines && p.outline_thickness > 0 && p.outline_opacity > 0.0 {
            let t = p.outline_thickness as i32;
            for piece in &pieces {
                let r = piece.rect;
                let mut e = parent.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(r.x - t),
                        top: px(r.y - t),
                        width: px(r.w + 2 * t),
                        height: px(r.h + 2 * t),
                        border: UiRect::all(px(t)),
                        ..default()
                    },
                    BorderColor::all(Color::srgba(0.0, 0.0, 0.0, p.outline_opacity)),
                    Pickable::IGNORE,
                ));
                if let Some(a) = arm(piece, IVec2::new(r.x - t, r.y - t)) {
                    e.insert(a);
                }
            }
        }
        for piece in &pieces {
            let r = piece.rect;
            let mut e = parent.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(r.x),
                    top: px(r.y),
                    width: px(r.w),
                    height: px(r.h),
                    ..default()
                },
                BackgroundColor(base.with_alpha(base.alpha() * piece.opacity)),
                Pickable::IGNORE,
            ));
            if let Some(a) = arm(piece, IVec2::new(r.x, r.y)) {
                e.insert(a);
            }
        }
    });
}

/// Degrees of inaccuracy → physical pixels at the screen center.
fn deg_to_px(deg: f32, window: &Window) -> i32 {
    let h = window.physical_height() as f32;
    let aspect = window.width() / window.height().max(1.0);
    let half_v = fov::vertical_fov(fov::VALORANT_HFOV_DEG, aspect) * 0.5;
    (h * 0.5 * deg.to_radians().tan() / half_v.tan()).round() as i32
}

fn apply_spread(
    spread: Res<CrosshairSpread>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut arms: Query<(&ArmNode, &mut Node)>,
    added: Query<(), Added<ArmNode>>,
) {
    if !spread.is_changed() && added.is_empty() {
        return;
    }
    let firing = deg_to_px(spread.firing_deg, &window);
    let moving = deg_to_px(spread.moving_deg, &window);
    let scale = window.scale_factor();
    for (arm, mut node) in &mut arms {
        let d = if arm.firing { firing } else { 0 } + if arm.moving { moving } else { 0 };
        let pos = arm.rest + arm.dir * d;
        let (left, top) = (Val::Px(pos.x as f32 / scale), Val::Px(pos.y as f32 / scale));
        if node.left != left || node.top != top {
            node.left = left;
            node.top = top;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symmetric_arms() {
        let c = code::parse("0;P;0t;2;0l;4;0o;2;1b;0").unwrap();
        let pieces = layout(&c.primary, IVec2::new(960, 540));
        assert_eq!(pieces.len(), 4);
        let right = pieces[0];
        let left = pieces[1];
        assert_eq!(right.rect, PxRect { x: 962, y: 539, w: 4, h: 2 });
        assert_eq!(left.rect, PxRect { x: 954, y: 539, w: 4, h: 2 });
        assert_eq!((right.dir, left.dir), (Some(IVec2::X), Some(IVec2::NEG_X)));
        // Gap on both sides of the center boundary is equal.
        assert_eq!(960 - (left.rect.x + left.rect.w), right.rect.x - 960);
        // Inner lines default to firing error on, movement error off.
        assert!(right.firing_error && !right.movement_error);
    }

    #[test]
    fn dot_only() {
        let c = code::parse("0;P;d;1;z;2;0b;0;1b;0").unwrap();
        let pieces = layout(&c.primary, IVec2::new(100, 100));
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].rect, PxRect { x: 99, y: 99, w: 2, h: 2 });
        assert_eq!(pieces[0].dir, None);
    }
}
