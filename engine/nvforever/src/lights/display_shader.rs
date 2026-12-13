//! Production PBR source preparation shared by LightsPlugin and CPU shader checks.

/// Bevy's attenuation: windowed inverse square [observed: bevy_pbr 0.20.1].
pub(crate) const BEVY_ATTENUATION: &str = "return getRangeFalloff(distanceSquare, inverseRangeSquared) * 1.0 / max(distanceSquare, 0.0001);";

/// The game's attenuation: 1 − (d / radius)², clamped [hypothesis: shape to calibrate
/// against in-game captures; the LIGH falloff exponent, 1 for most lights, is not used].
pub(crate) const GAME_ATTENUATION: &str = "return saturate(1.0 - distanceSquare * inverseRangeSquared);";

/// Physical windowed inverse-square attenuation (the Physical lighting row): Frostbite/Karis
/// $1/d^2$ falloff with finite bulb core radius $(0.30 R)$ and $(1 - (d/R)^4)_+^2$ edge
/// windowing, normalized so $d \approx 0.35 R$ matches room-scale luminaire calibration.
pub(crate) const PHYSICAL_ATTENUATION: &str = "let u = distanceSquare * inverseRangeSquared;\n    let w = saturate(1.0 - u * u);\n    return (w * w) * (0.22 / (u + 0.09));";

/// Desktop Filament perceptual roughness floor (the Physical lighting row) replacing mobile `0.089`.
const ROUGHNESS_FLOOR_EDIT: (&str, &str) = (
    "    let clampedPerceptualRoughness = clamp(perceptualRoughness, 0.089, 1.0);",
    "    let clampedPerceptualRoughness = clamp(perceptualRoughness, 0.045, 1.0);",
);

/// The Fresnel factor of direct lights' isotropic highlight in a world view stays at F0
/// in display-value lighting (`lights.rs`).
pub(crate) const FRESNEL_EDIT: (&str, &str) = (
    "    let F = fresnel(F0, LdotH);",
    "    // NVForever (nvforever lights.rs FRESNEL_EDIT): F = F0 in a world view.
    let F = select(fresnel(F0, LdotH), F0, view_bindings::lights.ambient_color.a < 0.0);",
);

