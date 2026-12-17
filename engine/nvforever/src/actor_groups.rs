//! Animation groups scripts play on actors: `PlayGroup` on an NPC or a creature (fnv-game
//! `anims`; docs/spec-notes/activators.md §7, idles.md §7).
//!
//! - **Which clip.** The group names a clip of the actor's own animation set, found
//!   [observed: activators.md §7.2, the sequence names of the base archives' `.kf`
//!   files by skeleton folder] as, in this order: the clip of that name of the weapon
//!   stance the actor holds (`<prefix>aim.kf`, `<prefix>equip.kf`, …); the movement clip of
//!   that name of its locomotion set (Forward, FastLeft, TurnLeft, …); else a file of the
//!   skeleton's folder: `h2h<group>.kf` (the unarmed stance: 27 of the 35 folders with
//!   an Aim clip), `specialanims\h2h<group>.kf`, `<group>.kf`,
//!   `mt<group>.kf`, `locomotion\mt<group>.kf`. A file counts only if its sequence has
//!   the group's name. SpecialIdle names no one clip (its clips are the IDLE records'
//!   `SpecialIdle_*`, picked by the idle manager), so it plays nothing here [design].
//! - **Idle** returns the actor to normal [documented: GECK wiki PlayGroup]: the group
//!   (or idle) it plays fades out and its own animation shows again.
//! - **Playing.** The clip plays in the actor's idle slot (`idles::ActorIdle`, the top
//!   blend layers) as an idle does, fading in and out by its text keys
//!   (`fnv_actor::idle_play`): a clamped clip once, a looping one until another group or
//!   idle replaces it, `PlayGroup Idle`, or the actor walks [design: the actor's own
//!   animation takes over when it moves]. Flag 0 waits for what plays in the slot (a
//!   loop leaves its loop at the end of its pass); flags 1 and 2 start at once
//!   [documented flag meanings, as for objects; flag 2 is taken as 1, design].
//! - **Movement groups walk** (NVU-F local change 25): `Forward`, `Backward`, `Left`,
//!   `Right` and their `Fast` runs, asked of an actor whose locomotion set has that clip
//!   (with root motion), do not play in the slot: what plays there fades out and the actor
//!   walks that way from its heading at that clip's pace (`fnv_game::anims::ScriptMove`,
//!   walked by `fnv_ai`, drawn by its own locomotion), restrained or not, until another
//!   group or `Idle` is asked or it is no longer drawn [hypothesis: the original moves an
//!   actor by its movement clip's root motion; rideable-creature mods move their mounts
//!   with nothing else]. Of an actor's requests taken in a frame only the last counts:
//!   a script asking `Idle` and then `Forward` in one pass walks [hypothesis: each call
//!   replaces the one before at once].
//! - **What the rules see**: a group counts as playing from the call on
//!   (`ObjectAnims::driven`) until its clip ends or is replaced, or it cannot be played
//!   (no clip, the actor not drawn); `IsAnimPlaying` answers from that. An actor's idles
//!   do not count as groups, and a group is not an idle for `IsIdlePlaying`.
//!
//! Log: `actor group: <actor> plays <group> from the <where>, once|loop, <s> s, flag <n>`,
//! and at exit `actor group summary: …`.

use crate::idles::ActorIdle;
use crate::limbs::ActorRig;
use crate::locomotion::Locomotion;
use crate::weapons::WeaponHold;
use bevy::prelude::*;
use fnv_actor::idle_play::{IdleKeys, IdlePlay};
use fnv_actor::locomotion::Move;
use fnv_game::anims::{AnimRequest, ScriptMove, Start};
use fnv_sim::FormId;
use nvf_assets::actor::{bind_clip, ActorCtx, ActorParts};
use nvf_assets::anim_play::BoundClip;
use nvf_assets::model::ModelCtx;
use nvf_play::script::ScriptState;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

/// NIF cycle type "clamp": played once [documented: nif.xml CycleType].
const CLAMP: i64 = 2;

/// The stance prefix of an actor without a weapon [observed: the unarmed `h2h` clips,
/// animation.md §3.2].
const UNARMED: &str = "h2h";

