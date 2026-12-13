// The sun visibility's lookups (#6219), shared by the surfaces (sun_visibility.wesl) and the
// light in the air (medium_air_grid.wesl), so the two read the terrain shadow map, the Cloud
// shadows image and the light volume's optical depth with the very same constants and
// formulas. Each caller passes its own bindings and its uniform's fields (the same layout in
// both: sun_visibility.rs `SunVisibilityUniform`, medium_air_grid.rs `AirUniform`). No
// bindings, no imports and no conditions of its own.

// Terrain receiver constants (sun_visibility.rs mirrors each; docs/design/terrain-shadows.md
// "T2: the receivers") [engineering choices]:
// the penumbra's height per unit of caster distance, about the sun's apparent diameter
// (0.53 degrees, 0.0093 rad) rounded;
const NVF_TERRAIN_PENUMBRA: f32 = 0.01;
// the least penumbra height, in texels of the map (a quarter texel, 64 units at 256);
const NVF_TERRAIN_SOFT_MIN: f32 = 0.25;
// the height S falls over this many texels along the light, added to the penumbra so the
// texel grid does not show as stair steps;
const NVF_TERRAIN_SOFT_TEXELS: f32 = 0.5;
// the most tan(elevation) that term takes (at a high sun the band would otherwise grow
// past a texel's fall);
const NVF_TERRAIN_TAN_MAX: f32 = 1.0;
// the receiver's bias: this many times the ground's relief around it (B), plus a constant
// (world units);
const NVF_TERRAIN_BIAS_RELIEF: f32 = 2.0;
const NVF_TERRAIN_BIAS_MIN: f32 = 16.0;
// T fades to 1 over this many texels at the map's edge.
const NVF_TERRAIN_EDGE_TEXELS: f32 = 4.0;

