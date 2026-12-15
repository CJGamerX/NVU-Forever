//! NVU-F local changes 22 and 23 through the real producer: a script's FireWeapon from a
//! placed static flies (`fly`), strikes the target's hit volume and is dealt (`Game::hit`).
//! The hit has no attacker for scripts (change 22); once the static stands in for the
//! player, the struck actor holds it against the player (change 23). An OnHit event
//! handler of the shape B42 Melee Bash's has (its projectile list asked of the hit's
//! projectile and of its attacker, then a valid attacker taken for a door or a container
//! struck) takes its actor branch. Portable records, no game data.
use super::critical_damage_hit_tests::{app_over, query, tick};
use super::*;
use fnv_esm::raw::{write_subrecords, Subrecord};
use fnv_script::vm::XVal;

// The ids the critical-hit app's setup asks for (its shooter, target and cell).
const GUN: FormId = FormId(0xa40);
const PROJECTILE: FormId = FormId(0xa43);
const ACTOR: FormId = FormId(0xa44);
const SHOOTER: FormId = FormId(0xa45);
const TARGET: FormId = FormId(0xa46);
const CELL: FormId = FormId(0xa47);
// This module's own: the static that fires, its list of shots, the branch a handler took.
const CASTER_BASE: FormId = FormId(0xa48);
const CASTER: FormId = FormId(0xa49);
const SHOT_LIST: FormId = FormId(0xa4a);
const BRANCH: FormId = FormId(0xa4b);

fn sub(sig: &[u8; 4], data: Vec<u8>) -> Subrecord {
    Subrecord { sig: *sig, data, extended: false }
}

fn z(text: &str) -> Vec<u8> {
    [text.as_bytes(), &[0]].concat()
}

fn record(sig: &[u8; 4], id: FormId, subs: &[Subrecord]) -> Vec<u8> {
    let body = write_subrecords(subs);
    [&sig[..], &(body.len() as u32).to_le_bytes(), &0u32.to_le_bytes(), &id.0.to_le_bytes(), &[0; 4], &15u16.to_le_bytes(), &[0; 2], &body].concat()
}

fn group(label: [u8; 4], kind: i32, body: &[u8]) -> Vec<u8> {
    [&b"GRUP"[..], &((24 + body.len()) as u32).to_le_bytes(), &label, &kind.to_le_bytes(), &[0; 8], body].concat()
}

/// A placed reference of `base` at `at`, facing north (+y), named `edid` when given.
fn placed(sig: &[u8; 4], id: FormId, base: FormId, at: [f32; 3], edid: Option<&str>) -> Vec<u8> {
    let pose = [at[0], at[1], at[2], 0.0, 0.0, 0.0].into_iter().flat_map(f32::to_le_bytes).collect();
    let name = edid.map(|e| sub(b"EDID", z(e)));
    let subs: Vec<Subrecord> = name.into_iter().chain([sub(b"NAME", base.0.to_le_bytes().to_vec()), sub(b"DATA", pose)]).collect();
    record(sig, id, &subs)
}

/// The player and an NPC base, a pistol firing a slow missile, a static, a list holding
/// the missile, a global; in an interior cell the shooter and the target (NPCs, as the
/// critical-hit app places them) and the static 100 units south of the player, 50 up.
fn plugin() -> fnv_esm::Plugin {
    let header = record(b"TES4", FormId(0), &[sub(b"HEDR", [1.34f32.to_le_bytes(), 0u32.to_le_bytes(), 0xb00u32.to_le_bytes()].concat())]);
    let npc = |id, name| record(b"NPC_", id, &[sub(b"EDID", z(name)), sub(b"DATA", [1000i32.to_le_bytes().to_vec(), vec![5; 7]].concat())]);
    let npcs = [npc(FormId::PLAYER_BASE, "Player"), npc(ACTOR, "ShotTargetActor")].concat();
    // The accepted DNAM layout: a pistol (3), its projectile at 36, one projectile a shot.
    let mut dn = vec![0; 204];
    dn[..4].copy_from_slice(&3u32.to_le_bytes());
    dn[4..8].copy_from_slice(&1f32.to_le_bytes());
    dn[8..12].copy_from_slice(&1f32.to_le_bytes());
    dn[36..40].copy_from_slice(&PROJECTILE.0.to_le_bytes());
    dn[42] = 1;
    let data = [0i32.to_le_bytes().to_vec(), 100i32.to_le_bytes().to_vec(), 1f32.to_le_bytes().to_vec(), 20i16.to_le_bytes().to_vec(), vec![1]].concat();
    let gun = record(b"WEAP", GUN, &[sub(b"EDID", z("ShotGun")), sub(b"DNAM", dn), sub(b"DATA", data)]);
    // A missile (type 1) at 1000 units a second, 5000 units of range.
    let mut pd = vec![0; 84];
    pd[2..4].copy_from_slice(&1u16.to_le_bytes());
    pd[8..12].copy_from_slice(&1000f32.to_le_bytes());
    pd[12..16].copy_from_slice(&5000f32.to_le_bytes());
    let proj = record(b"PROJ", PROJECTILE, &[sub(b"EDID", z("ShotMissile")), sub(b"DATA", pd)]);
    let stat = record(b"STAT", CASTER_BASE, &[sub(b"EDID", z("ShotCaster"))]);
    let list = record(b"FLST", SHOT_LIST, &[sub(b"EDID", z("ShotList")), sub(b"LNAM", PROJECTILE.0.to_le_bytes().to_vec())]);
    let global = record(b"GLOB", BRANCH, &[sub(b"EDID", z("ShotBranch")), sub(b"FNAM", vec![b'f']), sub(b"FLTV", 0f32.to_le_bytes().to_vec())]);
    let cell = record(b"CELL", CELL, &[sub(b"EDID", z("ShotCell")), sub(b"DATA", vec![1])]);
    let refs = [
        placed(b"ACHR", SHOOTER, ACTOR, [0.0, -100.0, 0.0], None),
        placed(b"ACHR", TARGET, ACTOR, [0.0, 80.0, 0.0], None),
        placed(b"REFR", CASTER, CASTER_BASE, [0.0, -100.0, 50.0], Some("ShotCasterRef")),
    ]
    .concat();
    let children = group(CELL.0.to_le_bytes(), 6, &group(CELL.0.to_le_bytes(), 9, &refs));
    let cells = group(0i32.to_le_bytes(), 2, &group(0i32.to_le_bytes(), 3, &[cell, children].concat()));
    let bytes = [
        header,
        group(*b"GLOB", 0, &global),
        group(*b"NPC_", 0, &npcs),
        group(*b"STAT", 0, &stat),
        group(*b"WEAP", 0, &gun),
        group(*b"PROJ", 0, &proj),
        group(*b"FLST", 0, &list),
        group(*b"CELL", 0, &cells),
    ]
    .concat();
    fnv_esm::Plugin::parse(&bytes, "ScriptShotAttacker.esm".into()).unwrap()
}

