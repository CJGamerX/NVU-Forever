//! NVU-F local change 25: a rider a script keeps on a mount.
//!
//! Rideable-creature mods put the player on their mount every frame: one with `SetPos`
//! x, y and z to the mount's place and a little up, one with JIP's `SynchronizePosition`
//! to a bone of the mount's spine (`fnv_game` `nvse_jip13`). Each such move is a
//! travel of the player's (`crate::script`). Left to the player's own physics, the rider
//! fell between the moves and played the jump loop, the mount's block pushed it out
//! (`crate::blocking`), a move down dropped it through the mount to the ground (rays
//! never meet actors), and one that went past a few units (the mount running ahead, the
//! first move onto it) was a travel behind a loading screen.
//!
//! - **On a mount** [design]: a script's move of the player in the place they are in, to
//!   feet over a living actor's block ([`mount_at`]: within [`ON_MARGIN`] of it, from
//!   [`ON_LIFT`] over its bottom to [`ON_ABOVE`] over its top, within [`RIDE_REACH`] of
//!   the player) is made exactly and at once; until the next physics step after one with
//!   no such move, the player's character is held there, carried by the mount's character
//!   when it has one (the move's offset from that character's feet, kept as it walks:
//!   [`hold_on`], NVU-F local change 27), not falling, pushed or moved by the player's
//!   controls (`crate::player` `step`).
//! - **Kept at a mount's node** (NVU-F local change 26) [design]: a move that is
//!   SynchronizePosition's keeping the player at a living actor's node ([`kept_at`],
//!   `fnv_game::Game::player_synced_to`) is onto that actor, with no block test and no
//!   reach: Um Mounts III keeps its rider at a giant cazador's tail, about 60 units behind
//!   its body's block, and its first move there may come from further than [`RIDE_REACH`].
//!   The game decides that in its tick (change 27): it is asked after the scripts' frame,
//!   when its world is a stand-in without the mounts scripts made (`crate::script`
//!   `with_world`).
//! - **Off it** [design]: a move within [`OFF_GRACE`] seconds of the last onto a mount, in
//!   the same place and within [`RIDE_REACH`], is made at once onto the ground under it,
//!   with no travel: a mod's dismount puts the player beside the mount.
//!
//! [hypothesis: the original applies SetPos at once (`fnv_game` `placed_by_script`), and
//! an actor's collision holds up whoever stands on it; the mods are made for that.]
//!
//! Log: `ride: the player is on <mount> …`, `ride: the player is off …`,
//! `ride: the player is put off <mount> …`.

use crate::blocking::{Block, PLAYER};
use bevy::prelude::*;

/// How far outside a mount's block (its line's distance less its radius) a rider's feet
/// may be, game units [design].
pub const ON_MARGIN: f32 = 16.0;
/// How far over a block's bottom a rider's feet are at least: feet on the ground beside
/// an actor are not on it [design].
pub const ON_LIFT: f32 = 8.0;
/// How far over a block's top a rider's feet may be [design].
pub const ON_ABOVE: f32 = 32.0;
/// How far from the player's feet a move onto a mount or off it may go, game units
/// [design: past a mount's reach and a dismount's step aside (105 units in Um Mounts III),
/// short of a travel].
pub const RIDE_REACH: f32 = 256.0;
/// Seconds of game time after the last move onto a mount in which a move off it is made
/// at once ([`RideHold::just_off`]) [design: a dismount of a few frames].
pub const OFF_GRACE: f64 = 1.0;

/// What the scripts' runner reads and writes of rides (`crate::script` `run_scripts`).
pub type RideScripts<'w> = (Option<ResMut<'w, RideHold>>, Option<Res<'w, crate::blocking::ActorBlocks>>);