// How lit a receiver at height y (bias included) is against one texel `s` of the map (R the
// shadow height, G the caster's distance), with `extra` added to the penumbra: lit at and
// above S, in full shadow a penumbra's height under it, smooth between. Where nothing casts
// S is -1e30 and the result is 1 (the penumbra is never 0, so no division by zero).
fn nvf_terrain_lit(s: vec4<f32>, y: f32, extra: f32, texel: f32) -> f32 {
    let band = max(s.g * NVF_TERRAIN_PENUMBRA, NVF_TERRAIN_SOFT_MIN * texel) + extra;
    let t = saturate((y - s.r) / band + 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// T from a published map: the terrain's visibility of the light at P, the light from L (unit,
// towards the light); `map` the terrain shadow-height map (terrain_shadows.rs: R the shadow
// height S, G the caster's horizontal distance, B the ground's relief around the texel; read
// with textureLoad only), `uv` world xz to the map's uv (xy scale, zw offset), `texel` its
// texel size (world units), `side` its side (texels).
// The map is read at the four texels around P (indices clamped to the map) and the four
// comparisons are filtered bilinearly, never S itself (S jumps by hundreds of units at a
// shadow's end). The receiver is lifted by a bias of NVF_TERRAIN_BIAS_RELIEF times the
// ground's relief there (B, bilinear) plus NVF_TERRAIN_BIAS_MIN, against the map's
// max-per-texel heights on slopes; a heuristic, not an error bound (it can lift a receiver on
// terraced ground out of a real shadow, and B is 0 for relief inside a texel between equal
// maxima: terrain_shadows.wesl `relief`). Outside the map T = 1, and it fades to 1 over the
// last NVF_TERRAIN_EDGE_TEXELS texels; invalid texels hold S = -1e30 and shade nothing.
fn nvf_terrain_map_visibility(map: texture_2d<f32>, uv: vec4<f32>, texel: f32, side: f32, P: vec3<f32>, L: vec3<f32>) -> f32 {
    // Texel-space position: texel (i, j) spans [i, i + 1] x [j, j + 1].
    let x = (P.xz * uv.xy + uv.zw) * side;
    let inside = min(min(x.x, side - x.x), min(x.y, side - x.y));
    let e = saturate(inside / NVF_TERRAIN_EDGE_TEXELS);
    let edge = e * e * (3.0 - 2.0 * e);
    if edge <= 0.0 {
        return 1.0;
    }
    // The four texel centres around x, their indices held inside the map.
    let c = x - vec2<f32>(0.5, 0.5);
    let base = floor(c);
    let f = c - base;
    let last = vec2<i32>(i32(side) - 1, i32(side) - 1);
    let i0 = clamp(vec2<i32>(base), vec2<i32>(0, 0), last);
    let i1 = clamp(vec2<i32>(base) + vec2<i32>(1, 1), vec2<i32>(0, 0), last);
    let t00 = textureLoad(map, i0, 0);
    let t10 = textureLoad(map, vec2<i32>(i1.x, i0.y), 0);
    let t01 = textureLoad(map, vec2<i32>(i0.x, i1.y), 0);
    let t11 = textureLoad(map, i1, 0);
    let w00 = (1.0 - f.x) * (1.0 - f.y);
    let w10 = f.x * (1.0 - f.y);
    let w01 = (1.0 - f.x) * f.y;
    let w11 = f.x * f.y;
    let relief = w00 * t00.b + w10 * t10.b + w01 * t01.b + w11 * t11.b;
    let y = P.y + NVF_TERRAIN_BIAS_MIN + NVF_TERRAIN_BIAS_RELIEF * relief;
    let tan_e = clamp(L.y / max(length(L.xz), 1.0e-4), 0.0, NVF_TERRAIN_TAN_MAX);
    let extra = NVF_TERRAIN_SOFT_TEXELS * texel * tan_e;
    let lit = w00 * nvf_terrain_lit(t00, y, extra, texel)
        + w10 * nvf_terrain_lit(t10, y, extra, texel)
        + w01 * nvf_terrain_lit(t01, y, extra, texel)
        + w11 * nvf_terrain_lit(t11, y, extra, texel);
    return mix(1.0, lit, edge);
}

// K from the weather's layers (the Cloud shadows image): the share of the light the clouds let
// through to P, the light coming from L (unit, towards the light); `image` the transmittance
// (R: 1 clear, 0 opaque) read with `image_sampler` (repeat-wrapped), `uv` world xz to its uv (xy
// scale, zw offset), `cloud` x the plane's height, y the strength (0 no shadow, 1 the image's
// full transmittance), z, w the sine of the light's elevation from which the shadow starts and
// at which it is whole. The ray from P along L meets the cloud plane; the transmittance there,
// weakened by the strength, is K. A receiver at or above the plane, or a light too low (its
// elevation's sine at most cloud.z), has no cloud shadow; between cloud.z and cloud.w the
// shadow fades in, so the hit point does not run off to infinity at the horizon
// [engineering choice].
fn nvf_cloud_image_transmittance(image: texture_2d<f32>, image_sampler: sampler, uv: vec4<f32>, cloud: vec4<f32>, P: vec3<f32>, L: vec3<f32>) -> f32 {
    let height = cloud.x;
    let up = L.y;
    if up <= cloud.z || P.y >= height {
        return 1.0;
    }
    let hit = P.xz + L.xz * ((height - P.y) / up);
    let at = hit * uv.xy + uv.zw;
    let transmittance = textureSampleLevel(image, image_sampler, at, 0.0).r;
    let k = saturate(1.0 - cloud.y * (1.0 - transmittance));
    return mix(1.0, k, smoothstep(cloud.z, cloud.w, up));
}

// K from the volumetric clouds' light volume where it has data, before the covered share is
// taken: the transmittance exp(-depth) of the optical depth toward the light (the reader's,
// light_volume_reader.wesl `lvr_optical_depth`), weakened by `strength` and faded in over the
// low-sun band from `start` to `whole` (the sine of the light's elevation, `up`).
fn nvf_cloud_volume_transmittance(depth: f32, strength: f32, start: f32, whole: f32, up: f32) -> f32 {
    let k = saturate(1.0 - strength * (1.0 - exp(-depth)));
    return mix(1.0, k, smoothstep(start, whole, up));
}