/// The files of a skeleton folder that may hold `group`'s clip, in the order tried
/// (module docs).
pub fn file_candidates(folder: &str, group: &str) -> Vec<String> {
    let g = group.to_ascii_lowercase();
    vec![
        format!("{folder}\\{UNARMED}{g}.kf"),
        format!("{folder}\\specialanims\\{UNARMED}{g}.kf"),
        format!("{folder}\\{g}.kf"),
        format!("{folder}\\mt{g}.kf"),
        format!("{folder}\\locomotion\\mt{g}.kf"),
    ]
}

/// What happened to a request, for the summary.
#[derive(Default)]
struct Stats {
    asked: u32,
    started: u32,
    already: u32,
    queued: u32,
    to_normal: u32,
    ended: u32,
    not_drawn: u32,
    no_clip: u32,
    /// NVU-F local change 25: walks started by movement groups, and requests a later one
    /// of the same actor in the same frame replaced.
    walks: u32,
    replaced: u32,
    by_group: BTreeMap<String, u32>,
    by_source: BTreeMap<&'static str, u32>,
}

#[derive(Resource, Default)]
pub struct ActorGroups {
    /// Requests for actors, handed over by `object_anims::drive`.
    pub queue: Vec<AnimRequest>,
    /// Flag-0 requests waiting for what plays in the actor's slot.
    waiting: HashMap<u32, (AnimRequest, Arc<BoundClip>)>,
    /// The group each actor was last started on, by the serial of its slot entry.
    told: HashMap<u32, (u16, u32)>,
    /// Clips found, by skeleton, stance prefix and group (`None`: none found).
    found: HashMap<(String, String, u16), Option<Found>>,
    /// The last request logged per actor (a script repeating it is not logged again).
    logged: HashMap<u32, (u16, i32)>,
    /// NVU-F local change 25: the actors a movement group walks, by the group's code.
    walking: HashMap<u32, u16>,
    stats: Stats,
}

/// NVU-F local change 25: the walk of movement group `name` for an actor whose locomotion
/// clips have the root-motion paces `pace` gives (units a second at the clip's own scale):
/// its way and gait, at the share of its gait's forward pace its own clip has. `None` for
/// another group, or a clip the actor has not or that does not move it.
pub fn script_move_of(name: &str, pace: impl Fn(Move) -> Option<f32>) -> Option<ScriptMove> {
    let (bearing, fast) = ScriptMove::of_group(name)?;
    let mv = Move::ALL.into_iter().find(|m| m.is_moving() && m.group().eq_ignore_ascii_case(name))?;
    let own = pace(mv).filter(|p| p.is_finite() && *p > MIN_PACE)?;
    let ahead = pace(if fast { Move::FastForward } else { Move::Forward }).filter(|p| p.is_finite() && *p > MIN_PACE);
    let share = ahead.map_or(1.0, |a| (own / a).clamp(MIN_SHARE, MAX_SHARE));
    Some(ScriptMove { bearing, fast, share })
}

/// A clip moving its actor slower than this (units a second) plays in place [design].
const MIN_PACE: f32 = 1.0;
/// Bounds of a walk's share of its gait's forward pace [design].
const MIN_SHARE: f32 = 0.05;
const MAX_SHARE: f32 = 8.0;

/// NVU-F local change 25: of the requests taken in a frame, each actor's last, in order.
pub fn last_per_actor(requests: Vec<AnimRequest>) -> (Vec<AnimRequest>, u32) {
    let all = requests.len();
    let mut seen = HashSet::new();
    let mut out: Vec<AnimRequest> = requests.into_iter().rev().filter(|r| seen.insert(r.on)).collect();
    out.reverse();
    let replaced = (all - out.len()) as u32;
    (out, replaced)
}