/// The rider held on a mount.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Riding {
    /// The mount's reference.
    pub mount: u32,
    /// The rider's feet, game space: where the script put them, then where the mount's
    /// character carried them.
    pub at: [f32; 3],
    /// From the mount's place in the game when the script put the rider there to the
    /// rider's feet: kept from the mount's character's feet while it walks.
    pub offset: [f32; 3],
    /// Put there since the last physics step: held through the next one.
    pub fresh: bool,
}

/// The rider a script keeps on a mount, if any (module notes).
#[derive(Resource, Default, Debug)]
pub struct RideHold {
    pub on: Option<Riding>,
    /// When (`Game::time`) a script last put the player on a mount.
    pub last: Option<f64>,
    /// The mount the ride's start was logged for.
    logged: Option<u32>,
}

impl RideHold {
    /// A script put the player at `at` on `mount`, whose place in the game is `mount_at`,
    /// at game time `now`. Returns whether this starts a ride (to be logged).
    pub fn hold(&mut self, mount: u32, at: [f32; 3], mount_at: Option<[f32; 3]>, now: f64) -> bool {
        let offset = mount_at.map_or([0.0; 3], |m| [at[0] - m[0], at[1] - m[1], at[2] - m[2]]);
        self.on = Some(Riding { mount, at, offset, fresh: true });
        self.last = Some(now);
        self.logged.replace(mount) != Some(mount)
    }

    /// Within [`OFF_GRACE`] of the last move onto a mount, at game time `now`.
    pub fn just_off(&self, now: f64) -> bool {
        self.last.is_some_and(|t| now >= t && now - t <= OFF_GRACE)
    }

    /// The ride is over (the player put off the mount, or moved elsewhere).
    pub fn release(&mut self) -> Option<Riding> {
        self.logged = None;
        self.on.take()
    }

    /// For the physics step: the ride to hold the player for this step, the hold's
    /// `fresh` taken; `None` (and the hold let go, returned in `Err`) when no script put
    /// the player on the mount since the last step.
    pub fn take_step(&mut self) -> Result<Option<&mut Riding>, Riding> {
        match self.on {
            Some(r) if !r.fresh => {
                self.logged = None;
                self.on = None;
                Err(r)
            }
            Some(_) => {
                let r = self.on.as_mut().expect("held");
                r.fresh = false;
                Ok(Some(r))
            }
            None => Ok(None),
        }
    }
}

/// The living actor whose block `feet` is on (module notes), the nearest if several; never
/// the player.
pub fn mount_at(blocks: &[Block], feet: [f32; 3]) -> Option<u32> {
    blocks
        .iter()
        .filter(|b| b.actor != PLAYER && feet[2] >= b.bottom + ON_LIFT && feet[2] <= b.top + ON_ABOVE)
        .map(|b| (b.actor, b.room([feet[0], feet[1]], 0.0)))
        .filter(|(_, room)| *room <= ON_MARGIN)
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .map(|(a, _)| a)
}

