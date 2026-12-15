//! NVU-F local change 16: a mod's text compiled at run time (a Script Runner file,
//! CompileScript's) in NVSEScript is translated before it is compiled, as the console's is.

use fnv_script::compile::{compile_mod_runtime, Env, FormInfo};
use fnv_script::table::FunctionTable;
use fnv_script::unit::VarDecl;

fn table() -> FunctionTable {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/script/functions.json");
    FunctionTable::load(&p).expect("functions.json loads")
}

struct NoEnv;
impl Env for NoEnv {
    fn form(&self, _editor_id: &str) -> Option<FormInfo> {
        None
    }
    fn info(&self, _form: u32) -> Option<FormInfo> {
        None
    }
    fn editor_id(&self, _form: u32) -> Option<String> {
        None
    }
    fn local_form(&self, _local: u32) -> Option<u32> {
        None
    }
    fn script_vars(&self, _form: u32) -> Option<Vec<VarDecl>> {
        None
    }
}

#[test]
fn a_runner_file_in_nvsescript_compiles_to_its_function_block() {
    let table = table();
    // The shape of a Script Runner file: a name, a comment, then a function with no
    // parameters (NVU-F's own text).
    let src = "name NvuRunner;\n\n// a note before the body\n\nfn () {\n\tint iCount = 2;\n\tPrintC(\"runner %g\", iCount);\n}\n";
    let c = compile_mod_runtime(src, &table, &NoEnv);
    assert!(c.errors().next().is_none(), "{:?}", c.diags);
    let d = c.decode(&table);
    assert!(d.program.top.is_empty(), "{:?}", d.program.top);
    assert!(d.program.blocks.iter().any(|b| b.event == fnv_script::ir::FUNCTION_BLOCK && !b.body.is_empty()), "{:?}", d.program.blocks);
}

#[test]
fn a_runner_file_in_the_first_grammar_is_unchanged() {
    let table = table();
    let c = compile_mod_runtime("int iCount\nset iCount to 2\nPrintC \"runner %g\" iCount\n", &table, &NoEnv);
    assert!(c.errors().next().is_none(), "{:?}", c.diags);
    assert!(!c.decode(&table).program.top.is_empty());
}
