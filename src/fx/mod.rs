//! Hit and kill audio. Kill sounds rise through a streak (kill_1..kill_5) and
//! every tenth consecutive kill plays the ace; non-lethal hits on bots tick.

use bevy::{audio::Volume, prelude::*};

use crate::{
    scoring::RunStats,
    settings::Settings,
    state::{AppState, Frame, TargetHit, TargetKilled, Zone},
};

#[derive(Resource)]
struct Sfx {
    kills: [Handle<AudioSource>; 5],
    ace: Handle<AudioSource>,
    head: Handle<AudioSource>,
    body: Handle<AudioSource>,
}

pub struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load)
            .add_systems(Update, play.in_set(Frame::Feedback).run_if(in_state(AppState::InDrill)));
    }
}

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Sfx {
        kills: std::array::from_fn(|i| assets.load(format!("sounds/kill_{}.wav", i + 1))),
        ace: assets.load("sounds/kill_ace.wav"),
        head: assets.load("sounds/hit_head.wav"),
        body: assets.load("sounds/hit_body.wav"),
    });
}

fn play(
    mut commands: Commands,
    mut hits: MessageReader<TargetHit>,
    mut kills: MessageReader<TargetKilled>,
    stats: Res<RunStats>,
    sfx: Res<Sfx>,
    settings: Res<Settings>,
) {
    let killed = kills.read().count() > 0;
    // Several hits in one frame make one sound: the kill wins, then a headshot.
    let mut zone = None;
    for hit in hits.read() {
        if zone != Some(Zone::Head) {
            zone = Some(hit.zone);
        }
    }
    if settings.volume <= 0.0 {
        return;
    }
    let handle = if killed {
        let streak = stats.kill_streak.max(1);
        if streak.is_multiple_of(10) { &sfx.ace } else { &sfx.kills[(streak.min(5) - 1) as usize] }
    } else {
        match zone {
            Some(Zone::Head) => &sfx.head,
            Some(Zone::Body) => &sfx.body,
            None => return,
        }
    };
    commands.spawn((
        AudioPlayer::new(handle.clone()),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(settings.volume)),
    ));
}
