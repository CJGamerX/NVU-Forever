//! Mines in co-op (`nvf_play::mines`, docs/spec-notes/traps.md): the host's world holds the
//! one set and runs it; a guest asks and is answered. Items of kind
//! [`nvf_coop::repl::kind::TRAP`] on the reliable stream:
//!
//! - **Guest to host.** `Skills` (the guest's Explosives and Light Step, which the host's
//!   stand-in for it has not: kept clamped, for the fuse a mine burns at and whether the
//!   stand-in sets one off); `Lay` (a mine the guest threw, at rest: the host makes it,
//!   owned by the guest's stand-in, and it reaches every player as any made reference does).
//! - **Host to guest.** `Returned` (a refused `Lay`: the mine's item is the guest's again)
//!   and `Fuse` (a mine was set off: the guest's copy blinks and ticks while it burns).
//!
//! A guest disarms a mine as in single player, with its own activation; the host takes the
//! mine away from its world too (`super::replication`, `Loose::Took` on a live mine,
//! `super::checks::disarmed`). The host checks every thrown mine against its world before
//! making it (`super::checks::lay`): in the guest's space, thrown by a guest with an actor
//! here, at most [`super::checks::MINES_KEPT`] lying. A refusal is counted and logged as any
//! other (`co-op check:`), and the mine is given back so the guest is not left without it.
//! A mine's blast is shown to the guests as any shot's is (`nvf_play::combat::blast_is_shared`),
//! and its damage on a guest's stand-in goes to that guest as a hit.
//!
//! Solo: nothing here runs without a link, and the mines' co-op flags stay off.

use super::*;
use nvf_coop::repl::{self, Trap};
use nvf_play::mines::{CoopSkills, MineLay, Mines};

/// How often a guest looks at its skills [design].
const SKILLS_EVERY: f32 = 1.0;
/// How often a guest tells the host its skills even when they have not changed (a host that
/// started again, or a guest that came back, has none) [design].
const SKILLS_AGAIN: f32 = 10.0;
/// What a guest tells the host: Explosives, Light Step.
type Told = (u8, bool);

/// A guest's own character as the host needs it for mines: Explosives, and whether Light
/// Step (or any perk that makes the chance of setting one off nothing) is on it.
fn own_skills(sim: &mut nvf_play::sim::SimState, script: &mut nvf_play::script::ScriptState) -> Option<Told> {
    use fnv_game::actor_values::EXPLOSIVES;
    let rt = script.rt.as_mut()?;
    Some(nvf_play::script::with_world(rt, sim, |rt| {
        let explosives = fnv_game::functions::actor_value_capped(&mut rt.game, FormId::PLAYER_REF, EXPLOSIVES).clamp(0.0, 255.0) as u8;
        let chance = rt.game.entry_point(FormId::PLAYER_REF, fnv_game::perks::CALCULATE_MINE_EXPLODE_CHANCE, 1.0).0;
        (explosives, chance <= 0.0)
    }))
}

/// The host's per-peer skills, as told.
type Skilled = HashMap<u8, CoopSkills>;
/// What a guest last told the host, and when.
type ToldAt = Option<(Told, f32)>;

