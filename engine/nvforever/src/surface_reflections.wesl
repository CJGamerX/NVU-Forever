// Screen-space reflections on authored materials (#6151, slice S3; nvforever
// surface_buffer/reflect.rs, docs/design/graphics-enhanced.md §3.28 "The reader") [design]:
// NVForever's own, not a fact about the original. One full-screen triangle after the opaque
// pass, the surface buffer's first-sample resolve and the skin pass, before the transmissive
// pass, drawn with additive blending into the view's main colour attachment (on a multisampled
// view into every sample of the pixel, so its resolve gains the same amount).
//
// For each pixel the NIF main pass marked (nvf_assets surface_buffer.wesl: a mark above 0, an
// authored material that read the view's reflection cube) with a perceptual roughness under
// `ssr.params.y`: its position from the depth prepass, the view vector reflected about the
// buffer's world normal, a march of the depth prepass along it (`march`), and where it hits, the
// opaque picture there (`opaque`: a copy of the main texture taken just before this pass, the
// samples resolved into it on a multisampled view). What the forward shading added for the cube
// along the same direction (`cube_term`: Bevy's own inputs, environment_map.wesl) is replaced by
// the hit by the same weight:
//
//     picture += trust x W x (hit - cube_term)
//
// with W the buffer's weight squared back (the split-sum weight, the specular occlusion, the
// holes' edge and this pixel's fog transmittance) and cube_term = the cube's radiance x Bevy's
// intensity for the view x the view's exposure, as the forward shading wrote it (the hit is a
// picture value, after the exposure, so the exposure goes with the cube's term). A miss, or a
// pixel the pass leaves out, adds nothing (discarded). Under the self-test (`ssr.flags.x`) the
// hit is replaced by cube_term itself, every pixel of the main pass is drawn and each adds
// exactly zero: the picture must come out bit-for-bit as without the pass
// (surface_reflections_check.wesl counts the pixels that changed).

import bevy_render::view::View;
import bevy_render::maths::quat_rotate;
import nvf_assets::surface_buffer::{nvf_surface_decode_normal, nvf_surface_mark, nvf_surface_weight, MARK_NONE, MARK_PROBES};
import nvf_assets::first_person_depth::FIRST_PERSON_DEPTH_SHARE;

struct Ssr {
    // x: the roughness under which the pass is at full strength, y: the roughness from which it
    // adds nothing (surface_buffer/reflect.rs `ROUGHNESS_FULL`, `ROUGHNESS_NONE`), z: Bevy's
    // intensity for the view's cube (EnvironmentMapLight::intensity, light_probes.intensity_for_view),
    // w: the trust kept where room probes may have been read (mark 2, `PROBE_TRUST`).
    params: vec4<f32>,
    // The view cube's rotation as Bevy hands it to the forward shading (light_probes.view_rotation:
    // the inverse of EnvironmentMapLight::rotation).
    rotation: vec4<f32>,
    // x: 1 under the self-test; y: the cube's smallest specular mip level (its levels - 1, Bevy's
    // smallest_specular_mip_level_for_view).
    flags: vec4<u32>,
}

@group(0) @binding(0) var<uniform> view: View;
@if(MULTISAMPLED) @group(0) @binding(1) var depth: texture_depth_multisampled_2d;
@if(!MULTISAMPLED) @group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var surface_0: texture_2d<f32>;
@group(0) @binding(3) var surface_1: texture_2d<f32>;
@group(0) @binding(4) var opaque: texture_2d<f32>;
@group(0) @binding(5) var cube: texture_cube<f32>;
@group(0) @binding(6) var cube_sampler: sampler;
@group(0) @binding(7) var<uniform> ssr: Ssr;

