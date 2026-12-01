pub mod rating;

use bevy::prelude::*;

use crate::{
    drill::{ActiveDrill, DrillClock, sim::PlayerMotion},
    state::{AppState, Frame, ShotFired, TargetExpired, TargetHit, TargetKilled, TargetMissed},
};

#[derive(Debug, Clone, Copy)]
pub struct ShotRecord {
    pub timestamp_sec: f32,
    /// Reaction for the kill this shot made; 0 otherwise.
    pub reaction_ms: f32,
    pub hit: bool,
    pub offset_deg: Vec2,
    pub player_speed_mps: f32,
}

#[derive(Resource, Debug)]
pub struct RunStats {
    pub shots: u32,
    pub hits: u32,
    pub headshots: u32,
    pub kills: u32,
    /// Bots that left alive (lost duels).
    pub expired: u32,
    /// Consecutive hits without a miss.
    pub streak: u32,
    pub best_streak: u32,
    /// Consecutive kills without a miss or a lost duel (drives kill sounds).
    pub kill_streak: u32,
    reaction_sum_ms: f32,
    /// Pre-sized for a full run so recording never reallocates mid-drill.
    pub records: Vec<ShotRecord>,
}

impl Default for RunStats {
    fn default() -> Self {
        Self {
            shots: 0,
            hits: 0,
            headshots: 0,
            kills: 0,
            expired: 0,
            streak: 0,
            best_streak: 0,
            kill_streak: 0,
            reaction_sum_ms: 0.0,
            records: Vec::with_capacity(2048),
        }
    }
}

impl RunStats {
    pub fn accuracy(&self) -> f32 {
        self.hits as f32 / self.shots.max(1) as f32
    }

    pub fn avg_reaction_ms(&self) -> f32 {
        if self.kills == 0 { 0.0 } else { self.reaction_sum_ms / self.kills as f32 }
    }

    pub fn rating(&self, expected_kills: f32, reaction_ref_ms: f32) -> f32 {
        rating::rating(self.kills, self.hits, self.shots, self.avg_reaction_ms(), expected_kills, reaction_ref_ms)
    }
}

/// Result of the finished run, shown on the post-run screen.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct LastRun {
    pub kills: u32,
    pub hits: u32,
    pub headshots: u32,
    pub shots: u32,
    pub expired: u32,
    pub accuracy: f32,
    pub avg_reaction_ms: f32,
    pub best_streak: u32,
    pub rating: f32,
}

pub struct ScoringPlugin;

impl Plugin for ScoringPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RunStats>()
            .init_resource::<LastRun>()
            .add_systems(OnEnter(AppState::Countdown), reset)
            .add_systems(OnEnter(AppState::PostRun), finish)
            .add_systems(Update, record.in_set(Frame::React).run_if(in_state(AppState::InDrill)));
    }
}

fn reset(mut stats: ResMut<RunStats>) {
    let mut records = std::mem::take(&mut stats.records);
    records.clear();
    *stats = RunStats { records, ..default() };
}

#[allow(clippy::too_many_arguments)]
fn record(
    mut shots: MessageReader<ShotFired>,
    mut hits: MessageReader<TargetHit>,
    mut kills: MessageReader<TargetKilled>,
    mut misses: MessageReader<TargetMissed>,
    mut expired: MessageReader<TargetExpired>,
    clock: Res<DrillClock>,
    player: Res<PlayerMotion>,
    mut stats: ResMut<RunStats>,
) {
    let now = clock.elapsed;
    let speed = player.speed();
    stats.shots += shots.read().count() as u32;
    for hit in hits.read() {
        stats.hits += 1;
        stats.streak += 1;
        stats.best_streak = stats.best_streak.max(stats.streak);
        if hit.zone == crate::state::Zone::Head {
            stats.headshots += 1;
        }
        stats.records.push(ShotRecord { timestamp_sec: now, reaction_ms: 0.0, hit: true, offset_deg: Vec2::ZERO, player_speed_mps: speed });
    }
    for kill in kills.read() {
        stats.kills += 1;
        stats.kill_streak += 1;
        stats.reaction_sum_ms += kill.reaction_ms;
        if let Some(r) = stats.records.iter_mut().rev().find(|r| r.hit) {
            r.reaction_ms = kill.reaction_ms;
        }
    }
    for miss in misses.read() {
        stats.streak = 0;
        stats.kill_streak = 0;
        stats.records.push(ShotRecord {
            timestamp_sec: now,
            reaction_ms: 0.0,
            hit: false,
            offset_deg: miss.offset_deg,
            player_speed_mps: speed,
        });
    }
    let lost = expired.read().count() as u32;
    if lost > 0 {
        stats.expired += lost;
        stats.kill_streak = 0;
    }
}

pub fn finish(stats: Res<RunStats>, drill: Res<ActiveDrill>, mut last: ResMut<LastRun>) {
    *last = LastRun {
        kills: stats.kills,
        hits: stats.hits,
        headshots: stats.headshots,
        shots: stats.shots,
        expired: stats.expired,
        accuracy: stats.accuracy(),
        avg_reaction_ms: stats.avg_reaction_ms(),
        best_streak: stats.best_streak,
        rating: stats.rating(drill.0.expected_kills, drill.0.reaction_ref_ms),
    };
}