/// The mine messages, both ways, each frame (module notes).
#[allow(clippy::too_many_arguments)]
pub(super) fn traps(
    time: Res<Time>,
    mut coop: ResMut<Coop>,
    mines: Option<ResMut<Mines>>,
    mut sim: Option<ResMut<nvf_play::sim::SimState>>,
    mut script: Option<ResMut<nvf_play::script::ScriptState>>,
    mut stats: Option<ResMut<nvf_play::combat::CombatStats>>,
    (mut told, mut skills, mut looked): (Local<ToldAt>, Local<Skilled>, Local<f32>),
) {
    let Some(mut mines) = mines else { return };
    let now = time.elapsed_secs();
    let coop = &mut *coop;
    let Some(link) = coop.link.as_ref() else {
        if let Some(st) = stats.as_deref_mut().filter(|st| st.coop_friendly_fire_off) {
            st.coop_friendly_fire_off = false;
        }
        if mines.coop_host || !mines.coop_skills.is_empty() {
            mines.coop_host = false;
            mines.coop_skills.clear();
        }
        *told = None;
        skills.clear();
        coop.repl.traps_in.clear();
        return;
    };
    let host = link.is_host();
    let heard = std::mem::take(&mut coop.repl.traps_in);
    if host {
        let m = &mut *mines;
        m.coop_host = true;
        m.friendly_fire_off = !coop.friendly_fire;
        if let Some(st) = stats.as_deref_mut() {
            st.coop_friendly_fire_off = !coop.friendly_fire;
        }
        m.lay_out.clear();
        m.fuse_in.clear();
        m.returned_in.clear();
        skills.retain(|id, _| coop.peers.contains_key(id));
        let Some(sim) = sim.as_deref() else { return };
        for (id, t, guest) in heard {
            let actor = coop.peers.get(&id).and_then(|p| p.actor);
            match t {
                Trap::Skills { explosives, light_step } => {
                    skills.insert(id, CoopSkills::clamped(explosives, light_step));
                }
                Trap::Lay { proj, cell, pos, heading } => {
                    let space = sim.world.placed.world_of(FormId(cell)).map_or(cell, |w| w.0);
                    // Those lying about and those accepted already, not yet made.
                    let lying = actor.map_or(0, |a| m.laid_by(sim, a) + m.queued_by(a));
                    // Which projectiles are mines is not known before the mines' first frame:
                    // nothing is accepted on a guess.
                    let known = m.is_mine_projectile(FormId(proj));
                    let judged = if known.is_none() { Err(checks::why::LAY_FORM) } else { checks::lay(guest.map(|g| g.space), space, known, actor.is_some(), lying) };
                    match judged {
                        Err(why) => {
                            refused_by(&mut coop.checks, id, why, now);
                            // The mine left the guest's inventory when it was thrown: back it goes.
                            if known != Some(false) {
                                if let Some(item) = nvf_play::mines::mine_item(sim, FormId(proj)) {
                                    let _ = link.send_reliable(Some(id), repl::pack_trap(&Trap::Returned { item: item.0 }));
                                }
                            }
                        }
                        Ok(()) => {
                            if let Some(a) = actor {
                                m.lay_in.push((MineLay { proj: FormId(proj), cell: (cell != 0).then_some(FormId(cell)), pos, heading }, a, id));
                            }
                        }
                    }
                }
                // A guest's lay the guard dropped on the way in (`nvf_coop::net`, the only
                // way a `Returned` comes from a guest: its own are dropped), naming the
                // mine's projectile: the mine goes back.
                Trap::Returned { item: proj } => {
                    if m.is_mine_projectile(FormId(proj)) == Some(true) {
                        if let Some(item) = nvf_play::mines::mine_item(sim, FormId(proj)) {
                            let _ = link.send_reliable(Some(id), repl::pack_trap(&Trap::Returned { item: item.0 }));
                        }
                    }
                }
                // The host's own: refused on the way in.
                Trap::Fuse { .. } => {}
            }
        }
        m.coop_skills = coop.peers.iter().filter_map(|(id, p)| Some((p.actor?, *skills.get(id)?))).collect();
        for (peer, item) in std::mem::take(&mut m.returned_out) {
            let _ = link.send_reliable(Some(peer), repl::pack_trap(&Trap::Returned { item: item.0 }));
        }
        for (mine, secs) in std::mem::take(&mut m.fuse_out) {
            let millis = (secs.max(0.0) * 1000.0).min(f32::from(u16::MAX)) as u16;
            let _ = link.send_reliable(None, repl::pack_trap(&Trap::Fuse { reference: mine.0, millis }));
        }
    } else {
        let m = &mut *mines;
        m.coop_host = false;
        m.lay_in.clear();
        m.returned_out.clear();
        m.fuse_out.clear();
        m.coop_skills.clear();
        for (_, t, _) in heard {
            match t {
                Trap::Returned { item } => m.returned_in.push(FormId(item)),
                Trap::Fuse { reference, millis } => m.fuse_in.push((FormId(reference), f32::from(millis) / 1000.0)),
                _ => {}
            }
        }
        for lay in std::mem::take(&mut m.lay_out) {
            let _ = link.send_reliable(None, repl::pack_trap(&Trap::Lay { proj: lay.proj.0, cell: lay.cell.map_or(0, |c| c.0), pos: lay.pos, heading: lay.heading }));
        }
        // Its own character, to the host: when it changes, and now and then.
        if now - *looked >= SKILLS_EVERY {
            *looked = now;
            if let (Some(sim), Some(script)) = (sim.as_deref_mut(), script.as_deref_mut()) {
                if let Some(own) = own_skills(sim, script) {
                    if told.is_none_or(|(was, at)| was != own || now - at >= SKILLS_AGAIN) {
                        let (explosives, light_step) = own;
                        let _ = link.send_reliable(None, repl::pack_trap(&Trap::Skills { explosives, light_step }));
                        *told = Some((own, now));
                    }
                }
            }
        }
    }
}
