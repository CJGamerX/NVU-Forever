//! NVU-F local change 6 (docs/new-vegas-uncut/LOCAL-CHANGES.md): the Back/Front area
//! queries and the four TargetVisible queries, by name from source, through the same
//! lent caster as upstream's Right/Left (em_clearance.rs). Authored records only.
use crate::common::*;
use fnv_esm::{LoadOrder, Plugin, Schema};
use fnv_game::{
    GameData,
    game::{Game, GameConfig, RunCtx},
    ray::{self, CastKind, Hit},
};
use fnv_script::{FunctionTable, vm::XVal};
use fnv_sim::{FormId, FormStore, RefTable, SimConfig, World};
use std::cell::RefCell;

const WATCHER: FormId = FormId(0xE20);

struct Fixture {
    data: GameData,
    forms: FormStore,
    refs: RefTable,
}

fn fixture() -> Fixture {
    let actors = [
        record(b"NPC_", 0, 7, &[sub(b"EDID", z("Player")), sub(b"ACBS", vec![0; 24])]),
        record(b"NPC_", 0, 0xE10, &[sub(b"EDID", z("SideWatcherBase")), sub(b"ACBS", vec![0; 24])]),
        record(b"ACTI", 0, 0xE30, &[sub(b"EDID", z("SideCrate"))]),
    ]
    .concat();
    // The watcher stands at the origin facing +Y (heading 0); the crate is a placed
    // non-actor 50 units to its right.
    let crate_data = [50f32, 0.0, 0.0, 0.0, 0.0, 0.0].iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>();
    let placed = [
        record(
            b"ACHR",
            0,
            WATCHER.0,
            &[sub(b"EDID", z("SideWatcher")), sub(b"NAME", 0xE10u32.to_le_bytes().to_vec()), sub(b"DATA", vec![0; 24])],
        ),
        record(
            b"REFR",
            0,
            0xE40,
            &[sub(b"EDID", z("SideCrateRef")), sub(b"NAME", 0xE30u32.to_le_bytes().to_vec()), sub(b"DATA", crate_data)],
        ),
    ]
    .concat();
    let cell = [
        record(b"CELL", 0, 0xE00, &[sub(b"EDID", z("SideCell")), sub(b"DATA", vec![1])]),
        group(0xE00u32.to_le_bytes(), 6, &group(0xE00u32.to_le_bytes(), 9, &placed)),
    ]
    .concat();
    let bytes = [
        tes4(),
        top(b"NPC_", &actors[..]),
        top(b"CELL", &group(0i32.to_le_bytes(), 2, &group(0i32.to_le_bytes(), 3, &cell))),
    ]
    .concat();
    let plugins = vec![Plugin::parse(&bytes, "SideQueries.esm".into()).unwrap()];
    let lo = LoadOrder::new(&plugins).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    let schema = Schema::load_dir(root.join("fnv")).unwrap();
    let functions = root.join("script/functions.json");
    let json = serde_json::from_str(&std::fs::read_to_string(&functions).unwrap()).unwrap();
    let forms = FormStore::build(&lo, &schema);
    let refs = RefTable::build(&lo, &schema);
    let data = GameData::build(&lo, &schema, FunctionTable::load(&functions).unwrap(), &json, &refs);
    Fixture { data, forms, refs }
}

fn game(f: &Fixture) -> Game<'_> {
    let mut g = Game::new(&f.data, World::new(&f.forms, &f.refs, SimConfig::default()), GameConfig { strict: true, ..Default::default() });
    g.player_entered(Some(FormId(0xE00)));
    let p = g.world.get(FormId::PLAYER_REF).unwrap();
    p.pos = [10.0, 20.0, 30.0];
    p.rot = [0.0; 3];
    g
}

fn query(g: &mut Game, body: &str, self_ref: Option<FormId>) -> XVal {
    let source = format!("Begin Function {{}}\n{body}\nEnd\n");
    g.run_query(&source, RunCtx { self_ref, ..Default::default() }).unwrap_or_else(|e| panic!("{body}: {e}"))
}

fn hit(distance: f32, from: [f32; 3], to: [f32; 3]) -> Hit {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    Hit { distance, point: [from[0] + d[0] * distance / len, from[1] + d[1] * distance / len, from[2] + d[2] * distance / len], form: None, material: None }
}

fn num(v: XVal) -> f64 {
    match v {
        XVal::Num(x) => x,
        other => panic!("not a number: {other:?}"),
    }
}