/// Whether `to` is within [`RIDE_REACH`] of `from`, horizontally and up or down.
pub fn within_reach(from: [f32; 3], to: [f32; 3]) -> bool {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    d.iter().all(|v| v.is_finite()) && (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= RIDE_REACH
}

/// How near a move of the player is to where SynchronizePosition put them for it to be
/// that move, game units [design: the same place, but for rounding].
pub const KEPT_AT: f32 = 0.5;

/// NVU-F local change 26: whether the player's move to `feet` is the one
/// SynchronizePosition made when it kept them at `at`.
pub fn kept_at(at: [f32; 3], feet: [f32; 3]) -> bool {
    let d = [feet[0] - at[0], feet[1] - at[1], feet[2] - at[2]];
    d.iter().all(|v| v.is_finite()) && (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= KEPT_AT
}

/// The rider's feet carried by a mount's character: where the character is plus the ride's
/// offset.
pub fn carried(mount_feet: [f32; 3], offset: [f32; 3]) -> [f32; 3] {
    [mount_feet[0] + offset[0], mount_feet[1] + offset[1], mount_feet[2] + offset[2]]
}

/// NVU-F local change 27: a script put the player at `at` on mount `m` at game time `now`:
/// held there ([`RideHold::hold`]), the ride's offset taken from the mount's character's
/// feet, which the physics step carries the rider from (`crate::player` `step`). A mount
/// with no character gives none: the step then holds the rider where put. Returns whether
/// this starts a ride.
///
/// Before, the mount's place was read from the game's world after the scripts' frame,
/// when that world is a stand-in (`crate::script` `with_world`), with no reference a
/// script made: a bought mount gave no place, and the rider was carried at its feet.
pub fn hold_on(h: &mut RideHold, npcs: &std::collections::BTreeMap<u32, crate::phys::NpcBody>, m: u32, at: [f32; 3], now: f64) -> bool {
    h.hold(m, at, npcs.get(&m).map(|b| b.ch.feet), now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brahmin() -> Block {
        // A brahmin's block: 40 round a line 60 long, 0 to 110 high.
        Block { actor: 0x0200_0AE7, a: [970.0, 0.0], b: [1030.0, 0.0], radius: 40.0, bottom: 0.0, top: 110.0, pushable: false }
    }

    #[test]
    fn feet_over_an_actors_block_are_on_it() {
        let b = [brahmin()];
        // Illyism's rider: the mount's place, 30 up.
        assert_eq!(mount_at(&b, [1000.0, 0.0, 30.0]), Some(0x0200_0AE7));
        // Um's: a spine bone, over the line's end and higher.
        assert_eq!(mount_at(&b, [1035.0, 10.0, 95.0]), Some(0x0200_0AE7));
        // On its back, a little outside its radius, and just over its top.
        assert_eq!(mount_at(&b, [1000.0, 50.0, 60.0]), Some(0x0200_0AE7));
        assert_eq!(mount_at(&b, [1000.0, 0.0, 140.0]), Some(0x0200_0AE7));
    }

    #[test]
    fn feet_beside_or_under_or_far_over_it_are_not() {
        let b = [brahmin()];
        // On the ground beside it, touching it: a MoveTo to someone is not a ride.
        assert_eq!(mount_at(&b, [1000.0, 30.0, 0.0]), None);
        assert_eq!(mount_at(&b, [1000.0, 0.0, 7.9]), None);
        // Past its radius and the margin.
        assert_eq!(mount_at(&b, [1000.0, 56.5, 60.0]), None);
        assert_eq!(mount_at(&b, [1100.0, 0.0, 60.0]), None);
        // High over it.
        assert_eq!(mount_at(&b, [1000.0, 0.0, 142.5]), None);
        // The player's own block.
        let p = [Block { actor: PLAYER, ..brahmin() }];
        assert_eq!(mount_at(&p, [1000.0, 0.0, 30.0]), None);
    }

    #[test]
    fn the_nearest_of_two_mounts() {
        let a = brahmin();
        let b = Block { actor: 7, a: [1050.0, 0.0], b: [1110.0, 0.0], ..brahmin() };
        assert_eq!(mount_at(&[a, b], [1035.0, 0.0, 30.0]), Some(a.actor));
        assert_eq!(mount_at(&[a, b], [1045.0, 0.0, 30.0]), Some(7));
    }

    #[test]
    fn a_hold_lasts_while_scripts_renew_it() {
        let mut h = RideHold::default();
        assert!(h.hold(5, [10.0, 20.0, 30.0], Some([10.0, 20.0, 0.0]), 100.0));
        assert_eq!(h.on.map(|r| r.offset), Some([0.0, 0.0, 30.0]));
        // The same mount again: not a new ride.
        assert!(!h.hold(5, [11.0, 20.0, 30.0], Some([11.0, 20.0, 0.0]), 100.1));
        // One step held; the next without a new move lets go.
        assert!(matches!(h.take_step(), Ok(Some(r)) if r.mount == 5 && !r.fresh));
        assert!(matches!(h.take_step(), Err(r) if r.mount == 5));
        assert!(matches!(h.take_step(), Ok(None)));
        // On again: logged again.
        assert!(h.hold(5, [11.0, 20.0, 30.0], None, 101.0));
        assert_eq!(h.on.map(|r| r.offset), Some([0.0; 3]));
        assert_eq!(h.release().map(|r| r.mount), Some(5));
        assert!(h.on.is_none());
    }

    #[test]
    fn off_within_the_grace_only() {
        let mut h = RideHold::default();
        assert!(!h.just_off(5.0));
        h.hold(5, [0.0; 3], None, 10.0);
        assert!(h.just_off(10.0));
        assert!(h.just_off(11.0));
        assert!(!h.just_off(11.01));
        // A clock gone back (a save loaded) is not just after.
        assert!(!h.just_off(9.0));
    }

    #[test]
    fn the_syncs_own_move_only() {
        let at = [-69943.0, 3469.0, 8460.0];
        assert!(kept_at(at, at));
        assert!(kept_at(at, [at[0] + 0.3, at[1], at[2] - 0.3]));
        // Um Mounts III's dismount: SetPos 105 units aside, 25 up, while its sync is still
        // set (to a node the mount lacks).
        assert!(!kept_at(at, [at[0] + 105.0, at[1], at[2] + 25.0]));
        assert!(!kept_at(at, [at[0], at[1], at[2] + 1.0]));
        assert!(!kept_at(at, [f32::NAN, at[1], at[2]]));
    }

    #[test]
    fn reach_and_carry() {
        assert!(within_reach([0.0; 3], [105.0, 0.0, 25.0]));
        assert!(within_reach([0.0; 3], [0.0, 256.0, 0.0]));
        assert!(!within_reach([0.0; 3], [200.0, 200.0, 0.0]));
        assert!(!within_reach([0.0; 3], [f32::NAN, 0.0, 0.0]));
        assert_eq!(carried([100.0, 200.0, 300.0], [0.0, -5.0, 30.0]), [100.0, 195.0, 330.0]);
    }

    /// NVU-F local change 27: a giant cazador's rider is put at its tail, 105 up and 60
    /// behind its character's feet, and stays there as the character walks; a mount with no
    /// character holds the rider where put.
    #[test]
    fn the_rider_rides_where_put_on_the_mounts_character() {
        let mut phys = crate::phys::PhysState::default();
        phys.world = fnv_phys::PhysWorld::new(fnv_phys::PhysParams { dt: 1.0 / 60.0, ..Default::default() }).into();
        let mount = 0xFF00_00BE;
        let feet = [-69925.0, 3448.0, 8354.0];
        let ch = phys.world.add_character(mount, fnv_phys::CharacterParams::default(), feet);
        phys.npcs.insert(
            mount,
            crate::phys::NpcBody {
                prev_feet: ch.feet,
                standing_height: ch.params.height,
                ch,
                velocity: [0.0; 2],
                jump: false,
                sink: 0.0,
                lift: Default::default(),
                sneak_crouch: false,
            },
        );
        let start = phys.npcs[&mount].ch.feet;
        let tail = [start[0], start[1] - 60.0, start[2] + 105.0];
        let mut h = RideHold::default();
        assert!(hold_on(&mut h, &phys.npcs, mount, tail, 10.0));
        let r = h.on.expect("held");
        assert_eq!(r.offset, [0.0, -60.0, 105.0]);
        // The character walks 23 units south (one frame at the cazador's walk): the rider too.
        let walked = [start[0], start[1] - 23.0, start[2]];
        assert_eq!(carried(walked, r.offset), [tail[0], tail[1] - 23.0, tail[2]]);
        // No character: no offset; the step holds the rider where put.
        let mut h = RideHold::default();
        assert!(hold_on(&mut h, &phys.npcs, 0x0100_0ADD, tail, 10.0));
        assert_eq!(h.on.map(|r| (r.at, r.offset)), Some((tail, [0.0; 3])));
    }
}
