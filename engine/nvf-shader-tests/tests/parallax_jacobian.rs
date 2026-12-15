//! #8261: the parallax UV Jacobian's position derivatives come from the camera-relative
//! rebuild (`pbr_fragment.wesl` `parallax_camera_relative_position`) in the forward pass and
//! the prepass alike, called at the top level of `pbr_input_from_standard_material` (uniform
//! control flow); a forward decal and a depth-clamping pass keep `in.world_position`. Composed
//! through Bevy's cache and validated with Naga (support/mod.rs).

mod support;
use support::{Compiled, Compiler};

/// A prepass fragment that calls the shared material input, as the deferred pass does
/// (pbr.wesl under PREPASS_PIPELINE), without the deferred writer's own outputs.
const PREPASS_CALLER: &str = "import bevy_pbr::prepass::io::VertexOutput;
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    return pbr_input_from_standard_material(in, is_front).material.base_color;
}
";

/// Whether `pbr_input_from_standard_material` calls the rebuild among its own top-level
/// statements (not inside a branch).
fn calls_the_rebuild_at_top_level(compiled: &Compiled) -> bool {
    let named = |name: Option<&String>, needle: &str| name.is_some_and(|n| n.contains(needle));
    let (_, material) = compiled
        .module
        .functions
        .iter()
        .find(|(_, f)| named(f.name.as_ref(), "pbr_input_from_standard_material"))
        .expect("pbr_input_from_standard_material");
    material.body.iter().any(|statement| {
        matches!(statement, naga::Statement::Call { function, .. }
            if named(compiled.module.functions[*function].name.as_ref(), "parallax_camera_relative_position"))
    })
}

#[test]
fn the_jacobian_rebuild_runs_in_forward_and_prepass_but_not_for_decals_or_clamped_depth() {
    let mut compiler = Compiler::new(&[]);
    compiler.register("parallax_jacobian_test/prepass.wesl", PREPASS_CALLER.to_owned());
    // The harness gives VERTEX_UVS, VERTEX_UVS_A and (forward, or a normal/deferred prepass)
    // VERTEX_TANGENTS: every def the capture needs.
    for (shader, extra, rebuild) in [
        ("bevy_pbr/render/pbr.wesl", &[][..], true),
        ("bevy_pbr/render/pbr.wesl", &["FORWARD_DECAL", "DEPTH_PREPASS"][..], false),
        (
            "parallax_jacobian_test/prepass.wesl",
            &["PREPASS_PIPELINE", "NORMAL_PREPASS_OR_DEFERRED_PREPASS", "DEFERRED_PREPASS"][..],
            true,
        ),
        (
            "parallax_jacobian_test/prepass.wesl",
            &[
                "PREPASS_PIPELINE",
                "NORMAL_PREPASS_OR_DEFERRED_PREPASS",
                "UNCLIPPED_DEPTH_ORTHO_EMULATION",
            ][..],
            false,
        ),
    ] {
        let compiled = compiler.compile(shader, extra);
        assert_eq!(
            calls_the_rebuild_at_top_level(&compiled),
            rebuild,
            "{shader} {extra:?}: #8261's camera-relative position for the Jacobian"
        );
    }
}
