//! #6254: a unit whose source text does not compile keeps its compiled bytes, and those
//! bytes are read with the extender's own forms (`fnv_script::decode_ext`), so an extender
//! statement in them runs instead of being skipped as an unknown vanilla opcode. Synthetic
//! plugin, no game or mod data.
use crate::common::*;
use fnv_esm::{LoadOrder, Plugin, Schema};
use fnv_game::{source_compile::Mode, GameData};
use fnv_script::ir::Stmt;
use fnv_script::FunctionTable;
use fnv_sim::{FormId, RefTable};

const SCRIPT: u32 = 0x900;
/// The extender's `Label` [observed: schemas/script/command_opcodes.json]; its body is a
/// u16 count of one, `n` and the label number as i32 (docs/spec-notes/ext-bytecode.md).
const LABEL: u16 = 0x149E;

fn build(plugin: &Plugin) -> GameData {
    assert_eq!(fnv_game::source_compile::mode(), Mode::Auto, "this regression exercises ordinary Auto selection");
    let plugins = std::slice::from_ref(plugin);
    let lo = LoadOrder::new(plugins).unwrap();
    let schema = Schema::load_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../schemas/fnv")).unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/script/functions.json");
    let json = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let refs = RefTable::build(&lo, &schema);
    GameData::build(&lo, &schema, FunctionTable::load(&path).unwrap(), &json, &refs)
}

#[test]
fn a_source_that_does_not_compile_leaves_its_extender_bytes_read_with_decode_ext() {
    let label = st(LABEL, &[le16(1), vec![b'n'], 1i32.to_le_bytes().to_vec()].concat());
    let scda = script(&[(0, None, label)]);
    let mut fields = vec![sub(b"EDID", z("ExtFallbackScript"))];
    fields.extend(unit(0, &scda, &[], &[]));
    // The `string_var` picks the unit for the source compile; the undeclared name fails it.
    fields.push(sub(b"SCTX", a("scn ExtFallbackScript\nstring_var sText\nbegin GameMode\nset neverDeclared to 1\nend\n")));
    let bytes = [tes4(), top(b"SCPT", &record(b"SCPT", 0, SCRIPT, &fields))].concat();
    let plugin = Plugin::parse(&bytes, "ExtFallback.esm".into()).unwrap();

    let data = build(&plugin);
    assert_eq!(data.source_units.len(), 1, "the unit is picked for the source compile");
    assert!(data.source_units[0].error.is_some(), "the source does not compile");
    let c = data.unit(data.scripts[&FormId(SCRIPT)]);
    assert_eq!(c.unit.bytes, scda, "the compiled bytes are kept as they are");
    assert_eq!(c.program.blocks.len(), 1);
    assert_eq!(c.program.blocks[0].body, [Stmt::Label { n: 1 }], "the extender statement reads as decode_ext reads it");
    assert_eq!(c.raw, 0, "nothing is left undecoded");
}