#[test]
fn front_and_back_clearance_follow_the_heading() {
    let f = fixture();
    let mut g = game(&f);
    let casts = RefCell::new(Vec::new());
    // A wall 35 units ahead along +Y and 200 behind; +X and -X open.
    let caster = |from: [f32; 3], to: [f32; 3], kind: CastKind| {
        assert_eq!(kind, CastKind::CameraClearance);
        casts.borrow_mut().push((from, to));
        let dy = to[1] - from[1];
        if dy > 100.0 { Some(hit(35.0, from, to)) } else if dy < -100.0 { Some(hit(200.0, from, to)) } else { None }
    };
    ray::with_caster(&caster, || {
        assert_eq!(num(query(&mut g, "SetFunctionValue (Player.GetVATSFrontAreaFree)", None)), 35.0);
        assert_eq!(num(query(&mut g, "SetFunctionValue (PlayerREF.GetVATSBackAreaFree)", None)), 200.0);
        // Right/Left keep upstream's lateral axes: open, the reach.
        assert_eq!(num(query(&mut g, "SetFunctionValue (Player.GetVATSRightAreaFree)", None)), 1024.0);
        let (from, to) = casts.borrow()[0];
        assert_eq!(from, [10.0, 20.0, 94.0], "the eye height of upstream's lateral queries");
        assert!((to[0] - 10.0).abs() < 1e-3 && (to[1] - 1044.0).abs() < 1e-3 && to[2] == 94.0, "front is +Y at heading 0: {to:?}");
        // Turned to face +X, the wall is on the left and the front is open.
        query(&mut g, "Player.SetAngle Z 90", None);
        assert_eq!(num(query(&mut g, "SetFunctionValue (Player.GetVATSFrontAreaFree)", None)), 1024.0);
        assert_eq!(num(query(&mut g, "SetFunctionValue (Player.GetVATSLeftAreaFree)", None)), 35.0);
    });
    assert_eq!(num(query(&mut g, "SetFunctionValue (Player.GetVATSFrontAreaFree)", None)), 0.0, "no caster, no answer");
}

#[test]
fn a_target_is_visible_from_the_side_it_stands_on_with_nothing_between() {
    let f = fixture();
    let mut g = game(&f);
    // The watcher's eye [0,0,64]; the player's [10,20,94]: ahead and a little right.
    let expected = (10f32 * 10.0 + 20.0 * 20.0 + 30.0 * 30.0).sqrt() as f64;
    let blocked = RefCell::new(false);
    let casts = RefCell::new(0);
    let caster = |from: [f32; 3], to: [f32; 3], kind: CastKind| {
        assert_eq!(kind, CastKind::CameraClearance);
        *casts.borrow_mut() += 1;
        assert_eq!(from, [0.0, 0.0, 64.0]);
        assert_eq!(to, [10.0, 20.0, 94.0], "a line of sight ends at the target's eye");
        blocked.borrow().then(|| hit(12.0, from, to))
    };
    ray::with_caster(&caster, || {
        let v = |g: &mut Game, side: &str| num(query(g, &format!("SetFunctionValue (GetVATS{side}TargetVisible Player)"), Some(WATCHER)));
        assert!((v(&mut g, "Front") - expected).abs() < 1e-4, "the eye-to-eye distance");
        assert_eq!(*casts.borrow(), 1);
        for side in ["Right", "Left", "Back"] {
            assert_eq!(v(&mut g, side), 0.0, "{side}: the player is not on that side");
        }
        assert_eq!(*casts.borrow(), 1, "a target on another side needs no cast");
        *blocked.borrow_mut() = true;
        assert_eq!(v(&mut g, "Front"), 0.0, "a wall between hides the target");
        // An explicit receiver and an `if` test, as a dialogue trigger would use it.
        *blocked.borrow_mut() = false;
        assert_eq!(num(query(&mut g, "if SideWatcher.GetVATSFrontTargetVisible PlayerREF > 0\nSetFunctionValue 1\nelse\nSetFunctionValue 2\nendif", None)), 1.0);
        // The placed crate, 50 units to the watcher's right at its feet' height.
        assert_eq!(num(query(&mut g, "SetFunctionValue (GetVATSFrontTargetVisible SideCrateRef)", Some(WATCHER))), 0.0);
    });
}

#[test]
fn no_target_reach_or_actor_receiver_answers_zero_without_casting() {
    let f = fixture();
    let mut g = game(&f);
    let casts = RefCell::new(0);
    let caster = |_from: [f32; 3], _to: [f32; 3], _kind: CastKind| {
        *casts.borrow_mut() += 1;
        None
    };
    ray::with_caster(&caster, || {
        assert_eq!(num(query(&mut g, "SetFunctionValue (GetVATSFrontTargetVisible)", Some(WATCHER))), 0.0, "no target");
        assert_eq!(num(query(&mut g, "SetFunctionValue (SideCrateRef.GetVATSRightTargetVisible Player)", None)), 0.0, "a non-actor receiver");
        assert_eq!(num(query(&mut g, "SetFunctionValue (SideCrateRef.GetVATSBackAreaFree)", None)), 0.0, "a non-actor receiver");
        g.world.get(FormId::PLAYER_REF).unwrap().pos = [0.0, 2000.0, 0.0];
        assert_eq!(num(query(&mut g, "SetFunctionValue (GetVATSFrontTargetVisible Player)", Some(WATCHER))), 0.0, "past the reach");
    });
    assert_eq!(*casts.borrow(), 0);
}
