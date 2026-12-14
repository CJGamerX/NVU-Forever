//! The thin surface buffer's shader side (#6151, slice S1; nvforever surface_buffer.rs,
//! engine/vendor/README.md): bevy_pbr's `FragmentOutput` gains one `nvf_surface_<n>` member a
//! target under the def `NVF_SURFACE_BUFFER`, which the mesh pipeline pushes only with the key
//! bit. Three things are held here, without a render device:
//!
//! - without the def, every world material composes to the very text it did before the member
//!   was written (the switch off is main);
//! - with it, every material that returns `FragmentOutput` composes and validates, with an output
//!   at location 1; the first-person entry point returns its own struct without one (its
//!   pipelines turn the targets' writes off, nvf-assets nif_material.rs);
//! - a `FragmentOutput` local that sets no `nvf_surface_<n>` writes zero on SPIR-V, HLSL and MSL:
//!   Naga's back ends zero-initialise a local declared without a value (plan of #6151, risk 1).

mod support;
use support::{Compiled, Compiler};

const DEF: &str = "NVF_SURFACE_BUFFER";
const FORWARD_IO: &str = "bevy_pbr/render/forward_io.wesl";

/// The world materials whose main pass returns bevy_pbr's forward `FragmentOutput`, with the
/// defs of their common variants (as ambient_occlusion_lighting.rs lists them).
const MATERIALS: &[(&str, &[&str])] = &[
    ("nvf_assets/nif_material.wesl", &[]),
    ("nvf_assets/nif_material.wesl", &["MAY_DISCARD"]),
    ("nvforever/terrain.wesl", &[]),
    ("nvforever/grass.wesl", &[]),
    ("nvforever/tree.wesl", &["TREE_LEAVES"]),
    ("bevy_pbr/render/pbr.wesl", &[]),
    ("bevy_pbr/render/pbr.wesl", &["ENVIRONMENT_MAP"]),
];

fn forward_io_source() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("vendor/bevy_pbr/src/render/forward_io.wesl");
    std::fs::read_to_string(path).expect("forward_io.wesl").replace("\r\n", "\n")
}

/// forward_io.wesl as it was before the buffer: its lines in `FragmentOutput` taken out.
fn without_the_buffer(source: &str) -> String {
    let mut out = source.to_string();
    for line in [
        "    // NVForever surface buffer (engine/vendor/README.md, #6151): one member a target of\n",
        "    // bevy_core_pipeline's `NVF_SURFACE_BUFFER_TARGETS`, in its order, under the def bevy_pbr's\n",
        "    // mesh pipeline pushes with `MeshPipelineKey::NVF_SURFACE_BUFFER`. Unset, it is zero.\n",
        "    @if(NVF_SURFACE_BUFFER)\n    @location(1) nvf_surface_0: vec4<f32>,\n",
    ] {
        assert_eq!(out.matches(line).count(), 1, "{line}");
        out = out.replacen(line, "", 1);
    }
    assert!(!out.contains(DEF) && !out.contains("nvf_surface_"), "every line of the buffer found");
    out
}

/// The composed WGSL's top-level items, each whole, sorted (rt_spike.rs: two shader caches
/// compose the same source with its items in different orders).
fn items(wgsl: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut item, mut depth) = (String::new(), 0i32);
    for line in wgsl.lines() {
        if line.trim().is_empty() && depth == 0 {
            continue;
        }
        item.push_str(line);
        item.push('\n');
        depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
        let t = line.trim_end();
        if depth == 0 && (t.ends_with(';') || t.ends_with('}')) {
            out.push(std::mem::take(&mut item));
        }
    }
    assert!(item.trim().is_empty() && depth == 0, "the composed text ends inside an item: {item}");
    out.sort();
    out
}

/// The locations of the fragment entry point's outputs.
fn fragment_locations(compiled: &Compiled) -> Vec<u32> {
    let entry = compiled
        .module
        .entry_points
        .iter()
        .find(|e| e.stage == naga::ShaderStage::Fragment)
        .expect("a fragment entry point");
    let result = entry.function.result.as_ref().expect("the fragment's output");
    let bindings: Vec<&naga::Binding> = match &compiled.module.types[result.ty].inner {
        naga::TypeInner::Struct { members, .. } => members.iter().filter_map(|m| m.binding.as_ref()).collect(),
        _ => result.binding.iter().collect(),
    };
    bindings
        .into_iter()
        .filter_map(|b| match b {
            naga::Binding::Location { location, .. } => Some(*location),
            _ => None,
        })
        .collect()
}

