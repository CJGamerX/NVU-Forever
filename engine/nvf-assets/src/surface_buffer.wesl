// The thin surface buffer's encoding (#6151, slice S2; nvforever surface_buffer.rs,
// docs/design/graphics-enhanced.md §3.28) [design]: NVForever's own, not a fact about the
// original. Written by the NIF main pass (nif_material.wesl), read by nvforever's passes
// (surface_buffer_view.wesl, surface_buffer_count.wesl, and the reflection pass of a later
// slice). Every target is cleared to 0 each frame, and 0 means "no data" in each.
//
// Target 0, `nvf_surface_0` (Rgb10a2Unorm):
// - r, g: the world-space normal the forward shading lit with (pbr_input.N), octahedral
//   (Cigolle et al. 2014, "A Survey of Efficient Representations for Independent Unit
//   Vectors", JCGT 3(2)), each axis from [-1, 1] to [0, 1]: 10 + 10 bits.
// - b: the perceptual roughness the forward shading used (0 to 1): 10 bits.
// - a: the mark (2 bits, k / 3): which cube the forward shading reflected there. 0 nothing
//   written (no data: the normal and roughness mean nothing); [`MARK_VIEW_CUBE`] the view's
//   reflection cube alone; [`MARK_PROBES`] Bevy's light-probe lookup with room probes in the
//   view (the view's cube, or a room probe whose box holds the fragment blended over it); 3 is
//   kept for a later writer (the sky's diffuse cube along the reflection, which Physical
//   lighting's pairing gives the materials that are not authored).
//
// Target 1, `nvf_surface_1` (Rgba8Unorm):
// - r, g, b: the square root of W, the factor the forward shading multiplied the cube's
//   radiance by on its way into the picture (before the view's exposure): its split-sum
//   weight, the fragment's specular occlusion (the authored mark, the ORM's occlusion, the
//   mesh's share) and the fog's share (`nvf_surface_fog_slope`). The square root gives a dielectric's
//   F0 = 0.04 about 51 steps instead of 10. Squared back, W.
// - a: 0, kept.

const MARK_NONE: u32 = 0u;
const MARK_VIEW_CUBE: u32 = 1u;
const MARK_PROBES: u32 = 2u;

// The sign of each axis, 1 for 0.
fn nvf_surface_sign(v: vec2<f32>) -> vec2<f32> {
    return select(vec2(-1.0), vec2(1.0), v >= vec2(0.0));
}

// A unit vector to [0, 1]^2.
fn nvf_surface_encode_normal(n: vec3<f32>) -> vec2<f32> {
    let p = n.xy / max(abs(n.x) + abs(n.y) + abs(n.z), 1e-6);
    let folded = select((1.0 - abs(p.yx)) * nvf_surface_sign(p), p, n.z >= 0.0);
    return saturate(folded * 0.5 + 0.5);
}

// [0, 1]^2 back to a unit vector.
fn nvf_surface_decode_normal(e: vec2<f32>) -> vec3<f32> {
    let f = e * 2.0 - 1.0;
    let z = 1.0 - abs(f.x) - abs(f.y);
    let t = saturate(-z);
    return normalize(vec3(f - t * nvf_surface_sign(f), z));
}

// Target 0's value.
fn nvf_surface_0(n: vec3<f32>, perceptual_roughness: f32, mark: u32) -> vec4<f32> {
    return vec4(nvf_surface_encode_normal(n), saturate(perceptual_roughness), f32(min(mark, 3u)) / 3.0);
}

// Target 1's value for a weight W.
fn nvf_surface_1(w: vec3<f32>) -> vec4<f32> {
    return vec4(sqrt(saturate(w)), 0.0);
}

// The mark of target 0's value.
fn nvf_surface_mark(t0: vec4<f32>) -> u32 {
    return u32(round(saturate(t0.a) * 3.0));
}

// W of target 1's value.
fn nvf_surface_weight(t1: vec4<f32>) -> vec3<f32> {
    return t1.rgb * t1.rgb;
}

// The fog's share of W (the writer, nif_material.wesl) [design]: the slope, per channel, of
// the post-lighting step F at the pixel's own pre-fog colour c, since the reader adds W times
// a change of the cube's light to the fogged picture. Indoors the step mixes in linear light
// and its slope is the same everywhere (F(1) - F(0)); outdoors the game's fog mixes in display
// values (nvforever fog.rs) and the aerial perspective adds per-channel shares and a clamp
// on luminance, so the slope depends on c: it is taken between two runs of the step, at c
// less and more a half step of 5 % of c, never under FOG_SLOPE_FLOOR (a dark channel's
// points 0 and twice the floor at most), so the two values stay far enough apart for 32-bit
// floats and the slope moves smoothly with c. It is held to [0, 1] as W is stored: near
// black the display-value mix is steeper than 1, and W never adds more than the cube gave.
const FOG_SLOPE_HALF: f32 = 0.05;
const FOG_SLOPE_FLOOR: f32 = 1e-3;

fn nvf_surface_fog_half_step(c: vec3<f32>) -> vec3<f32> {
    return max(max(c, vec3(0.0)) * FOG_SLOPE_HALF, vec3(FOG_SLOPE_FLOOR));
}

// The lower point of the slope.
fn nvf_surface_fog_lo(c: vec3<f32>) -> vec3<f32> {
    return max(max(c, vec3(0.0)) - nvf_surface_fog_half_step(c), vec3(0.0));
}

// The upper point of the slope.
fn nvf_surface_fog_hi(c: vec3<f32>) -> vec3<f32> {
    return max(c, vec3(0.0)) + nvf_surface_fog_half_step(c);
}

// The slope from the step's values at the two points (at least FOG_SLOPE_FLOOR apart).
fn nvf_surface_fog_slope(f_lo: vec3<f32>, f_hi: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    return saturate((f_hi - f_lo) / (nvf_surface_fog_hi(c) - nvf_surface_fog_lo(c)));
}
