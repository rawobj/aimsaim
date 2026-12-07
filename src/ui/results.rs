//! Post-run results: rank, rating, stat tiles, play again.

use bevy::{prelude::*, ui_widgets::Activate};

use super::{FontKind, Fonts, layer, theme, widgets};
use crate::{
    drill::ActiveDrill,
    scoring::{
        LastRun,
        rating::{Rank, Tier},
    },
    state::AppState,
};

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::PostRun), spawn.after(crate::scoring::finish)).add_systems(Update, keys.run_if(in_state(AppState::PostRun)));
}

fn tier_color(tier: Tier) -> Color {
    let hex = tier.color_hex();
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Original badge: a diamond outline in the tier color with one pip per division.
fn badge(parent: &mut ChildSpawnerCommands, rank: Rank) {
    let color = tier_color(rank.tier);
    parent.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(16), ..default() }).with_children(|b| {
        b.spawn((
            Node { width: px(84), height: px(84), border: UiRect::all(px(4)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
            UiTransform { rotation: Rot2::degrees(45.0), ..default() },
            BorderColor::all(color),
            BackgroundColor(color.with_alpha(0.12)),
            children![(Node { width: px(34), height: px(34), ..default() }, BackgroundColor(color))],
        ));
        let pips = if rank.tier == Tier::Radiant { 0 } else { rank.division };
        b.spawn(Node { column_gap: px(6), ..default() }).with_children(|row| {
            for i in 0..3 {
                let on = i < pips;
                row.spawn((Node { width: px(18), height: px(4), ..default() }, BackgroundColor(if on { color } else { color.with_alpha(0.18) })));
            }
        });
    });
}

fn tile(parent: &mut ChildSpawnerCommands, fonts: &Fonts, label: &str, value: String) {
    parent
        .spawn((
            Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(px(22), px(14)), min_width: px(150), row_gap: px(2), ..default() },
            BackgroundColor(theme::PANEL),
        ))
        .with_children(|t| {
            t.spawn(fonts.text(label.to_uppercase(), FontKind::Heading, 15.0, theme::MUTED));
            t.spawn(fonts.text(value, FontKind::Display, 40.0, theme::TEXT));
        });
}

fn spawn(mut commands: Commands, fonts: Res<Fonts>, last: Res<LastRun>, drill: Res<ActiveDrill>) {
    let rank = Rank::from_rating(last.rating);
    let hs = if last.hits > 0 { last.headshots as f32 / last.hits as f32 * 100.0 } else { 0.0 };
    commands.spawn(layer(AppState::PostRun, theme::SCRIM)).with_children(|root| {
        root.spawn(Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(26),
            ..default()
        })
        .with_children(|col| {
            col.spawn(fonts.text(format!("{}  ·  RESULTS", drill.0.name.to_uppercase()), FontKind::Heading, 20.0, theme::MUTED));
            badge(col, rank);
            col.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                r.spawn(fonts.text(rank.label().to_uppercase(), FontKind::Display, 72.0, tier_color(rank.tier)));
                r.spawn(fonts.text(format!("RATING {:.0}", last.rating), FontKind::Heading, 22.0, theme::TEXT));
            });
            col.spawn(Node { column_gap: px(12), flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::Center, max_width: px(1100), ..default() }).with_children(|tiles| {
                tile(tiles, &fonts, "Kills", last.kills.to_string());
                tile(tiles, &fonts, "Accuracy", format!("{:.1}%", last.accuracy * 100.0));
                tile(tiles, &fonts, "Headshots", format!("{hs:.0}%"));
                tile(tiles, &fonts, "Avg time to kill", format!("{:.0} ms", last.avg_reaction_ms));
                tile(tiles, &fonts, "Best streak", last.best_streak.to_string());
                if last.expired > 0 {
                    let label = if drill.tag() == crate::drill::Tag::Timed { "Timed out" } else { "Lost duels" };
                    tile(tiles, &fonts, label, last.expired.to_string());
                }
            });
            col.spawn(Node { column_gap: px(12), margin: UiRect::top(px(10)), ..default() }).with_children(|b| {
                b.spawn(widgets::primary(&fonts, "Play again")).observe(|_: On<Activate>, mut next: ResMut<NextState<AppState>>| {
                    next.set(AppState::Countdown);
                });
                b.spawn(widgets::secondary(&fonts, "Menu")).observe(|_: On<Activate>, mut next: ResMut<NextState<AppState>>| {
                    next.set(AppState::MainMenu);
                });
            });
            col.spawn(fonts.text("ENTER  PLAY AGAIN      ESC  MENU", FontKind::Heading, 15.0, theme::DIM));
        });
    });
}

fn keys(keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<AppState>>) {
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::KeyR) {
        next.set(AppState::Countdown);
    } else if keys.just_pressed(KeyCode::Escape) {
        next.set(AppState::MainMenu);
    }
}