/// A clip found for a group, with where it came from.
type Found = (Arc<BoundClip>, &'static str);

/// The clip of `group` for an actor (module docs), with where it came from.
fn find_clip(
    ctx: &mut ActorCtx,
    rig: &ActorRig,
    weapon: Option<&WeaponHold>,
    lo: Option<&Locomotion>,
    group: &str,
) -> Option<Found> {
    if let Some(c) = weapon.and_then(|w| w.stance.clips.values().find(|c| c.clip.name.eq_ignore_ascii_case(group))) {
        return Some((c.clone(), "weapon stance"));
    }
    if let Some(c) = Move::ALL.iter().find(|m| m.group().eq_ignore_ascii_case(group)).and_then(|m| lo?.set.clips.get(m)) {
        return Some((c.bound.clone(), "locomotion set"));
    }
    let s = fnv_vfs::normalize(&rig.skeleton);
    let folder = s.rfind('\\').map_or("", |i| &s[..i]).to_string();
    for path in file_candidates(&folder, group) {
        if !ctx.models.data.vfs.exists(&path) {
            continue;
        }
        let Some(clip) = ctx.clip(&path).filter(|c| c.name.eq_ignore_ascii_case(group)) else { continue };
        let bound = bind_clip(&rig.skel, clip);
        if !bound.tracks.is_empty() {
            return Some((Arc::new(bound), "skeleton folder"));
        }
    }
    None
}

fn play_of(clip: &BoundClip) -> IdlePlay {
    let c = &clip.clip;
    let keys = IdleKeys::read(c.start, c.stop, &c.text_keys);
    IdlePlay::new(keys, (c.cycle_type == CLAMP).then_some(1))
}

fn describe(clip: &BoundClip, from: &str) -> String {
    let c = &clip.clip;
    format!("{} from the {from}, {}, {:.2} s", c.name, if c.cycle_type == CLAMP { "once" } else { "loop" }, c.length())
}

/// What [`drive`] reads and writes of a drawn actor.
type Drawn = (
    Entity,
    &'static ActorRig,
    Option<&'static mut ActorIdle>,
    Option<&'static Locomotion>,
    Option<&'static WeaponHold>,
);

/// Take the actors' requests and play them; tell the rules when a group ends.
#[allow(clippy::too_many_arguments)]
pub fn drive(
    mut commands: Commands,
    mut st: ResMut<ActorGroups>,
    mut script: Option<ResMut<ScriptState>>,
    parts: Option<ResMut<ActorParts>>,
    mut models: ModelCtx,
    mut actors: Query<Drawn>,
) {
    let st = &mut *st;
    let Some(rt) = script.as_deref_mut().and_then(|s| s.rt.as_mut()) else {
        st.queue.clear();
        return;
    };
    let game = &mut rt.game;
    let by_ref: HashMap<u32, Entity> = actors.iter().map(|(e, r, ..)| (r.reference, e)).collect();

    // NVU-F local change 25: a walk by a movement group ends when its actor is no longer
    // drawn; one the rules stopped (Reset3DState, SkipAnim) is forgotten.
    st.walking.retain(|a, _| game.anims.script_move(FormId(*a)).is_some());
    let gone: Vec<(u32, u16)> = st.walking.iter().filter(|(a, _)| !by_ref.contains_key(a)).map(|(a, g)| (*a, *g)).collect();
    for (actor, group) in gone {
        end_walk(st, game, actor);
        if game.anims.playing(FormId(actor)) == Some(group) {
            game.anims.set_playing(FormId(actor), None);
        }
        info!("actor group: {} stops walking by {}: the actor is not drawn", game.data.name(FormId(actor)), game.anim_group_name(group).unwrap_or_default());
    }

    // Groups that ended, were replaced, or that the actor walked out of; flag-0 requests
    // whose turn came.
    let told: Vec<(u32, (u16, u32))> = st.told.iter().map(|(a, t)| (*a, *t)).collect();
    for (actor, (group, serial)) in told {
        let slot = by_ref.get(&actor).and_then(|e| actors.get_mut(*e).ok());
        let Some((_, _, Some(mut idle), lo, _)) = slot else {
            st.told.remove(&actor);
            if game.anims.playing(FormId(actor)) == Some(group) {
                game.anims.set_playing(FormId(actor), None);
            }
            continue;
        };
        let walking = lo.is_some_and(|l| l.velocity != [0.0; 2]);
        if let Some(c) = idle.0.cur.as_mut().filter(|c| c.serial == serial && c.group == Some(group) && walking && c.play.endless()) {
            c.play.stop();
        }
        let ours = idle.0.playing().is_some_and(|c| c.serial == serial && c.group == Some(group));
        if !ours {
            st.told.remove(&actor);
            st.stats.ended += 1;
            if game.anims.playing(FormId(actor)) == Some(group) {
                game.anims.set_playing(FormId(actor), None);
            }
            debug!("actor group: {} ends {}", game.data.name(FormId(actor)), game.anim_group_name(group).unwrap_or_default());
        }
    }
    let waiting: Vec<u32> = st.waiting.keys().copied().collect();
    for actor in waiting {
        let Some(&e) = by_ref.get(&actor) else {
            if let Some((r, _)) = st.waiting.remove(&actor) {
                game.anims.set_playing(r.on, None);
            }
            continue;
        };
        let Ok((_, _, idle, ..)) = actors.get_mut(e) else { continue };
        if idle.as_ref().is_some_and(|i| i.0.playing().is_some()) {
            continue;
        }
        let Some((r, clip)) = st.waiting.remove(&actor) else { continue };
        let serial = start(&mut commands, e, idle.map(|i| i.into_inner()), r.group, clip.clone());
        st.told.insert(actor, (r.group, serial));
        st.stats.started += 1;
        info!("actor group: {} plays {}, its turn come", game.data.name(r.on), describe(&clip, "queue"));
    }

    // New requests: each actor's last of the frame (NVU-F local change 25).
    let (requests, replaced) = last_per_actor(std::mem::take(&mut st.queue));
    st.stats.replaced += replaced;
    if requests.is_empty() {
        return;
    }
    let Some(mut parts) = parts else {
        for r in requests {
            game.anims.set_playing(r.on, None);
        }
        return;
    };
    let mut ctx = ActorCtx { cache: &mut parts, models: &mut models };
    for r in requests {
        let who = game.data.name(r.on);
        let group = r.name.clone().unwrap_or_else(|| format!("code {}", r.group));
        st.stats.asked += 1;
        *st.stats.by_group.entry(group.clone()).or_default() += 1;
        let fresh = st.logged.insert(r.on.0, (r.group, r.start.flag())) != Some((r.group, r.start.flag()));
        {
            use crate::anim_probe::{add, K};
            add(K::GroupAsked, 1);
            add(K::GroupNamed, r.name.is_some() as u64);
            add(K::GroupNameBytes, group.len() as u64);
            add(K::GroupRepeats, (!fresh) as u64);
        }
        let Some(&e) = by_ref.get(&r.on.0) else {
            st.stats.not_drawn += 1;
            if fresh {
                info!("actor group: {who} plays {group} (flag {}): the actor is not drawn", r.start.flag());
            }
            end_walk(st, game, r.on.0);
            game.anims.set_playing(r.on, None);
            continue;
        };
        let Ok((_, rig, idle, lo, weapon)) = actors.get_mut(e) else { continue };
        if group.eq_ignore_ascii_case("Idle") {
            // Back to normal: what plays in the slot fades out.
            if let Some(mut i) = idle {
                if let Some(c) = i.0.cur.as_mut() {
                    c.play.stop();
                }
            }
            st.waiting.remove(&r.on.0);
            st.told.remove(&r.on.0);
            st.stats.to_normal += 1;
            let walked = end_walk(st, game, r.on.0);
            game.anims.set_playing(r.on, None);
            if fresh || walked {
                info!("actor group: {who} plays Idle (flag {}): back to its own animation{}", r.start.flag(), if walked { ", its walk stops" } else { "" });
            }
            continue;
        }
        // NVU-F local change 25: a movement group of its locomotion set walks it (module
        // notes).
        if let Some(m) = lo.and_then(|l| script_move_of(&group, |mv| l.set.info(mv).map(|c| c.speed))) {
            if let Some(mut i) = idle {
                if let Some(c) = i.0.cur.as_mut() {
                    c.play.stop();
                }
            }
            st.waiting.remove(&r.on.0);
            st.told.remove(&r.on.0);
            let was = game.anims.script_move(r.on);
            game.anims.set_script_move(r.on, Some(m));
            game.anims.set_playing(r.on, Some(r.group));
            st.walking.insert(r.on.0, r.group);
            if was == Some(m) {
                st.stats.already += 1;
            } else {
                st.stats.walks += 1;
                info!(
                    "actor group: {who} plays {group} (flag {}): walks {} its heading{} at {:.2} of its {} pace, by its own locomotion",
                    r.start.flag(),
                    way_of(m.bearing),
                    if game.extra.get(&r.on).is_some_and(|x| x.restrained) { " (restrained)" } else { "" },
                    m.share,
                    if m.fast { "running" } else { "walking" }
                );
            }
            continue;
        }
        let prefix = weapon.map_or(UNARMED.to_string(), |w| w.stance.prefix.clone());
        let key = (rig.skeleton.clone(), prefix, r.group);
        {
            use crate::anim_probe::{add, K};
            add(K::GroupKeys, 1);
            add(K::GroupKeyBytes, (key.0.len() + key.1.len()) as u64);
            add(K::GroupHits, st.found.contains_key(&key) as u64);
        }
        let found = match st.found.get(&key) {
            Some(f) => f.clone(),
            None => {
                let f = find_clip(&mut ctx, rig, weapon, lo, &group);
                st.found.insert(key, f.clone());
                f
            }
        };
        let Some((clip, from)) = found else {
            st.stats.no_clip += 1;
            if fresh {
                info!("actor group: {who} plays {group}: no clip of that name for its skeleton {}", rig.skeleton);
            }
            game.anims.set_playing(r.on, None);
            continue;
        };
        *st.stats.by_source.entry(from).or_default() += 1;
        // The loop asked for already plays (a script asking every frame until it sees it
        // play): left as it is [design, as for objects].
        let playing_it = st.told.get(&r.on.0).is_some_and(|(g, serial)| {
            *g == r.group && idle.as_ref().is_some_and(|i| i.0.playing().is_some_and(|c| c.serial == *serial && c.play.endless()))
        });
        if playing_it {
            crate::anim_probe::add(crate::anim_probe::K::GroupAlready, 1);
            st.stats.already += 1;
            continue;
        }
        let busy = idle.as_ref().is_some_and(|i| i.0.playing().is_some());
        if r.start == Start::Normal && busy {
            if let Some(mut i) = idle {
                if let Some(c) = i.0.cur.as_mut().filter(|c| c.play.endless()) {
                    c.play.leave_loop();
                }
            }
            if fresh {
                info!("actor group: {who} plays {}, flag 0: after what it plays ends", describe(&clip, from));
            }
            st.waiting.insert(r.on.0, (r, clip));
            st.stats.queued += 1;
            continue;
        }
        let serial = start(&mut commands, e, idle.map(|i| i.into_inner()), r.group, clip.clone());
        st.waiting.remove(&r.on.0);
        st.told.insert(r.on.0, (r.group, serial));
        end_walk(st, game, r.on.0);
        game.anims.set_playing(r.on, Some(r.group));
        st.stats.started += 1;
        if fresh {
            info!("actor group: {who} plays {}, flag {}", describe(&clip, from), r.start.flag());
        }
    }
}

/// Start `clip` in the actor's idle slot (made if it has none); the slot entry's serial.
fn start(commands: &mut Commands, e: Entity, idle: Option<&mut ActorIdle>, group: u16, clip: Arc<BoundClip>) -> u32 {
    let play = play_of(&clip);
    match idle {
        Some(i) => i.0.start_group(group, clip, play),
        None => {
            let mut i = ActorIdle::default();
            let serial = i.0.start_group(group, clip, play);
            commands.entity(e).insert(i);
            serial
        }
    }
}

/// NVU-F local change 25: `actor`'s walk by a movement group ends (if it walked); returns
/// whether it did.
fn end_walk(st: &mut ActorGroups, game: &mut fnv_game::Game, actor: u32) -> bool {
    let walked = st.walking.remove(&actor).is_some();
    game.anims.set_script_move(FormId(actor), None);
    walked
}

/// The way a walk goes from its heading, for the log.
fn way_of(bearing: f32) -> &'static str {
    if bearing.abs() < 0.1 {
        "ahead of"
    } else if bearing.abs() > 3.0 {
        "back from"
    } else if bearing < 0.0 {
        "left of"
    } else {
        "right of"
    }
}

