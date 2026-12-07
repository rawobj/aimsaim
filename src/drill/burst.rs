//! Burst Reset: a standing bot with rifle HP. Spraying misses; short bursts
//! with a recoil reset in between kill.

use bevy::prelude::*;

use super::{
    ActiveDrill, DrillClock, Health, Target,
    bot::{self, BotAssets},
    def::{BurstDef, DrillKind},
    rand_in,
    sim::Sim,
};
use crate::state::TargetKilled;

fn def(d: &ActiveDrill) -> &BurstDef {
    match &d.0.kind {
        DrillKind::BurstReset(b) => b,
        _ => unreachable!("burst systems run only for burst drills"),
    }
}

pub fn spawn(mut commands: Commands, drill: Res<ActiveDrill>, bots: Res<BotAssets>) {
    let def = def(&drill);
    let feet = Vec3::new(rand_in(def.bot_x_range), 0.0, def.bot_z);
    let bot = bot::spawn(&mut commands, &bots, feet, Health { hp: def.hp, max: def.hp });
    commands.entity(bot).insert(Visibility::Inherited);
    commands.entity(bot).insert(Target { active: true, ready_at: 0.0 });
}

pub fn react(
    mut kills: MessageReader<TargetKilled>,
    drill: Res<ActiveDrill>,
    clock: Res<DrillClock>,
    mut bots: Query<(&mut Sim, &mut Target, &mut Health)>,
) {
    let def = def(&drill);
    for kill in kills.read() {
        if let Ok((mut sim, mut target, mut health)) = bots.get_mut(kill.target) {
            sim.teleport(Vec3::new(rand_in(def.bot_x_range), 0.0, def.bot_z));
            health.hp = health.max;
            target.active = true;
            target.ready_at = clock.elapsed;
        }
    }
}