/// The app, with an OnHit event handler that records the branch B42's would take: 1 for
/// a valid attacker (its door and container branch), 2 for none (its actor branch).
fn app() -> App {
    let mut a = app_over(plugin());
    query(
        &mut a,
        "SetEventHandler \"OnHit\" (Begin Function {ref rT, ref rBy}
           ref rShot
           set rShot to rT.GetHitProjectile
           if rShot.IsInList ShotList || rBy.IsInList ShotList
             if IsFormValid rBy
               set ShotBranch to 1
             else
               set ShotBranch to 2
             endif
           endif
         End)",
    );
    a
}

/// `from` fires the gun at the target: the one hit it lands, the attacker the target's
/// last hit records, `GetHitAttacker`, and the branch the OnHit handler took.
fn shoot(a: &mut App, from: &str) -> (ActorHit, Option<FormId>, XVal, f64) {
    query(a, "set ShotBranch to 0");
    query(a, &format!("{from}.FireWeapon ShotGun"));
    let mut hits = Vec::new();
    for _ in 0..180 {
        hits.extend(tick(a));
        if !hits.is_empty() {
            break;
        }
    }
    assert_eq!(hits.len(), 1, "one hit on the target from {from}");
    let hit = hits[0];
    assert_eq!((hit.form_id, hit.weapon), (TARGET.0, Some(GUN)));
    let last = {
        let g = &a.world().resource::<ScriptState>().rt.as_ref().unwrap().game;
        g.extra[&TARGET].last_hit.as_ref().unwrap().attacker
    };
    let attacker = query(a, &format!("ref struck\nlet struck := StringToRef \"{:08X}\"\nSetFunctionValue (struck.GetHitAttacker)", TARGET.0));
    let XVal::Num(branch) = query(a, "SetFunctionValue ShotBranch") else { panic!("ShotBranch") };
    (hit, last, attacker, branch)
}

/// Change 22: the static's shot hits with no attacker; the handler takes its actor branch.
/// An NPC's shot, the control, keeps the NPC as the attacker and takes the other branch.
#[test]
fn a_static_s_shot_hits_with_no_attacker() {
    let mut a = app();
    let (hit, last, attacker, branch) = shoot(&mut a, "ShotCasterRef");
    assert_eq!(hit.by, None, "nobody to provoke");
    assert_eq!(last, None);
    assert!(matches!(attacker, XVal::Ref(0) | XVal::Num(0.0)), "GetHitAttacker: {attacker:?}");
    assert_eq!(branch, 2.0, "the actor branch");
    let mut a = app();
    query(&mut a, "ref source\nlet source := StringToRef \"00000A45\"\nsource.AddItem ShotGun 1 1");
    let (hit, last, attacker, branch) = shoot(&mut a, "ref source\nlet source := StringToRef \"00000A45\"\nsource");
    assert_eq!((hit.by, last), (Some(SHOOTER), Some(SHOOTER)));
    assert_eq!(attacker, XVal::Ref(SHOOTER.0));
    assert_eq!(branch, 1.0, "a valid attacker: the other branch");
}

/// Change 23: put in the player's body (B42's third-person bash), the static stands in for
/// the player; its hit still has no attacker for scripts, but the struck actor holds it
/// against the player.
#[test]
fn a_stand_in_s_hit_is_held_against_the_player() {
    let mut a = app();
    query(&mut a, "ShotCasterRef.MoveToCell ShotCell 0 0 90");
    let (hit, last, attacker, branch) = shoot(&mut a, "ShotCasterRef");
    assert_eq!(hit.by, Some(FormId::PLAYER_REF));
    assert_eq!(last, None);
    assert!(matches!(attacker, XVal::Ref(0) | XVal::Num(0.0)), "GetHitAttacker: {attacker:?}");
    assert_eq!(branch, 2.0, "the actor branch");
}