// The march (surface_buffer/reflect.rs holds the same numbers and tests them): STEPS steps along
// the reflected ray in view space, the first FIRST units long, each GROWTH times the one before
// (about 6,550 units in all), then REFINE halvings of the step that went behind the depth. A
// sample counts as a hit when the ray is behind the depth there by less than THICKNESS_STEP times
// the step plus THICKNESS_UNITS, and only once the ray has been seen in front of the depth.
const STEPS: i32 = 28;
const FIRST: f32 = 8.0;
const GROWTH: f32 = 1.2;
const REFINE: i32 = 4;
const THICKNESS_STEP: f32 = 1.5;
const THICKNESS_UNITS: f32 = 16.0;
// The trust's fades (surface_buffer/reflect.rs `trust`): the hit's distance from the picture's
// edge (in UV), the ray's slope toward the camera (view-space z of the unit direction), the
// share of the march spent and the depth gap at the hit over the thickness.
const EDGE_FADE: f32 = 0.08;
const FACING_START: f32 = 0.2;
const FACING_END: f32 = 0.6;
const MARCH_FADE_START: f32 = 0.6;
const GAP_FADE_START: f32 = 0.5;

// The depth prepass at a pixel (sample 0 on a multisampled view, as every reader takes it).
fn depth_at(p: vec2<i32>) -> f32 {
    return textureLoad(depth, p, 0);
}

// A world surface: not the sky (0) and not the first-person arms and weapon, whose depth is
// squeezed into the nearest share of the range (first_person_depth.wesl; water.wesl's march
// skips them the same way).
fn is_world_depth(d: f32) -> bool {
    return d > 0.0 && d <= 1.0 - FIRST_PERSON_DEPTH_SHARE;
}

// The pixel of the main pass's rectangle under view-space point `p` and its UV in the rectangle.
fn project(p: vec3<f32>) -> vec2<f32> {
    let clip = view.clip_from_view * vec4(p, 1.0);
    let ndc = clip.xy / clip.w;
    return vec2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
}

fn pixel_of(uv: vec2<f32>) -> vec2<i32> {
    let size = view.main_pass_viewport.zw;
    return vec2<i32>(view.main_pass_viewport.xy + clamp(uv * size, vec2(0.0), size - 1.0));
}

// Bevy's conversions, as environment_map.wesl and pbr_lighting.wesl write them (vendored
// bevy_pbr; surface_buffer/reflect.rs tests that their text there is unchanged).
fn perceptual_roughness_to_roughness(perceptual_roughness: f32) -> f32 {
    let clamped = clamp(perceptual_roughness, 0.089, 1.0);
    return clamped * clamped;
}

fn radiance_sample_direction(N: vec3<f32>, R: vec3<f32>, roughness: f32) -> vec3<f32> {
    let smoothness = saturate(1.0 - roughness);
    let lerp_factor = smoothness * (sqrt(smoothness) + roughness);
    return mix(N, R, lerp_factor);
}

// How much to trust a hit (surface_buffer/reflect.rs `trust`, its CPU mirror): `uv` the hit in
// the rectangle, `dz` the ray's view-space z (toward the camera above 0), `spent` the share of
// the march's steps taken, `gap` the depth gap at the hit over the thickness there.
fn trust(uv: vec2<f32>, dz: f32, spent: f32, gap: f32) -> f32 {
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    return smoothstep(0.0, EDGE_FADE, edge)
        * (1.0 - smoothstep(FACING_START, FACING_END, dz))
        * (1.0 - smoothstep(MARCH_FADE_START, 1.0, spent))
        * (1.0 - smoothstep(GAP_FADE_START, 1.0, gap));
}