#[test]
fn no_def_composes_as_main() {
    let before = without_the_buffer(&forward_io_source());
    let mut extras: Vec<(&str, Vec<&str>)> = MATERIALS.iter().map(|(s, d)| (*s, d.to_vec())).collect();
    extras.push(("nvf_assets/nif_material.wesl", vec!["FIRST_PERSON_DEPTH"]));
    for (shader, extra) in extras {
        let now = Compiler::with_ambient_occlusion_hook().compile(shader, &extra).wgsl.clone();
        let mut then = Compiler::with_ambient_occlusion_hook();
        then.register(FORWARD_IO, before.clone());
        let then = then.compile(shader, &extra).wgsl.clone();
        assert!(!now.contains("nvf_surface_"), "{shader} {extra:?}: a member of the buffer composed without the def");
        assert_eq!(now.len(), then.len(), "{shader} {extra:?}: the composed text's length differs without the def");
        let (now, then) = (items(&now), items(&then));
        if let Some(item) = now.iter().find(|i| !then.contains(i)) {
            panic!("{shader} {extra:?}: composed without the def but not before the buffer:\n{item}");
        }
        assert!(now == then, "{shader} {extra:?}: the composed items differ without the def");
    }
}

#[test]
fn opaque_materials_write_location_1_under_def() {
    let mut compiler = Compiler::with_ambient_occlusion_hook();
    for (shader, extra) in MATERIALS {
        let off = compiler.compile(shader, extra);
        assert_eq!(fragment_locations(&off), vec![0], "{shader} {extra:?} without the def");
        let mut defs = extra.to_vec();
        defs.push(DEF);
        // Composed and validated by Naga (support.rs), as the game's pipeline would be.
        let on = compiler.compile(shader, &defs);
        let mut locations = fragment_locations(&on);
        locations.sort();
        assert_eq!(locations, vec![0, 1], "{shader} {defs:?}");
        assert!(on.wgsl.contains("nvf_surface_0"), "{shader} {defs:?}");
    }
    // The first-person entry point squeezes its depth and returns its own struct: it composes
    // with the def and has no output for the buffer, so its pipelines must not write the
    // targets (bevy_pbr `nvf_surface_buffer_writes_off`, called by nif_material.rs).
    let first_person = compiler.compile("nvf_assets/nif_material.wesl", &["FIRST_PERSON_DEPTH", DEF]);
    assert_eq!(fragment_locations(&first_person), vec![0]);
}

/// The production local is a plain `var out: FragmentOutput;`: no value of its own, so each
/// back end's zero (below) is what a material that sets no `nvf_surface_<n>` writes.
#[test]
fn production_output_locals_have_no_initial_value() {
    let mut compiler = Compiler::with_ambient_occlusion_hook();
    for (shader, extra) in MATERIALS {
        let mut defs = extra.to_vec();
        defs.push(DEF);
        let compiled = compiler.compile(shader, &defs);
        let module = &compiled.module;
        let output = module
            .types
            .iter()
            .find(|(_, t)| {
                t.name.as_deref().is_some_and(|n| n.contains("FragmentOutput"))
                    && matches!(&t.inner, naga::TypeInner::Struct { members, .. } if members.iter().any(|m| m.name.as_deref().is_some_and(|n| n.contains("nvf_surface_0"))))
            })
            .map(|(h, _)| h)
            .unwrap_or_else(|| panic!("{shader} {defs:?}: the forward FragmentOutput with the buffer's member"));
        // A local's initial value is an expression of its own function.
        let locals: Vec<(&naga::Function, &naga::LocalVariable)> = module
            .functions
            .iter()
            .map(|(_, f)| f)
            .chain(module.entry_points.iter().map(|e| &e.function))
            .flat_map(|f| f.local_variables.iter().map(move |(_, l)| (f, l)))
            .filter(|(_, l)| l.ty == output)
            .collect();
        assert!(!locals.is_empty(), "{shader} {defs:?}: a local FragmentOutput");
        for (function, local) in locals {
            let zero = match local.init {
                None => true,
                Some(init) => matches!(function.expressions[init], naga::Expression::ZeroValue(_)),
            };
            assert!(zero, "{shader} {defs:?}: {:?} starts with a value", local.name);
        }
    }
}