/// Bevy's point and directional lights convert display-space light colour uniforms into linear
/// light in world views.
pub(crate) const SPECULAR_EDITS: [(&str, &str); 3] = [
    (
        "fn getDistanceAttenuation(",
        "// NVForever (nvforever lights.rs SPECULAR_EDITS): a light's colour uniform as linear light;
// in a world view it holds display values (scaled by pi and the light unit).
fn nvf_light_colour(c: vec3<f32>) -> vec3<f32> {
    if view_bindings::lights.ambient_color.a >= 0.0 {
        return c;
    }
    let k = view_bindings::view.exposure / PI;
    return pow(max(c * k, vec3(0.0)), vec3(2.2)) / k;
}

fn getDistanceAttenuation(",
    ),
    (
        "    return color_times_NdotL * (*light).color_inverse_square_range.rgb *
        rangeAttenuation * texture_sample;",
        "    return color_times_NdotL * nvf_light_colour((*light).color_inverse_square_range.rgb) *
        rangeAttenuation * texture_sample;",
    ),
    ("color *= (*light).color.rgb * texture_sample;", "color *= nvf_light_colour((*light).color.rgb) * texture_sample;"),
];

/// Exact IEC 61966-2-1 HDR-preserving sRGB decode for physical PBR clustered light
/// uniforms (the Physical lighting row); directional lights receive pure linear RGB directly.
const PHYSICAL_SPECULAR_EDITS: [(&str, &str); 2] = [
    (
        "fn getDistanceAttenuation(",
        "// NVForever (nvforever lights.rs PHYSICAL_SPECULAR_EDITS): the sRGB decode, kept above 1.
// nvf_display_to_linear is the display-value sum's own (pbr_functions.wesl), put here by
// `lighting_patched`; pbr_functions' physical helpers read nvf_srgb_to_linear_hdr from here.
NVF_DISPLAY_TO_LINEAR
fn nvf_srgb_to_linear_hdr(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3(0.0));
    let m = max(max(x.r, max(x.g, x.b)), 1.0);
    return nvf_display_to_linear(x / m) * m;
}

fn nvf_light_colour(c: vec3<f32>) -> vec3<f32> {
    if view_bindings::lights.ambient_color.a >= 0.0 {
        return c;
    }
    let k = view_bindings::view.exposure / PI;
    return nvf_srgb_to_linear_hdr(c * k) / k;
}

fn getDistanceAttenuation(",
    ),
    (
        "    return color_times_NdotL * (*light).color_inverse_square_range.rgb *
        rangeAttenuation * texture_sample;",
        "    return color_times_NdotL * (nvf_light_colour((*light).color_inverse_square_range.rgb) * 1.10) *
        rangeAttenuation * texture_sample;",
    ),
];

const OREN_NAYAR_FN: &str = "/// Single-scattering directional albedo factor G(mu) for OpenPBR EON (Portsmith JCGT 2025).
fn nvf_eon_G(mu: f32) -> f32 {
    let x = 1.0 - saturate(mu);
    return x * (0.0571085289 + x * (0.491881867 + x * (-0.332181442 + x * 0.0714429953)));
}

/// Directional dielectric specular albedo E_spec from a precomputed F_AB(r, mu) pair.
fn nvf_dielectric_E_from_fab(F0: vec3<f32>, fab: vec2<f32>) -> vec3<f32> {
    let Fss = F0 * fab.x + vec3(fab.y);
    let Ems = max(1.0 - (fab.x + fab.y), 0.0);
    let Favg = F0 + (vec3(1.0) - F0) * (1.0 / 21.0);
    let Fms = Fss * Favg / max(vec3(1.0) - Ems * Favg, vec3(1e-4)) * Ems;
    return min(Fss + Fms, vec3(0.999));
}

/// Directional dielectric specular albedo E_spec(mu) including GGX multiscatter.
fn nvf_dielectric_E(F0: vec3<f32>, perceptual_roughness: f32, mu: f32) -> vec3<f32> {
    return nvf_dielectric_E_from_fab(F0, F_AB(perceptual_roughness, max(mu, 0.0001)));
}

/// 3-point Gauss-Legendre on mu in [0, 1] for 2*mu*E_spec(mu).
fn nvf_eon_spec_avg(F0_dielectric: vec3<f32>, r: f32) -> vec3<f32> {
    return (5.0 / 18.0) * (2.0 * 0.11270167) * nvf_dielectric_E(F0_dielectric, r, 0.11270167)
        + (8.0 / 18.0) * (2.0 * 0.5) * nvf_dielectric_E(F0_dielectric, r, 0.5)
        + (5.0 / 18.0) * (2.0 * 0.88729833) * nvf_dielectric_E(F0_dielectric, r, 0.88729833);
}

/// View-invariant EON dielectric transmission scale `(1 - E_spec_o) / max(1 - E_spec_avg, 1e-4)`
/// computed once per fragment before the light loops, reusing the already-computed `F_ab` [design].
fn nvf_eon_precompute(F0_dielectric: vec3<f32>, perceptual_roughness: f32, F_ab: vec2<f32>) -> vec3<f32> {
    let r = saturate(perceptual_roughness);
    let E_spec_o = nvf_dielectric_E_from_fab(F0_dielectric, F_ab);
    let E_spec_avg = nvf_eon_spec_avg(F0_dielectric, r);
    return (vec3(1.0) - E_spec_o) / max(vec3(1.0) - E_spec_avg, vec3(1e-4));
}

/// OpenPBR / Blender 4.3+ Energy-Conserving Oren-Nayar (EON) diffuse BRDF
/// coupled with reciprocal multi-scatter dielectric Fresnel transmission.
fn nvf_diffuse_brdf_with_eon(
    diffuse_color: vec3<f32>,
    perceptual_roughness: f32,
    roughness: f32,
    F0_dielectric: vec3<f32>,
    NdotV_in: f32,
    NdotL_in: f32,
    NdotH: f32,
    LdotH: f32,
    eon_o_over_avg: vec3<f32>,
) -> vec3<f32> {
    let r = saturate(perceptual_roughness);
    let NdotV = max(NdotV_in, 0.0001);
    let NdotL = max(NdotL_in, 0.0001);

    // Fujii-improved qualitative Oren-Nayar single-scatter (trig-free via V.L = 2*(L.H)^2 - 1).
    let VdotL = clamp(2.0 * LdotH * LdotH - 1.0, -1.0, 1.0);
    let s = VdotL - NdotL * NdotV;
    let t = select(1.0, 1.0 / max(NdotL, NdotV), s > 0.0);
    let c1 = 0.28779341; // 1/2 - 2/(3*pi)
    let c2 = 0.07248821; // 2/3 - 28/(15*pi)
    let AF = 1.0 / (1.0 + c1 * r);
    let f_ss = diffuse_color * (AF * (1.0 + r * s * t) * (1.0 / PI));

    // Analytic multi-scattering interreflection bounce (Portsmith JCGT 2025 / OpenPBR).
    let E_i = AF * (1.0 + r * nvf_eon_G(NdotL));
    let E_o = AF * (1.0 + r * nvf_eon_G(NdotV));
    let E_avg = AF * (1.0 + r * c2);
    let rho = saturate(diffuse_color);
    let rho_ms = (rho * rho * E_avg) / max(vec3(1.0) - rho * (1.0 - E_avg), vec3(1e-5));
    let ms_factor = select(0.0, (1.0 - E_i) * (1.0 - E_o) / max(1.0 - E_avg, 1e-5), r > 1e-5);
    let f_eon = f_ss + rho_ms * (ms_factor * (1.0 / PI));

    // Opaque base lighting has the per-fragment factor. Skin, hair and
    // transmissive inputs use their own F0, roughness and view cosine.
    let E_spec_i = nvf_dielectric_E(F0_dielectric, r, NdotL);
    if eon_o_over_avg.x > 0.0 {
        return f_eon * ((vec3(1.0) - E_spec_i) * eon_o_over_avg);
    }
    let E_spec_o = nvf_dielectric_E(F0_dielectric, r, NdotV);
    let E_spec_avg = nvf_eon_spec_avg(F0_dielectric, r);
    let T_d = ((vec3(1.0) - E_spec_i) * (vec3(1.0) - E_spec_o)) / max(vec3(1.0) - E_spec_avg, vec3(1e-4));
    return f_eon * T_d;
}

fn nvf_diffuse_brdf(
    diffuse_color: vec3<f32>,
    perceptual_roughness: f32,
    roughness: f32,
    F0_dielectric: vec3<f32>,
    NdotV_in: f32,
    NdotL_in: f32,
    NdotH: f32,
    LdotH: f32,
) -> vec3<f32> {
    return nvf_diffuse_brdf_with_eon(
        diffuse_color, perceptual_roughness, roughness, F0_dielectric,
        NdotV_in, NdotL_in, NdotH, LdotH, vec3(0.0),
    );
}

fn Fd_OrenNayar(
    input: ptr<function, LightingInput>,
    derived_input: ptr<function, DerivedLightingInput>,
    diffuse_color: vec3<f32>,
) -> vec3<f32> {
    return nvf_diffuse_brdf_with_eon(
        diffuse_color,
        (*input).layers[LAYER_BASE].perceptual_roughness,
        (*input).layers[LAYER_BASE].roughness,
        (*input).F0_dielectric,
        (*input).layers[LAYER_BASE].NdotV,
        (*derived_input).NdotL,
        (*derived_input).NdotH,
        (*derived_input).LdotH,
        (*input).nvf_eon_o_over_avg,
    );
}

";

const ENV_BRDF_ANCHOR: &str = "fn EnvBRDFApprox(";
const BURLEY_CALL: &str = "        diffuse = diffuse_color * Fd_Burley(input, &derived_input);";
const OREN_NAYAR_CALL: &str = "        // NVForever (NVF_PHYSICAL_PBR): Energy-Conserving Oren-Nayar (EON) with reciprocal dielectric coupling.
        diffuse = Fd_OrenNayar(input, &derived_input, diffuse_color);";

/// `pbr_lighting.wesl` with `Fd_OrenNayar` (EON + reciprocal dielectric coupling) added after
/// `F_AB` and both `Fd_Burley` call sites (`point_light` and `directional_light`) swapped to it.
pub(crate) fn oren_nayar_patched(source: &str) -> Option<String> {
    if source.matches(ENV_BRDF_ANCHOR).count() != 1 || source.matches(BURLEY_CALL).count() != 2 {
        return None;
    }
    let at = source.find(ENV_BRDF_ANCHOR)?;
    let mut out = String::with_capacity(source.len() + OREN_NAYAR_FN.len() + 256);
    out.push_str(&source[..at]);
    out.push_str(OREN_NAYAR_FN);
    out.push_str(&source[at..]);
    Some(out.replace(BURLEY_CALL, OREN_NAYAR_CALL))
}

/// Patches `bevy_pbr/render/pbr_lighting.wesl` for either physical PBR (`physical = true`)
/// or display-value lighting (`physical = false`). Shared by `lights::tests` and
/// `nvf-shader-tests`.
#[allow(dead_code)]
pub(crate) fn lighting_patched(source: &str, physical: bool) -> Option<String> {
    let source = unix_lines(source);
    if !source.contains(BEVY_ATTENUATION) {
        return None;
    }
    let attenuation = if physical { PHYSICAL_ATTENUATION } else { GAME_ATTENUATION };
    let mut patched = source.replace(BEVY_ATTENUATION, attenuation);
    let edits: &[(&str, &str)] = if physical { &PHYSICAL_SPECULAR_EDITS } else { &SPECULAR_EDITS };
    if !edits.iter().all(|(from, _)| patched.matches(from).count() == 1) {
        return None;
    }
    for (from, to) in edits {
        patched = patched.replace(from, to);
    }
    if physical {
        patched = patched.replace("NVF_DISPLAY_TO_LINEAR\n", DISPLAY_TO_LINEAR_FN);
        if patched.matches(ROUGHNESS_FLOOR_EDIT.0).count() != 1 {
            return None;
        }
        patched = patched.replace(ROUGHNESS_FLOOR_EDIT.0, ROUGHNESS_FLOOR_EDIT.1);
        oren_nayar_patched(&patched)
    } else {
        if patched.matches(FRESNEL_EDIT.0).count() != 1 {
            return None;
        }
        Some(patched.replace(FRESNEL_EDIT.0, FRESNEL_EDIT.1))
    }
}

/// Diffuse and specular scales applied to the player's flashlight (`flashlight.rs`), spot
/// or point, with shadows or without, on first-person shapes (`FIRST_PERSON_DEPTH`: arms,
/// held weapon, Pip-Boy) [design, #3121, #3280]. The shader knows the flashlight by Bevy's
/// lightmapped-diffuse flag, which only the flashlight clears (`flashlight::made`; NVForever
/// draws no lightmaps). World geometry, third-person body/weapon (`BODY_LAYER`), and the
/// world's lights (`LIGH`) keep 1.0.
pub const FIRST_PERSON_FLASHLIGHT_DIFFUSE: f32 = 0.15;
pub const FIRST_PERSON_FLASHLIGHT_SPECULAR: f32 = 0.10;

/// CPU mirror of the diffuse scale `nvf_first_person_diffuse` gives a point or spot light.
#[cfg_attr(not(test), allow(dead_code))]
pub const fn flashlight_display_scale(first_person: bool, flashlight: bool) -> f32 {
    if first_person && flashlight { FIRST_PERSON_FLASHLIGHT_DIFFUSE } else { 1.0 }
}

/// CPU mirror of the specular scale `nvf_apply_pbr_lighting` gives a point or spot light.
#[cfg_attr(not(test), allow(dead_code))]
pub const fn flashlight_specular_scale(first_person: bool, flashlight: bool) -> f32 {
    if first_person && flashlight { FIRST_PERSON_FLASHLIGHT_SPECULAR } else { 1.0 }
}

/// The display-value lighting sum (docs/spec-notes/world.md §8 "Light on surfaces in
/// display values") [hypothesis, fitted to the original's frames] and Physical lighting's
/// light loop are hooks in the vendored `bevy_pbr/render/pbr_functions.wesl` under
/// `NVF_LIGHTS_DISPLAY` and `NVF_LIGHTS_PHYSICAL` (lights.rs `pbr_functions_defs`; #6219).
/// The game adds its lights as display values (colour bytes / 255) — ambient + Σ sun and
/// lights × fade × attenuation × N·L — and multiplies the texture by the sum, where Bevy adds
/// linear light. In a world view (marked by a negative ambient alpha,
/// `lights::display_ambient`) the hooked `apply_pbr_lighting` leaves Bevy's diffuse terms out
/// (diffuse colour 0 for the lights and the ambient light, so only their specular parts stay),
/// forms the sum from the same lights' colours, which hold display values there
/// (`lights::display_color`), and adds, as light, the linear colour of the diffuse colour's
/// display value × the sum, held to 1: both ways by the sRGB curve, the one the texture was
/// read through and the frame is shown through, so the shown value is that product. (Until
/// 2026-11-25 it added diffuse colour × sum^2.2. A 2.2 power and the sRGB curve part ways in
/// the dark: a floor of display value 0.4 under an interior's ambient of 40 / 255 was shown as
/// 8 / 255 where the product is 16 / 255, world.md §8 "Dark values of the sum".) Views without
/// the mark (the minigame views) keep Bevy's sum. `nvf_apply_pbr_lighting` takes weights for
/// the ambient and the direct part of the sum (grass.wesl); `apply_pbr_lighting` is it with
/// weights 1.
///
/// The sum's `nvf_display_to_linear`, which `pbr_lighting` takes too ([`lighting_patched`]:
/// Physical lighting's light colours and ambient read it there, prepass shaders included, so
/// without the `PREPASS_FRAGMENT` gate it has in `pbr_functions`). A test keeps it the same
/// as the vendored file's.
pub(crate) const DISPLAY_TO_LINEAR_FN: &str = "fn nvf_display_to_linear(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3(0.0));
    return select(pow((x + 0.055) / 1.055, vec3(2.4)), x / 12.92, x <= vec3(0.04045));
}
";

/// Bevy's shader text with Windows line ends made `\n`: the patches' anchors are written
/// with `\n`. A checkout with git's `core.autocrlf` gave the bevy_pbr vendored until #939
/// `\r\n` (issue #946: no patch matched, so grass lost `nvf_apply_pbr_lighting`); Bevy
/// now comes from crates.io as published, and this stays as a guard for any patched copy.
pub fn unix_lines(source: &str) -> String {
    source.replace("\r\n", "\n")
}
