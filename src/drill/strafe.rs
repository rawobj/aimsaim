//! Counter-Strafe Duel: the player runs with A/D; a bot appears only while the
//! player is running, so every kill needs a counter-strafe before the tap.

use bevy::prelude::*;

use super::{
    ActiveDrill, DrillClock, DrillHud, Health, Target,
    bot::{self, BotAssets},
    def::{DrillKind, StrafeDef},
    rand_in,
    sim::{self, PlayerMotion, Sim},
};
use crate::state::{TargetExpired, TargetKilled};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Gap between duels.
    Cooldown,
    /// Waiting for the player to run near full speed.
    Armed,
    Live,
}

#[derive(Resource, Debug)]
pub struct StrafeState {
    bot: Entity,
    phase: Phase,
    timer: f32,
}

fn def(d: &ActiveDrill) -> &StrafeDef {
    match &d.0.kind {
        DrillKind::CounterStrafe(s) => s,
        _ => unreachable!("strafe systems run only for counter-strafe drills"),
    }
}

pub fn spawn(mut commands: Commands, drill: Res<ActiveDrill>, bots: Res<BotAssets>) {
    let def = def(&drill);
    let bot = bot::spawn(&mut commands, &bots, Vec3::new(0.0, 0.0, def.bot_z), Health { hp: def.hp, max: def.hp });
    commands.insert_resource(StrafeState { bot, phase: Phase::Cooldown, timer: rand_in(def.gap_s) });
}

#[allow(clippy::too_many_arguments)]
pub fn step(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    drill: Res<ActiveDrill>,
    clock: Res<DrillClock>,
    mut player: ResMut<PlayerMotion>,
    mut st: ResMut<StrafeState>,
    mut hud: ResMut<DrillHud>,
    mut bots: Query<(&mut Sim, &mut Target, &mut Health, &mut Visibility)>,
    mut expired: MessageWriter<TargetExpired>,
) {
    let def = def(&drill);
    let dt = time.delta_secs();
    let input = keys.pressed(KeyCode::KeyD) as i32 as f32 - keys.pressed(KeyCode::KeyA) as i32 as f32;
    sim::step_player(&mut player, input, def, dt);

    let Ok((mut sim, mut target, mut health, mut vis)) = bots.get_mut(st.bot) else { return };
    match st.phase {
        Phase::Cooldown => {
            st.timer -= dt;
            if st.timer <= 0.0 {
                st.phase = Phase::Armed;
                st.timer = 0.0;
            }
        }
        Phase::Armed => {
            st.timer = if player.speed() >= 0.7 * def.max_speed { st.timer + dt } else { 0.0 };
            if st.timer >= def.move_before_s {
                sim.teleport(Vec3::new(rand_in(def.bot_x_range), 0.0, def.bot_z));
                health.hp = health.max;
                target.active = true;
                target.ready_at = clock.elapsed;
                *vis = Visibility::Inherited;
                st.phase = Phase::Live;
                st.timer = def.bot_window_s;
            }
        }
        Phase::Live => {
            st.timer -= dt;
            if st.timer <= 0.0 {
                expired.write(TargetExpired);
                target.active = false;
                *vis = Visibility::Hidden;
                st.phase = Phase::Cooldown;
                st.timer = rand_in(def.gap_s);
            }
        }
    }
    hud.prompt = (st.phase != Phase::Live).then_some("RUN  A / D");
}

pub fn react(
    mut kills: MessageReader<TargetKilled>,
    drill: Res<ActiveDrill>,
    mut st: ResMut<StrafeState>,
    mut bots: Query<&mut Visibility>,
) {
    let def = def(&drill);
    for kill in kills.read() {
        if kill.target != st.bot {
            continue;
        }
        if let Ok(mut vis) = bots.get_mut(st.bot) {
            *vis = Visibility::Hidden;
        }
        st.phase = Phase::Cooldown;
        st.timer = rand_in(def.gap_s);
    }
}