/// A fragment that sets the colour alone, as every material does in this slice.
const UNWRITTEN: &str = "
struct FragmentOutput {
    @location(0) color: vec4<f32>,
    @location(1) nvf_surface_0: vec4<f32>,
}

@fragment
fn fragment(@builtin(position) position: vec4<f32>) -> FragmentOutput {
    var out: FragmentOutput;
    out.color = vec4<f32>(position.xy, 0.0, 1.0);
    return out;
}
";

fn unwritten() -> (naga::Module, naga::valid::ModuleInfo) {
    let module = naga::front::wgsl::parse_str(UNWRITTEN).expect("the test shader parses");
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::default())
        .validate(&module)
        .expect("the test shader validates");
    (module, info)
}

#[test]
fn fragment_output_zero_initialised_per_backend() {
    let (module, info) = unwritten();
    let local = module.entry_points[0].function.local_variables.iter().next().expect("the local `out`").1;
    assert!(local.init.is_none(), "the WGSL front end gives `var out: FragmentOutput;` no value: the back ends choose");

    // SPIR-V: the function's variable is declared with an OpConstantNull initialiser, and
    // location 1 is an output.
    let options = naga::back::spv::Options::default();
    let pipeline = naga::back::spv::PipelineOptions { shader_stage: naga::ShaderStage::Fragment, entry_point: "fragment".into() };
    let words = naga::back::spv::write_vec(&module, &info, &options, Some(&pipeline)).expect("SPIR-V");
    let mut at = 5; // the header
    let (mut nulls, mut function_variables, mut location_1) = (Vec::new(), Vec::new(), false);
    while at < words.len() {
        let count = (words[at] >> 16) as usize;
        let opcode = words[at] & 0xffff;
        let operands = &words[at + 1..at + count];
        match opcode {
            // OpConstantNull: result type, result id.
            46 => nulls.push(operands[1]),
            // OpVariable: result type, result id, storage class, initialiser (optional).
            59 if operands[2] == 7 => function_variables.push(operands.get(3).copied()),
            // OpDecorate <id> Location 1.
            71 if operands.get(1..3) == Some(&[30, 1][..]) => location_1 = true,
            _ => {}
        }
        at += count.max(1);
    }
    assert!(!function_variables.is_empty(), "SPIR-V: a function variable for `out`");
    for init in &function_variables {
        assert!(init.is_some_and(|id| nulls.contains(&id)), "SPIR-V: a function variable without a null initialiser: {function_variables:?}");
    }
    assert!(location_1, "SPIR-V: location 1 is written");

    // HLSL: `FragmentOutput out = (FragmentOutput)0;`, and the second render target is written.
    let mut hlsl = String::new();
    let options = naga::back::hlsl::Options::default();
    let pipeline = naga::back::hlsl::PipelineOptions { entry_point: Some((naga::ShaderStage::Fragment, "fragment".into())) };
    naga::back::hlsl::Writer::new(&mut hlsl, &options, &pipeline).write(&module, &info, None).expect("HLSL");
    assert!(hlsl.lines().any(|l| l.contains("FragmentOutput ") && l.trim_end().ends_with("= (FragmentOutput)0;")), "HLSL:\n{hlsl}");
    assert!(hlsl.contains("SV_Target1"), "HLSL:\n{hlsl}");

    // MSL: `FragmentOutput out = {};` (value-initialised: zero), and colour attachment 1.
    let options = naga::back::msl::Options::default();
    let pipeline = naga::back::msl::PipelineOptions { entry_point: Some((naga::ShaderStage::Fragment, "fragment".into())), ..Default::default() };
    let (msl, _) = naga::back::msl::write_string(&module, &info, &options, &pipeline).expect("MSL");
    assert!(msl.lines().any(|l| l.contains("FragmentOutput ") && l.trim_end().ends_with("= {};")), "MSL:\n{msl}");
    assert!(msl.contains("[[color(1)]]"), "MSL:\n{msl}");
}
