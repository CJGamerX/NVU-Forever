//! NVU-F local change 24 through the script language: what `GetOptionalPatch` answers, and
//! that `SetOptionalPatch` changes nothing. Portable records, no game data.

use super::PatchOptions;
use crate::common::*;
use crate::game::{Game, GameConfig, RunCtx};
use crate::GameData;
use fnv_esm::{LoadOrder, Plugin, Schema};
use fnv_script::vm::XVal;
use fnv_script::FunctionTable;
use fnv_sim::{FormStore, RefTable, SimConfig, World};
use serde_json::Value as Json;

struct Fixture {
    data: GameData,
    forms: FormStore,
    refs: RefTable,
}

fn fixture() -> Fixture {
    let bytes = [tes4(), top(b"NPC_", &record(b"NPC_", 0, 0x7, &[sub(b"EDID", z("Player"))]))].concat();
    let plugins = [Plugin::parse(&bytes, "OptionalPatches.esm".into()).unwrap()];
    let lo = LoadOrder::new(&plugins).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    let schema = Schema::load_dir(root.join("fnv")).unwrap();
    let path = root.join("script/functions.json");
    let catalogue: Json = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let forms = FormStore::build(&lo, &schema);
    let refs = RefTable::build(&lo, &schema);
    let data = GameData::build(&lo, &schema, FunctionTable::load(&path).unwrap(), &catalogue, &refs);
    Fixture { data, forms, refs }
}

fn game(f: &Fixture) -> Game<'_> {
    Game::new(&f.data, World::new(&f.forms, &f.refs, SimConfig::default()), GameConfig { strict: true, ..Default::default() })
}

fn run(g: &mut Game<'_>, body: &str) -> f64 {
    match g.run_query(&format!("Begin Function {{}}\n{body}\nEnd\n"), RunCtx::default()).unwrap_or_else(|e| panic!("{body}: {e}")) {
        XVal::Num(n) => n,
        other => panic!("{body}: expected a number, got {other:?}"),
    }
}

fn patch(g: &mut Game<'_>, name: &str) -> f64 {
    run(g, &format!("SetFunctionValue (GetOptionalPatch \"{name}\")"))
}

/// Turns one option on.
type TurnOn = fn(&mut Game<'_>);

/// The five patches NVForever has as named options, each with the way to turn its option on.
const OPTIONS: [(&str, TurnOn); 5] = [
    ("bNPCWeaponMods", |g| g.tweaks.npc_weapon_mods = true),
    ("bLocalizedDTDR", |g| g.patch_options.localized_dt_dr = true),
    ("bSneakBoundingBoxFix", |g| g.patch_options.sneak_bounding_box = true),
    ("bLoadScreenFix", |g| g.patch_options.location_load_screens = true),
    ("bQttSelectShortKeys", |g| g.patch_options.quantity_select_short_keys = true),
];

#[test]
fn npc_perks_are_on_so_a_mod_s_check_for_them_passes() {
    let f = fixture();
    let mut g = game(&f);
    assert_eq!(patch(&mut g, "uNPCPerks"), 1.0, "NVForever's actors hold perks");
    assert_eq!(patch(&mut g, "UNPCPERKS"), 1.0, "a name matches whatever its case");
    // A load-game check of the shape Fallout 4 Power Armor Features makes: under 1, it
    // shows its message box and stops.
    let check = "if GetOptionalPatch \"uNPCPerks\" < 1\n  SetFunctionValue 0\n  return\nendif\nSetFunctionValue 1";
    assert_eq!(run(&mut g, check), 1.0, "the check must pass");
    // On with every option off: it is no option, and nothing turns it off.
    assert_eq!(g.patch_options, PatchOptions::default());
    assert!(!g.tweaks.npc_weapon_mods);
}

#[test]
fn a_patch_nvforever_has_no_option_for_answers_0() {
    let f = fixture();
    let mut g = game(&f);
    for name in ["bEnableFO3Repair", "bEnableBigGunsSkill", "bIgnoreDTDRFix", "NVFNoSuchPatch", ""] {
        assert_eq!(patch(&mut g, name), 0.0, "{name:?}");
    }
}

#[test]
fn a_patch_nvforever_has_as_an_option_follows_that_option() {
    let f = fixture();
    for (i, &(name, turn_on)) in OPTIONS.iter().enumerate() {
        let mut g = game(&f);
        assert_eq!(patch(&mut g, name), 0.0, "{name}: off by default");
        turn_on(&mut g);
        for (j, &(other, _)) in OPTIONS.iter().enumerate() {
            let want = if i == j { 1.0 } else { 0.0 };
            assert_eq!(patch(&mut g, other), want, "{other} with only {name}'s option on");
        }
    }
}

#[test]
fn set_optional_patch_changes_nothing() {
    let f = fixture();
    let mut g = game(&f);
    assert_eq!(run(&mut g, "SetFunctionValue (SetOptionalPatch \"uNPCPerks\" 0)"), 0.0);
    assert_eq!(patch(&mut g, "uNPCPerks"), 1.0, "a script cannot turn NPC perks off");
    run(&mut g, "SetOptionalPatch \"bLocalizedDTDR\" 1\nSetFunctionValue 0");
    assert_eq!(patch(&mut g, "bLocalizedDTDR"), 0.0, "a script cannot turn an option on");
    g.patch_options.localized_dt_dr = true;
    run(&mut g, "SetOptionalPatch \"bLocalizedDTDR\" 0\nSetFunctionValue 0");
    assert_eq!(patch(&mut g, "bLocalizedDTDR"), 1.0, "nor off");
    assert!(g.patch_options.localized_dt_dr);
}