// The march: from view-space point `o` along unit direction `d`. Returns the opaque picture at the
// hit (as the copy holds it: fogged at the hit's own distance) and in w the trust (0: no hit).
fn march(o: vec3<f32>, d: vec3<f32>) -> vec4<f32> {
    // Reverse infinite z: distance along the view axis = near / depth.
    let near = view.clip_from_view[3][2];
    var t0 = 0.0;
    var t = FIRST;
    var stride = FIRST;
    var seen_front = false;
    for (var i = 0; i < STEPS; i++) {
        let p = o + d * t;
        if p.z >= -near {
            return vec4(0.0);
        }
        let uv = project(p);
        if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) {
            return vec4(0.0);
        }
        let scene = depth_at(pixel_of(uv));
        let ray_z = -p.z;
        // The sky and the first-person shapes are never hit: the ray passes on (behind the gun it
        // finds nothing it can show and so misses).
        let scene_z = select(1.0e9, near / scene, is_world_depth(scene));
        let thickness = stride * THICKNESS_STEP + THICKNESS_UNITS;
        if ray_z <= scene_z {
            seen_front = true;
        } else if seen_front && ray_z - scene_z < thickness {
            var lo = t0;
            var hi = t;
            for (var k = 0; k < REFINE; k++) {
                let m = 0.5 * (lo + hi);
                let pm = o + d * m;
                let sm = depth_at(pixel_of(project(pm)));
                if is_world_depth(sm) && -pm.z > near / sm {
                    hi = m;
                } else {
                    lo = m;
                }
            }
            let ph = o + d * hi;
            let uh = project(ph);
            let ph_pixel = pixel_of(uh);
            let sh = depth_at(ph_pixel);
            let gap = select(1.0, max(-ph.z - near / sh, 0.0) / thickness, is_world_depth(sh));
            let colour = textureLoad(opaque, ph_pixel, 0).rgb;
            return vec4(colour, trust(uh, d.z, f32(i + 1) / f32(STEPS), gap));
        }
        t0 = t;
        stride *= GROWTH;
        t += stride;
    }
    return vec4(0.0);
}

@fragment
fn trace_reflections(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let self_test = ssr.flags.x != 0u;
    let rect_start = view.main_pass_viewport.xy;
    let rect_end = rect_start + view.main_pass_viewport.zw;
    if any(position.xy < rect_start) || any(position.xy >= rect_end) {
        discard;
    }
    let pixel = vec2<i32>(position.xy);
    let t0 = textureLoad(surface_0, pixel, 0);
    let mark = nvf_surface_mark(t0);
    let perceptual_roughness = t0.b;
    let d = depth_at(pixel);
    if mark == MARK_NONE || perceptual_roughness >= ssr.params.y || !is_world_depth(d) {
        // Nothing to trace. The self-test draws it all the same, adding zero, so the blend and
        // the resolve are checked on every pixel.
        if self_test {
            return vec4(0.0);
        }
        discard;
    }
    // The position, normal and view vector the forward shading had, in world space (Bevy's R =
    // reflect(-V, N), pbr_functions.wesl), and the ray in view space for the march.
    let uv = (position.xy - rect_start) / view.main_pass_viewport.zw;
    let ndc = vec2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let o_h = view.view_from_clip * vec4(ndc, d, 1.0);
    let o = o_h.xyz / o_h.w;
    let world = (view.world_from_view * vec4(o, 1.0)).xyz;
    let N = nvf_surface_decode_normal(t0.rg);
    let V = normalize(view.world_position - world);
    let R = reflect(-V, N);
    // The cube's term the forward shading added along this direction: environment_map.wesl's
    // `compute_radiances` for the view's cube (its direction, level and intensity), times the
    // view's exposure (pbr_functions.wesl, the indirect light's).
    var dir = radiance_sample_direction(N, R, perceptual_roughness_to_roughness(perceptual_roughness));
    dir = quat_rotate(ssr.rotation, dir);
    dir.z = -dir.z;
    let level = perceptual_roughness * f32(ssr.flags.y);
    let cube_term = textureSampleLevel(cube, cube_sampler, dir, level).rgb * ssr.params.z * view.exposure;
    let W = nvf_surface_weight(textureLoad(surface_1, pixel, 0));
    let d_view = normalize((view.view_from_world * vec4(R, 0.0)).xyz);
    var amount = 1.0 - smoothstep(ssr.params.x, ssr.params.y, perceptual_roughness);
    // A room probe may have taken the place of the view's cube here (mark 2): the term above is
    // then not exactly what was added, so the change is held back.
    amount *= select(1.0, ssr.params.w, mark == MARK_PROBES);
    var hit = vec4(0.0);
    if d_view.z < FACING_END {
        hit = march(o, d_view);
    }
    var colour = hit.rgb;
    if self_test {
        colour = cube_term;
    } else if hit.a <= 0.0 {
        discard;
    }
    return vec4(amount * hit.a * W * (colour - cube_term), 0.0);
}