/// `actor group summary: …` at exit.
pub fn report(mut exit: MessageReader<AppExit>, st: Res<ActorGroups>) {
    if exit.read().last().is_none() {
        return;
    }
    let s = &st.stats;
    let list = |m: &BTreeMap<String, u32>| if m.is_empty() { "-".to_string() } else { m.iter().map(|(g, n)| format!("{g} {n}")).collect::<Vec<_>>().join(", ") };
    let from = if s.by_source.is_empty() { "-".to_string() } else { s.by_source.iter().map(|(g, n)| format!("{g} {n}")).collect::<Vec<_>>().join(", ") };
    info!(
        "actor group summary: {} asked ({}); {} started (clips from: {from}), {} walks by movement groups, {} loops or walks already playing, {} waited for what played, {} back to normal by Idle, {} ended or replaced, {} replaced in the same frame, {} for actors not drawn, {} without a clip",
        s.asked,
        list(&s.by_group),
        s.started,
        s.walks,
        s.already,
        s.queued,
        s.to_normal,
        s.ended,
        s.replaced,
        s.not_drawn,
        s.no_clip
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(on: u32, group: u16) -> AnimRequest {
        AnimRequest { on: FormId(on), group, name: None, start: Start::Normal }
    }

    /// NVU-F local change 25: Um Mounts III asks Idle and then Forward of its mount every
    /// frame W is held: Forward counts. Each actor's last request keeps its place in the
    /// order.
    #[test]
    fn an_actors_last_request_of_a_frame_counts() {
        let (out, replaced) = last_per_actor(vec![req(1, 0), req(2, 5), req(1, 7), req(3, 9), req(2, 6)]);
        assert_eq!(out, vec![req(1, 7), req(3, 9), req(2, 6)]);
        assert_eq!(replaced, 2);
        let (out, replaced) = last_per_actor(vec![req(4, 1)]);
        assert_eq!((out, replaced), (vec![req(4, 1)], 0));
        assert_eq!(last_per_actor(Vec::new()), (Vec::new(), 0));
    }

    /// NVU-F local change 25: movement groups walk at their clip's share of the gait's
    /// forward pace; turns, Idle, clips the set has not and clips without root motion do
    /// not.
    #[test]
    fn movement_groups_walk_at_their_clips_pace() {
        use std::f32::consts::{FRAC_PI_2, PI};
        // A brahmin-like set: walk 44, run 178, back 30, sides 40; no FastBackward; a
        // FastLeft that does not move.
        let pace = |m: Move| match m {
            Move::Forward => Some(44.0),
            Move::FastForward => Some(178.0),
            Move::Backward => Some(30.0),
            Move::Left | Move::Right => Some(40.0),
            Move::FastLeft => Some(0.0),
            Move::FastRight => Some(178.0),
            _ => None,
        };
        assert_eq!(script_move_of("Forward", pace), Some(ScriptMove { bearing: 0.0, fast: false, share: 1.0 }));
        assert_eq!(script_move_of("fastforward", pace), Some(ScriptMove { bearing: 0.0, fast: true, share: 1.0 }));
        let back = script_move_of("Backward", pace).unwrap();
        assert_eq!((back.bearing, back.fast), (PI, false));
        assert!((back.share - 30.0 / 44.0).abs() < 1e-6);
        let left = script_move_of("Left", pace).unwrap();
        assert_eq!(left.bearing, -FRAC_PI_2);
        assert!((left.share - 40.0 / 44.0).abs() < 1e-6);
        assert_eq!(script_move_of("FastRight", pace), Some(ScriptMove { bearing: FRAC_PI_2, fast: true, share: 1.0 }));
        assert_eq!(script_move_of("FastBackward", pace), None);
        assert_eq!(script_move_of("FastLeft", pace), None);
        for g in ["Idle", "TurnLeft", "TurnRight", "DodgeForward", "AttackLeft"] {
            assert_eq!(script_move_of(g, pace), None, "{g}");
        }
        // No forward clip of the gait: the clip's own pace.
        let only_back = |m: Move| (m == Move::Backward).then_some(30.0);
        assert_eq!(script_move_of("Backward", only_back).map(|m| m.share), Some(1.0));
        // Bounds.
        let odd = |m: Move| match m {
            Move::Forward => Some(1000.0),
            Move::Backward => Some(2.0),
            Move::FastForward => Some(10.0),
            Move::FastBackward => Some(500.0),
            _ => None,
        };
        assert_eq!(script_move_of("Backward", odd).map(|m| m.share), Some(MIN_SHARE));
        assert_eq!(script_move_of("FastBackward", odd).map(|m| m.share), Some(MAX_SHARE));
    }

    #[test]
    fn ways_for_the_log() {
        use std::f32::consts::{FRAC_PI_2, PI};
        assert_eq!(way_of(0.0), "ahead of");
        assert_eq!(way_of(PI), "back from");
        assert_eq!(way_of(-FRAC_PI_2), "left of");
        assert_eq!(way_of(FRAC_PI_2), "right of");
    }

    #[test]
    fn files_tried_for_a_group() {
        let c = file_candidates("meshes\\creatures\\dog", "Aim");
        assert_eq!(c[0], "meshes\\creatures\\dog\\h2haim.kf");
        assert_eq!(c[1], "meshes\\creatures\\dog\\specialanims\\h2haim.kf");
        assert_eq!(c[3], "meshes\\creatures\\dog\\mtaim.kf");
    }
}
