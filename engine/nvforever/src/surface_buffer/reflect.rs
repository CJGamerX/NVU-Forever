//! Screen-space reflections on authored materials (#6151, slice S3, the surface buffer's first
//! reader; docs/design/graphics-enhanced.md §3.28 "The reader") [design]. NVForever's own, not a
//! fact about the original, whose look has no ambient specular (docs/design/layer3.md).
//!
//! - **The row**, Screen-space reflections (experimental) ([`KEY`]), Graphics > Detail and
//!   Distance after Reflections on authored materials: off in every preset (the fork owner's
//!   decision, 2026-12-12), read at the start ([`set_run`], main.rs), greyed while Authored
//!   materials or Reflections on authored materials is off (nvf_settings_layout `NEEDS`), and,
//!   while off, greyed where the adapter cannot draw the buffer's formats with the view's
//!   samples ([`status`]); its note gives the memory it takes at the view's size and samples
//!   ([`note_now`]). On with a cube to reflect ([`running`]), it is what puts the surface buffer
//!   on (surface_buffer.rs `decide`) and it keeps the world view HDR (graphics.rs `apply`).
//! - **The pass** ([`surface_reflections`]; surface_reflections.wesl), on the world camera's view
//!   with the buffer, after the opaque pass, the buffer's first-sample resolve and the skin pass,
//!   before the transmissive pass and FSR's capture of the opaque picture: the main texture is
//!   copied ([`ReflectView::copy`]; on a multisampled view its samples are resolved into the
//!   copy by a pass that draws nothing, as the transmission texture is), then one full-screen
//!   triangle adds `trust x W x (hit - cube term)` to the main colour attachment (additive
//!   blending; on a multisampled view to every sample). The march's numbers, the trust's fades
//!   and their CPU mirror are below ([`trust`], [`amount`]).
//! - **The self-test** ([`SELF_TEST_AID`], builds with `dev-aids`): the hit is replaced by the cube
//!   term, every pixel of the main pass is drawn (adding zero), and a compute pass compares the
//!   picture before and after (surface_reflections_check.wesl); every [`CHECK_EVERY`] seconds one
//!   line says how many pixels changed, which must be 0.

use bevy::camera::MainPassResolutionOverride;
use bevy::core_pipeline::core_3d::NvfSurfaceBuffer;
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::light::EnvironmentMapLight;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::gpu_readback::{ReadbackComplete, ReadbackOnce};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{
    sampler, storage_buffer_sized, texture_2d, texture_cube, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer,
    uniform_buffer_sized,
};
use bevy::render::render_resource::{
    BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, BlendComponent, BlendFactor, BlendOperation, BlendState, Buffer,
    BufferInitDescriptor, BufferUsages, CachedComputePipelineId, CachedRenderPipelineId, ColorTargetState, ColorWrites, ComputePassDescriptor,
    ComputePipelineDescriptor, Extent3d, FragmentState, LoadOp, MultisampleState, Operations, PipelineCache, RenderPassColorAttachment,
    RenderPassDescriptor, RenderPipelineDescriptor, SamplerBindingType, ShaderStages, StoreOp, TextureDescriptor, TextureDimension, TextureFormat,
    TextureSampleType, TextureUsages,
};
use bevy::render::renderer::{RenderAdapter, RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::storage::{GpuShaderBuffer, ShaderBuffer};
use bevy::render::sync_world::RenderEntity;
use bevy::render::texture::{CachedTexture, GpuImage, TextureCache};
use bevy::render::view::{ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::ShaderDefVal;
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::fly::FlyCam;

/// The row's key, label and note (the note within the page's budget,
/// `nvf_play::settings::NOTE_BUDGET`; our words).
pub(crate) const KEY: &str = "screen-space-reflections";
pub(crate) const LABEL: &str = "Screen-space reflections (experimental)";
pub(crate) const NOTE: &str =
    "On: smooth pack materials also reflect what is on the screen, not only the sky and lamps. Costs frame rate and memory. Takes effect at the next start. Not in the original.";
/// The command-line switch the row weighs against the INI at the start.
pub(crate) const SWITCHES: &str = "--graphics-only";

/// The self-test aid: `1` replaces each hit by the cube's own term and counts the pixels that
/// changed ([`CHECK_EVERY`]); unset, empty or `0` leaves it off. Read once at the start.
pub(crate) const SELF_TEST_AID: &str = "NVF_PLAY_DEBUG_SSR_SELF_TEST";
/// The roughness aid: `full,none` (for example `0.3,0.45`), the roughness under which the pass
/// is at full strength and the one from which it adds nothing, both in 0..1, full below none.
pub(crate) const ROUGHNESS_AID: &str = "NVF_PLAY_DEBUG_SSR_ROUGHNESS";

/// [design: tuned by eye, a start; the developer view's count of S2 gives the share of pixels under
/// each] Full strength under this perceptual roughness ...
pub(crate) const ROUGHNESS_FULL: f32 = 0.30;
/// ... and nothing from this one up; between them it fades (smoothstep). A sharp hit stands for
/// the cube's blurred sample, which is right only for smooth surfaces: no blur in this version.
pub(crate) const ROUGHNESS_NONE: f32 = 0.45;
/// [design] The trust kept where the light-probe array has room probes in the view (mark 2): a
/// room probe may have taken the view cube's place there, so the cube term this pass takes away
/// (the view's cube) may not be what was added; half the change is a hedge, not a measure.
pub(crate) const PROBE_TRUST: f32 = 0.5;

/// The march (surface_reflections.wesl, the same names; modelled on water.wesl's `ssr`, with
/// smaller first steps for surfaces near the eye) [design: tuned by eye, not yet against a pack]:
/// steps along the ray in view space, the first [`FIRST`] units, each [`GROWTH`] times the last.
pub(crate) const STEPS: u32 = 28;
pub(crate) const FIRST: f32 = 8.0;
pub(crate) const GROWTH: f32 = 1.2;
/// Halvings of the step that went behind the depth.
pub(crate) const REFINE: u32 = 4;
/// A sample is a hit while the ray is behind the depth by less than this many steps ...
pub(crate) const THICKNESS_STEP: f32 = 1.5;
/// ... plus this many units (else the ray passed behind something it does not touch).
pub(crate) const THICKNESS_UNITS: f32 = 16.0;
/// The trust's fades ([`trust`]): the hit's distance from the picture's edge in UV ...
pub(crate) const EDGE_FADE: f32 = 0.08;
/// ... the ray's view-space z toward the camera (unit direction; from start to end) ...
pub(crate) const FACING_START: f32 = 0.2;
pub(crate) const FACING_END: f32 = 0.6;
/// ... the share of the march spent (from here to its end) ...
pub(crate) const MARCH_FADE_START: f32 = 0.6;
/// ... and the depth gap at the hit over the thickness there (from here to 1).
pub(crate) const GAP_FADE_START: f32 = 0.5;

/// The main texture's format of an HDR view (the buffer is on HDR views alone), which the pass
/// draws into and copies.
const HDR_FORMAT: TextureFormat = TextureFormat::Rgba16Float;
/// The copy's bytes a pixel (`Rgba16Float`).
pub(crate) const COPY_BYTES: u64 = 8;
/// Seconds between two self-test counts said.
pub(crate) const CHECK_EVERY: f32 = 3.0;

// ---------------------------------------------------------------------------------------------
// The run's state.

static ROW: AtomicBool = AtomicBool::new(false);
static CUBE: AtomicBool = AtomicBool::new(false);

/// The run's row (read at the start, main.rs) and whether the world camera gets a reflection cube
/// this run (Reflections on authored materials running, nvf_assets `reflection_cube::enabled`).
pub(crate) fn set_run(row: bool, cube: bool) {
    ROW.store(row, Ordering::Relaxed);
    CUBE.store(cube, Ordering::Relaxed);
}

/// The pass runs this run: the row on and a cube to reflect (without one the NIF main pass marks
/// nothing, S2's writer).
pub(crate) fn running() -> bool {
    ROW.load(Ordering::Relaxed) && CUBE.load(Ordering::Relaxed)
}

/// The start line.
pub(crate) fn start_line(row: bool, cube: bool) -> String {
    match (row, cube) {
        (false, _) => "screen-space reflections: off (setting)".to_string(),
        (true, false) => "screen-space reflections: off (the row is on, but no reflection cube this run: Reflections on authored materials off, or no pack set with an _orm)".to_string(),
        (true, true) => format!(
            "screen-space reflections: on (roughness {:.2} to {:.2}; {STEPS} steps from {FIRST} units growing {GROWTH}x, {REFINE} halvings, thickness {THICKNESS_STEP} steps + {THICKNESS_UNITS} units, about {:.0} units)",
            ROUGHNESS_FULL,
            ROUGHNESS_NONE,
            reach()
        ),
    }
}

// ---------------------------------------------------------------------------------------------
// The march and the trust, the CPU mirror of surface_reflections.wesl.

/// How far the march reaches: the sum of its steps.
pub(crate) fn reach() -> f32 {
    (0..STEPS).map(|i| FIRST * GROWTH.powi(i as i32)).sum()
}

/// WGSL's `smoothstep`.
#[cfg_attr(not(test), allow(dead_code))]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The trust in a hit (surface_reflections.wesl `trust`): `uv` the hit in the main pass's
/// rectangle, `dz` the ray's view-space z (toward the camera above 0), `spent` the share of the
/// march's steps taken, `gap` the depth gap at the hit over the thickness there. The CPU mirror,
/// for the tests.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn trust(uv: Vec2, dz: f32, spent: f32, gap: f32) -> f32 {
    let edge = uv.x.min(1.0 - uv.x).min(uv.y.min(1.0 - uv.y));
    smoothstep(0.0, EDGE_FADE, edge)
        * (1.0 - smoothstep(FACING_START, FACING_END, dz))
        * (1.0 - smoothstep(MARCH_FADE_START, 1.0, spent))
        * (1.0 - smoothstep(GAP_FADE_START, 1.0, gap))
}

/// The share of a hit's change a pixel takes by its roughness and mark (as surface_reflections.wesl
/// computes its `amount`): none without data (mark 0) or from `none` up, full under `full`, [`PROBE_TRUST`] of
/// it with the room probes (mark 2). The CPU mirror, for the tests.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn amount(perceptual_roughness: f32, mark: u32, full: f32, none: f32) -> f32 {
    if mark == 0 || perceptual_roughness >= none {
        return 0.0;
    }
    (1.0 - smoothstep(full, none, perceptual_roughness)) * if mark == 2 { PROBE_TRUST } else { 1.0 }
}

// ---------------------------------------------------------------------------------------------
// The developer aids.

/// Whether the self-test aid asks for the self-test; `Err` with the warning for an unknown value
/// (which leaves it off).
pub(crate) fn self_test_asked(value: Option<&str>) -> Result<bool, String> {
    match value.map(str::trim) {
        None | Some("" | "0") => Ok(false),
        Some("1") => Ok(true),
        Some(other) => Err(format!("{SELF_TEST_AID}={other:?} is not 1 or 0; the self-test stays off")),
    }
}

/// The roughness cut the aid asks for, else the defaults; `Err` with the warning for a value it
/// cannot take (which keeps the defaults).
pub(crate) fn roughness_cut(value: Option<&str>) -> Result<(f32, f32), String> {
    let Some(text) = value.map(str::trim).filter(|t| !t.is_empty()) else { return Ok((ROUGHNESS_FULL, ROUGHNESS_NONE)) };
    let parsed: Option<(f32, f32)> = text.split_once(',').and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)));
    match parsed {
        Some((full, none)) if (0.0..=1.0).contains(&full) && (0.0..=1.0).contains(&none) && full < none => Ok((full, none)),
        _ => Err(format!("{ROUGHNESS_AID}={text:?} is not two roughnesses 0..1, the first below the second; using {ROUGHNESS_FULL},{ROUGHNESS_NONE}")),
    }
}

// ---------------------------------------------------------------------------------------------
// Memory, the lines and the row's facts.

/// The bytes the pass's own textures take at a main texture of `width` x `height`: the colour
/// copy (and under the self-test the second copy).
pub(crate) fn copy_bytes(width: u32, height: u32, self_test: bool) -> u64 {
    COPY_BYTES * u64::from(width) * u64::from(height) * if self_test { 2 } else { 1 }
}

/// The bytes the row takes in all at a main texture of `width` x `height` drawn with `samples`
/// samples: the surface buffer's textures and the colour copy.
pub(crate) fn total_bytes(width: u32, height: u32, samples: u32) -> u64 {
    super::bytes_at(width, height, samples) + copy_bytes(width, height, false)
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

/// The line said the first frame the pass draws (and again when the case changes).
pub(crate) fn active_line(samples: u32, size: UVec2, self_test: bool, cut: (f32, f32)) -> String {
    let case = if samples > 1 { format!("MSAA {samples}x, the samples resolved into the copy") } else { "single-sample".to_string() };
    let test = if self_test { format!("; self-test ({SELF_TEST_AID}): hits replaced by the cube's term") } else { String::new() };
    format!(
        "screen-space reflections: active ({case}; roughness {:.2} to {:.2}; the buffer {} and the colour copy {} at {}x{}{test})",
        cut.0,
        cut.1,
        megabytes(super::bytes_at(size.x, size.y, samples)),
        megabytes(copy_bytes(size.x, size.y, self_test)),
        size.x,
        size.y
    )
}

/// The world camera's size and samples, and whether the adapter can draw the buffer with them,
/// for the row's note and its grey ([`note_now`], [`status`]); kept by [`follow_facts`].
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowFacts {
    pub size: Option<UVec2>,
    pub samples: u32,
    /// `None` before the adapter is there.
    pub supported: Option<bool>,
}

/// What the row says in place of its value, greying it: only while it is off (`on` false) and the
/// adapter refused the buffer's formats at the view's samples (so it cannot be turned on with this
/// anti-aliasing); while on it stays live, so it can always be turned off (as rt_settings.rs
/// `refused_status`).
pub(crate) fn refused_status(facts: RowFacts, on: bool) -> Option<&'static str> {
    (!on && facts.supported == Some(false)).then_some(REFUSED)
}

/// The reason a refused row shows (our words).
pub(crate) const REFUSED: &str = "Not with this anti-aliasing on this GPU";
/// The note of a refused row that is on.
pub(crate) const REFUSED_NOTE: &str = "{why}, so this does nothing. It can be turned off, not on again.";
/// The note with the memory at the view's size and samples.
pub(crate) const MEMORY_NOTE: &str =
    "On: smooth pack materials also reflect what is on the screen. Uses about {mb} at {size}{aa}. Takes effect at the next start. Not in the original.";

/// The row's note now: the refusal while on and refused, else the memory once the view's size is
/// known; `None` (its own note) before.
pub(crate) fn note_of(facts: RowFacts, on: bool) -> Option<String> {
    if on && facts.supported == Some(false) {
        return Some(fnv_util::words::trf(REFUSED_NOTE, &[("why", &fnv_util::words::tr(REFUSED))]));
    }
    let size = facts.size?;
    let samples = facts.samples.max(1);
    let aa = if samples > 1 { format!(" with {samples}x multisampling") } else { String::new() };
    Some(fnv_util::words::trf(
        MEMORY_NOTE,
        &[("mb", &megabytes(total_bytes(size.x, size.y, samples))), ("size", &format!("{}x{}", size.x, size.y)), ("aa", &aa)],
    ))
}

fn row_on(w: &World) -> bool {
    w.get_resource::<crate::graphics::Graphics>().is_some_and(|g| g.screen_space_reflections)
}

fn status(w: &World) -> Option<&'static str> {
    refused_status(w.get_resource::<RowFacts>().copied().unwrap_or_default(), row_on(w))
}

fn note_now(w: &World) -> Option<String> {
    note_of(w.get_resource::<RowFacts>().copied().unwrap_or_default(), row_on(w))
}

/// The row's rules on the settings page (settings.rs adds the row itself): read at the start, its
/// grey and its note now, and the facts they read.
pub(crate) fn add_row_rules(app: &mut App) {
    nvf_play::settings::set_applies_at_start(app, KEY);
    nvf_play::settings::set_disabled_status(app, KEY, status);
    nvf_play::settings::set_note_now(app, KEY, note_now);
    app.init_resource::<RowFacts>().add_systems(Update, follow_facts);
}

/// The world camera's size and samples and the adapter's answer for them ([`RowFacts`]).
fn follow_facts(cameras: Query<(&Camera, &Msaa), With<FlyCam>>, adapter: Option<Res<RenderAdapter>>, mut facts: ResMut<RowFacts>) {
    let Some((camera, msaa)) = cameras.iter().next() else { return };
    let samples = msaa.samples();
    let supported = adapter.map(|a| super::samples_supported(samples, |format| a.get_texture_format_features(format)));
    let now = RowFacts { size: camera.physical_target_size(), samples, supported };
    if *facts != now {
        *facts = now;
    }
}

// ---------------------------------------------------------------------------------------------
// The pass.

/// The pass's settings, fixed at the start.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub(crate) struct PassSettings {
    pub full: f32,
    pub none: f32,
    pub self_test: bool,
}

impl PassSettings {
    /// From the aids (warning for a value they cannot take).
    pub(crate) fn from_aids() -> Self {
        let (full, none) = roughness_cut(crate::dev_aids::var(ROUGHNESS_AID).as_deref()).unwrap_or_else(|warning| {
            warn!("{warning}");
            (ROUGHNESS_FULL, ROUGHNESS_NONE)
        });
        let self_test = self_test_asked(crate::dev_aids::var(SELF_TEST_AID).as_deref()).unwrap_or_else(|warning| {
            warn!("{warning}");
            false
        });
        PassSettings { full, none, self_test }
    }
}

/// The uniform's bytes (surface_reflections.wesl `Ssr`): params, rotation, flags; 48 bytes.
pub(crate) fn uniform_bytes(settings: PassSettings, intensity: f32, rotation: Quat, smallest_mip: u32) -> Vec<u8> {
    let rotation = rotation.inverse();
    let floats = [settings.full, settings.none, intensity, PROBE_TRUST, rotation.x, rotation.y, rotation.z, rotation.w];
    let mut bytes: Vec<u8> = floats.iter().flat_map(|v| v.to_le_bytes()).collect();
    bytes.extend([u32::from(settings.self_test), smallest_mip, 0, 0].iter().flat_map(|v| v.to_le_bytes()));
    bytes
}

/// The view's cube, as Bevy hands it to the forward shading (bevy_pbr light_probe
/// `create_render_view_light_probes`): the camera's `EnvironmentMapLight`, used only once both its
/// images are on the GPU.
#[derive(Component, Clone, Copy)]
struct ReflectCube {
    specular: AssetId<Image>,
    diffuse: AssetId<Image>,
    intensity: f32,
    rotation: Quat,
}

/// The view's textures and uniform for this frame ([`prepare`]).
#[derive(Component)]
struct ReflectView {
    /// The main texture before the pass, read for the hits (and the self-test's "before").
    copy: CachedTexture,
    /// The self-test's "after".
    after: Option<CachedTexture>,
    uniform: Buffer,
}

/// The layouts and pipelines.
#[derive(Resource)]
struct ReflectPipelines {
    single: BindGroupLayoutDescriptor,
    multi: BindGroupLayoutDescriptor,
    shader: Handle<Shader>,
    /// One a sample count.
    trace: HashMap<u32, CachedRenderPipelineId>,
    check_layout: BindGroupLayoutDescriptor,
    check: Option<CachedComputePipelineId>,
}

/// The self-test's count: made in the main world (where Bevy's readback takes it from), filled in
/// the render world.
#[derive(Resource, Clone)]
struct CheckCounts(Handle<ShaderBuffer>);

impl ExtractResource<RenderApp> for CheckCounts {
    type Source = CheckCounts;

    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

/// The main world's part: the self-test's count and its readback.
pub(super) fn build_main(app: &mut App, settings: PassSettings) {
    if !settings.self_test {
        return;
    }
    app.add_plugins(ExtractResourcePlugin::<CheckCounts>::default())
        .add_systems(Startup, |mut commands: Commands, mut buffers: ResMut<Assets<ShaderBuffer>>| {
            let mut buffer = ShaderBuffer::from(vec![0u32; 4]);
            buffer.buffer_usage |= BufferUsages::STORAGE | BufferUsages::COPY_SRC | BufferUsages::COPY_DST;
            commands.insert_resource(CheckCounts(buffers.add(buffer)));
            info!("screen-space reflections: self-test on (developer aid {SELF_TEST_AID}); the count every {CHECK_EVERY} s");
        })
        .add_systems(Update, ask_counts);
}

/// The render world's part.
pub(super) fn build_render(render_app: &mut bevy::app::SubApp, settings: PassSettings) {
    render_app
        .insert_resource(settings)
        .add_systems(RenderStartup, init)
        .add_systems(ExtractSchedule, extract_cube)
        .add_systems(Render, (prepare, reset_counts).in_set(RenderSystems::PrepareResources))
        .add_systems(
            Core3d,
            surface_reflections
                .in_set(Core3dSystems::MainPass)
                .after(super::resolve::first_sample_resolve)
                .after(crate::sss::screen::ScreenSssPass)
                .before(bevy::pbr::main_transmissive_pass_3d)
                .before(crate::fsr::capture_opaque),
        );
}

/// Every [`CHECK_EVERY`] seconds of real time, one readback of this frame's count.
fn ask_counts(mut commands: Commands, counts: Option<Res<CheckCounts>>, time: Res<Time<Real>>, mut next: Local<f32>) {
    let Some(counts) = counts else { return };
    let now = time.elapsed_secs();
    if now < *next {
        return;
    }
    *next = now + CHECK_EVERY;
    commands.spawn((Name::new("Screen-space reflections self-test readback"), ReadbackOnce::buffer(counts.0.clone()))).observe(
        |ev: On<ReadbackComplete>, mut commands: Commands| {
            match check_line(&ev.data) {
                Some(line) => info!("{line}"),
                None => warn!("screen-space reflections self-test: a readback of {} bytes, not 16", ev.data.len()),
            }
            commands.entity(ev.entity).despawn();
        },
    );
}

/// The self-test's line from the read-back counts (surface_reflections_check.wesl `counts`:
/// changed, traced, pixels).
pub(crate) fn check_line(bytes: &[u8]) -> Option<String> {
    let word = |i: usize| bytes.get(i * 4..i * 4 + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (changed, traced, pixels) = (word(0)?, word(1)?, word(2)?);
    Some(format!("screen-space reflections self-test: {changed} of {pixels} pixels changed ({traced} traced)"))
}

fn init(mut commands: Commands, settings: Res<PassSettings>, cache: Res<PipelineCache>, assets: Res<AssetServer>) {
    let unfiltered = TextureSampleType::Float { filterable: false };
    let layout = |label: &'static str, multisampled: bool| {
        BindGroupLayoutDescriptor::new(
            label,
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    uniform_buffer::<ViewUniform>(true),
                    if multisampled { texture_depth_2d_multisampled() } else { texture_depth_2d() },
                    texture_2d(unfiltered),
                    texture_2d(unfiltered),
                    texture_2d(unfiltered),
                    texture_cube(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    uniform_buffer_sized(false, NonZeroU64::new(48)),
                ),
            ),
        )
    };
    let check_layout = BindGroupLayoutDescriptor::new(
        "nvf_surface_reflections_check_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                texture_2d(unfiltered),
                texture_2d(unfiltered),
                texture_2d(unfiltered),
                uniform_buffer_sized(false, NonZeroU64::new(16)),
                storage_buffer_sized(false, NonZeroU64::new(16)),
            ),
        ),
    );
    let check = settings.self_test.then(|| {
        cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("nvf_surface_reflections_check".into()),
            layout: vec![check_layout.clone()],
            shader: assets.load("embedded://nvforever/surface_reflections_check.wesl"),
            entry_point: Some("check".into()),
            zero_initialize_workgroup_memory: true,
            ..default()
        })
    });
    commands.insert_resource(ReflectPipelines {
        single: layout("nvf_surface_reflections_layout", false),
        multi: layout("nvf_surface_reflections_layout_msaa", true),
        shader: assets.load("embedded://nvforever/surface_reflections.wesl"),
        trace: HashMap::default(),
        check_layout,
        check,
    });
}

/// The additive blend: the colour gains the shader's output, the alpha is kept. A zero output
/// leaves the pixel's bits as they were.
pub(crate) const ADD: BlendState = BlendState {
    color: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
    alpha: BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
};

/// The trace pipeline for `samples` samples a pixel (the depth read multisampled past one).
fn trace_descriptor(pipelines: &ReflectPipelines, fullscreen: &FullscreenShader, samples: u32) -> RenderPipelineDescriptor {
    let multisampled = samples > 1;
    RenderPipelineDescriptor {
        label: Some(format!("nvf_surface_reflections_{samples}x").into()),
        layout: vec![if multisampled { pipelines.multi.clone() } else { pipelines.single.clone() }],
        vertex: fullscreen.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: pipelines.shader.clone(),
            entry_point: Some("trace_reflections".into()),
            shader_defs: if multisampled { vec![ShaderDefVal::from("MULTISAMPLED")] } else { Vec::new() },
            targets: vec![Some(ColorTargetState { format: HDR_FORMAT, blend: Some(ADD), write_mask: ColorWrites::ALL })],
            ..default()
        }),
        multisample: MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false },
        ..default()
    }
}

/// Give the world camera's view its cube, as the forward shading takes it, or take it away.
#[allow(clippy::type_complexity)]
fn extract_cube(
    mut commands: Commands,
    cameras: Extract<Query<(RenderEntity, Option<&EnvironmentMapLight>), With<FlyCam>>>,
    with: Query<Entity, With<ReflectCube>>,
) {
    for (entity, light) in &cameras {
        match light {
            Some(light) => {
                commands.entity(entity).try_insert(ReflectCube {
                    specular: light.specular_map.id(),
                    diffuse: light.diffuse_map.id(),
                    intensity: light.intensity,
                    rotation: light.rotation,
                });
            }
            None if with.contains(entity) => {
                commands.entity(entity).try_remove::<ReflectCube>();
            }
            None => {}
        }
    }
}

/// The copy (the main texture's size and format, a render attachment to resolve into and a copy
/// destination), the self-test's second one, the uniform, and the pipeline of the view's samples.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn prepare(
    mut commands: Commands,
    views: Query<(Entity, &ViewTarget, &ReflectCube), With<NvfSurfaceBuffer>>,
    stale: Query<Entity, (With<ReflectView>, Without<NvfSurfaceBuffer>)>,
    settings: Res<PassSettings>,
    mut pipelines: ResMut<ReflectPipelines>,
    fullscreen: Res<FullscreenShader>,
    cache: Res<PipelineCache>,
    images: Res<RenderAssets<GpuImage>>,
    mut textures: ResMut<TextureCache>,
    device: Res<RenderDevice>,
) {
    for entity in &stale {
        commands.entity(entity).remove::<ReflectView>();
    }
    for (entity, target, cube) in &views {
        let samples = target.sampled_main_texture().map_or(1, |t| t.sample_count());
        if !pipelines.trace.contains_key(&samples) {
            let id = cache.queue_render_pipeline(trace_descriptor(&pipelines, &fullscreen, samples));
            pipelines.trace.insert(samples, id);
        }
        let (Some(specular), Some(_)) = (images.get(cube.specular), images.get(cube.diffuse)) else {
            commands.entity(entity).remove::<ReflectView>();
            continue;
        };
        let size = target.main_texture().size();
        let descriptor = |label: &'static str| TextureDescriptor {
            label: Some(label),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: HDR_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        };
        let copy = textures.get(&device, descriptor("nvf_surface_reflections_copy"));
        let after = settings.self_test.then(|| textures.get(&device, descriptor("nvf_surface_reflections_after")));
        let smallest_mip = specular.texture_descriptor.mip_level_count.saturating_sub(1);
        let uniform = device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("nvf_surface_reflections_uniform"),
            contents: &uniform_bytes(*settings, cube.intensity, cube.rotation, smallest_mip),
            usage: BufferUsages::UNIFORM,
        });
        commands.entity(entity).insert(ReflectView { copy, after, uniform });
    }
}

/// Each frame's self-test count starts from zero: the write lands before the frame's commands.
fn reset_counts(counts: Option<Res<CheckCounts>>, buffers: Res<RenderAssets<GpuShaderBuffer>>, queue: Res<RenderQueue>) {
    if let Some(gpu) = counts.and_then(|c| buffers.get(c.0.id())) {
        queue.write_buffer(&gpu.buffer, 0, &[0u8; 16]);
    }
}

/// The main texture as it stands into `into`: copied on a single-sample view (the main pass's
/// rectangle), on a multisampled one its samples resolved by a pass that draws nothing (the
/// samples kept, as bevy_pbr's transmission node resolves them into its texture).
fn take_picture(ctx: &mut RenderContext, target: &ViewTarget, into: &CachedTexture, rect: UVec2) {
    match target.sampled_main_texture_view() {
        Some(samples) => {
            drop(ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
                label: Some("nvf_surface_reflections_resolve"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: samples,
                    depth_slice: None,
                    resolve_target: Some(&into.default_view),
                    ops: Operations { load: LoadOp::Load, store: StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            }));
        }
        None => ctx.command_encoder().copy_texture_to_texture(
            target.main_texture().as_image_copy(),
            into.texture.as_image_copy(),
            Extent3d { width: rect.x, height: rect.y, depth_or_array_layers: 1 },
        ),
    }
}

/// The pass (module notes): the copy, the reflections added, and under the self-test the second
/// copy and the count.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn surface_reflections(
    view: ViewQuery<(
        &ViewTarget,
        &ViewPrepassTextures,
        &NvfSurfaceBuffer,
        &ReflectView,
        &ReflectCube,
        &ViewUniformOffset,
        Option<&MainPassResolutionOverride>,
    )>,
    pipelines: Res<ReflectPipelines>,
    settings: Res<PassSettings>,
    view_uniforms: Res<ViewUniforms>,
    images: Res<RenderAssets<GpuImage>>,
    counts: Option<Res<CheckCounts>>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
    mut said: Local<Option<(u32, UVec2)>>,
) {
    let (target, prepass, buffer, reflect, cube, offset, over) = view.into_inner();
    // Checked against this frame's textures: in the frame the anti-aliasing or the size changes,
    // the view's settings and its textures may disagree (ssao.rs `depth_multisampled`).
    if target.main_texture_format() != HDR_FORMAT {
        return;
    }
    let samples = target.sampled_main_texture().map_or(1, |t| t.sample_count());
    let main_size = target.main_texture().size();
    let Some(depth) = prepass.depth.as_ref() else { return };
    if depth.texture.texture.sample_count() != samples || depth.texture.texture.size() != main_size || reflect.copy.texture.size() != main_size {
        return;
    }
    if buffer.textures.iter().any(|t| t.resolved.texture.size() != main_size) {
        return;
    }
    let (Some(surface_0), Some(surface_1), Some(depth_view), Some(view_binding)) =
        (buffer.reader_view(0), buffer.reader_view(1), prepass.depth_only_view(), view_uniforms.uniforms.binding())
    else {
        return;
    };
    let Some(specular) = images.get(cube.specular) else { return };
    let Some(pipeline) = pipelines.trace.get(&samples).and_then(|id| cache.get_render_pipeline(*id)) else { return };
    let size = UVec2::new(main_size.width, main_size.height);
    let rect = over.map_or(size, |o| o.0.min(size)).max(UVec2::ONE);
    if *said != Some((samples, size)) {
        info!("{}", active_line(samples, size, settings.self_test, (settings.full, settings.none)));
        *said = Some((samples, size));
    }

    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let span = diagnostics.time_span(ctx.command_encoder(), "nvf_surface_reflections");
    take_picture(&mut ctx, target, &reflect.copy, rect);
    let layout = cache.get_bind_group_layout(if samples > 1 { &pipelines.multi } else { &pipelines.single });
    let group = device.create_bind_group(
        "nvf_surface_reflections_group",
        &layout,
        &BindGroupEntries::sequential((
            view_binding,
            depth_view,
            surface_0,
            surface_1,
            &reflect.copy.default_view,
            &specular.texture_view,
            &specular.sampler,
            reflect.uniform.as_entire_binding(),
        )),
    );
    {
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("nvf_surface_reflections"),
            color_attachments: &[Some(target.get_color_attachment())],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[offset.offset]);
        pass.draw(0..3, 0..1);
    }
    // The self-test: the picture after, against the copy before.
    if let (Some(after), Some(check), Some(gpu)) = (
        reflect.after.as_ref(),
        pipelines.check.and_then(|id| cache.get_compute_pipeline(id)),
        counts.and_then(|c| buffers.get(c.0.id())),
    ) {
        take_picture(&mut ctx, target, after, rect);
        let bytes: Vec<u8> = [rect.x as f32, rect.y as f32, settings.none, 0.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        let uniform = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("nvf_surface_reflections_check_rect"), contents: &bytes, usage: BufferUsages::UNIFORM });
        let layout = cache.get_bind_group_layout(&pipelines.check_layout);
        let group = device.create_bind_group(
            "nvf_surface_reflections_check_group",
            &layout,
            &BindGroupEntries::sequential((&reflect.copy.default_view, &after.default_view, surface_0, uniform.as_entire_binding(), gpu.buffer.as_entire_binding())),
        );
        let mut pass = ctx.command_encoder().begin_compute_pass(&ComputePassDescriptor { label: Some("nvf_surface_reflections_check"), timestamp_writes: None });
        pass.set_pipeline(check);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(rect.x.div_ceil(8), rect.y.div_ceil(8), 1);
    }
    span.end(ctx.command_encoder());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_reads_as_its_kind() {
        assert!(LABEL.ends_with("(experimental)"));
        assert!(nvf_play::settings::note_over_budget(NOTE).is_none(), "{NOTE}");
        assert!(nvf_play::settings::note_says_next_start(NOTE));
        assert!(NOTE.ends_with("Not in the original."));
    }

    #[test]
    fn the_run_needs_the_row_and_a_cube() {
        assert_eq!(start_line(false, true), "screen-space reflections: off (setting)");
        assert!(start_line(true, false).starts_with("screen-space reflections: off (the row is on, but no reflection cube"));
        assert_eq!(start_line(true, true), "screen-space reflections: on (roughness 0.30 to 0.45; 28 steps from 8 units growing 1.2x, 4 halvings, thickness 1.5 steps + 16 units, about 6554 units)");
    }

    #[test]
    fn the_aids() {
        assert_eq!(self_test_asked(None), Ok(false));
        assert_eq!(self_test_asked(Some("0")), Ok(false));
        assert_eq!(self_test_asked(Some(" 1 ")), Ok(true));
        assert!(self_test_asked(Some("yes")).is_err());
        assert_eq!(roughness_cut(None), Ok((ROUGHNESS_FULL, ROUGHNESS_NONE)));
        assert_eq!(roughness_cut(Some("")), Ok((ROUGHNESS_FULL, ROUGHNESS_NONE)));
        assert_eq!(roughness_cut(Some("0.2, 0.5")), Ok((0.2, 0.5)));
        assert!(roughness_cut(Some("0.5,0.2")).is_err(), "full below none");
        assert!(roughness_cut(Some("0.2,1.5")).is_err());
        assert!(roughness_cut(Some("0.3")).is_err());
    }

    /// The march reaches about 6,550 units (water's about 9,000), its first step a hand's width.
    #[test]
    fn the_march_reaches() {
        let reach = reach();
        assert!((6500.0..6600.0).contains(&reach), "{reach}");
    }

    #[test]
    fn the_amount_by_roughness_and_mark() {
        let (full, none) = (ROUGHNESS_FULL, ROUGHNESS_NONE);
        assert_eq!(amount(0.1, 0, full, none), 0.0, "no data: nothing");
        assert_eq!(amount(0.1, 1, full, none), 1.0);
        assert_eq!(amount(full, 1, full, none), 1.0);
        assert_eq!(amount(none, 1, full, none), 0.0);
        assert_eq!(amount(0.9, 1, full, none), 0.0);
        let mid = amount(0.375, 1, full, none);
        assert!((mid - 0.5).abs() < 1e-6, "{mid}");
        assert_eq!(amount(0.1, 2, full, none), PROBE_TRUST, "room probes: held back");
        assert_eq!(amount(0.1, 3, full, none), 1.0);
    }

    #[test]
    fn the_trust_fades() {
        let centre = Vec2::splat(0.5);
        assert_eq!(trust(centre, -1.0, 0.1, 0.0), 1.0, "a clean hit mid-screen, away from the camera, early");
        assert_eq!(trust(Vec2::new(0.0, 0.5), -1.0, 0.1, 0.0), 0.0, "at the edge");
        assert!(trust(Vec2::new(0.04, 0.5), -1.0, 0.1, 0.0) < 1.0);
        assert_eq!(trust(Vec2::new(EDGE_FADE, 0.5), -1.0, 0.1, 0.0), 1.0);
        assert_eq!(trust(centre, FACING_START, 0.1, 0.0), 1.0);
        assert_eq!(trust(centre, FACING_END, 0.1, 0.0), 0.0, "facing the camera");
        assert_eq!(trust(centre, -1.0, MARCH_FADE_START, 0.0), 1.0);
        assert_eq!(trust(centre, -1.0, 1.0, 0.0), 0.0, "the last step");
        assert_eq!(trust(centre, -1.0, 0.1, GAP_FADE_START), 1.0);
        assert_eq!(trust(centre, -1.0, 0.1, 1.0), 0.0, "behind the depth by the whole thickness: a gap, not a hit");
    }

    /// The shader holds the same numbers as this mirror.
    #[test]
    fn the_shader_has_the_numbers() {
        let shader = include_str!("../surface_reflections.wesl");
        for line in [
            format!("const STEPS: i32 = {STEPS};"),
            format!("const FIRST: f32 = {FIRST:?};"),
            format!("const GROWTH: f32 = {GROWTH:?};"),
            format!("const REFINE: i32 = {REFINE};"),
            format!("const THICKNESS_STEP: f32 = {THICKNESS_STEP:?};"),
            format!("const THICKNESS_UNITS: f32 = {THICKNESS_UNITS:?};"),
            format!("const EDGE_FADE: f32 = {EDGE_FADE:?};"),
            format!("const FACING_START: f32 = {FACING_START:?};"),
            format!("const FACING_END: f32 = {FACING_END:?};"),
            format!("const MARCH_FADE_START: f32 = {MARCH_FADE_START:?};"),
            format!("const GAP_FADE_START: f32 = {GAP_FADE_START:?};"),
        ] {
            assert!(shader.contains(&line), "{line}");
        }
        let check = include_str!("../surface_reflections_check.wesl");
        for (n, name) in ["changed", "traced", "pixels"].iter().enumerate() {
            assert!(check.contains(&format!("// {n}: {name}")), "{name}");
        }
    }

    /// The cube's direction and level are Bevy's: the vendored functions the shader repeats are
    /// unchanged there.
    #[test]
    fn the_cube_is_read_as_bevy_reads_it() {
        let environment = include_str!("../../../vendor/bevy_pbr/src/light_probe/environment_map.wesl").replace("\r\n", "\n");
        assert!(environment.contains(
            "fn radiance_sample_direction(N: vec3<f32>, R: vec3<f32>, roughness: f32) -> vec3<f32> {\n    let smoothness = saturate(1.0 - roughness);\n    let lerp_factor = smoothness * (sqrt(smoothness) + roughness);\n    return mix(N, R, lerp_factor);\n}"
        ));
        assert!(environment.contains("radiance_sample_dir = quat_rotate(light_probes.view_rotation, radiance_sample_dir);"));
        assert!(environment.contains("radiance_sample_dir.z = -radiance_sample_dir.z;"));
        assert!(environment.contains("let radiance_level = perceptual_roughness * f32(light_probes.smallest_specular_mip_level_for_view);"));
        assert!(environment.contains("radiance_level).rgb * intensity;"));
        let lighting = include_str!("../../../vendor/bevy_pbr/src/render/pbr_lighting.wesl").replace("\r\n", "\n");
        assert!(lighting.contains("let clampedPerceptualRoughness = clamp(perceptualRoughness, 0.089, 1.0);\n    return clampedPerceptualRoughness * clampedPerceptualRoughness;"));
        let functions = include_str!("../../../vendor/bevy_pbr/src/render/pbr_functions.wesl");
        assert!(functions.contains("let R = reflect(-in.V, in.N);"));
    }

    /// 48 bytes: the rotation is the inverse of the light's, as Bevy passes `view_rotation`.
    #[test]
    fn the_uniform() {
        let settings = PassSettings { full: 0.3, none: 0.45, self_test: true };
        let rotation = Quat::from_rotation_y(0.5);
        let bytes = uniform_bytes(settings, 2.0, rotation, 5);
        assert_eq!(bytes.len(), 48);
        let f = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        let u = |i: usize| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!((f(0), f(1), f(2), f(3)), (0.3, 0.45, 2.0, PROBE_TRUST));
        let inverse = rotation.inverse();
        assert_eq!((f(4), f(5), f(6), f(7)), (inverse.x, inverse.y, inverse.z, inverse.w));
        assert_eq!((u(8), u(9)), (1, 5));
    }

    /// A zero output keeps the destination's bits: one times the destination plus one times zero
    /// for the colour, the alpha untouched.
    #[test]
    fn the_blend_adds() {
        assert_eq!(ADD.color, BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add });
        assert_eq!(ADD.alpha.src_factor, BlendFactor::Zero);
        assert_eq!(ADD.alpha.dst_factor, BlendFactor::One);
    }

    #[test]
    fn the_memory() {
        // The colour copy: 8 bytes a pixel, two under the self-test.
        assert_eq!(copy_bytes(1920, 1080, false), 8 * 1920 * 1080);
        assert_eq!(copy_bytes(1920, 1080, true), 16 * 1920 * 1080);
        // The buffer (surface_buffer.rs `bytes_at`) and the copy.
        assert_eq!(total_bytes(1920, 1080, 1), 16 * 1920 * 1080); // 33.2 MB
        assert_eq!(total_bytes(1920, 1080, 4), (8 * 5 + 8) * 1920 * 1080); // 99.5 MB
        assert_eq!(total_bytes(1280, 720, 4), 48 * 1280 * 720); // 44.2 MB
        let line = active_line(4, UVec2::new(1920, 1080), false, (0.3, 0.45));
        assert_eq!(line, "screen-space reflections: active (MSAA 4x, the samples resolved into the copy; roughness 0.30 to 0.45; the buffer 82.9 MB and the colour copy 16.6 MB at 1920x1080)");
        let line = active_line(1, UVec2::new(1280, 720), true, (0.3, 0.45));
        assert!(line.starts_with("screen-space reflections: active (single-sample; roughness 0.30 to 0.45; the buffer 7.4 MB and the colour copy 14.7 MB at 1280x720; self-test"), "{line}");
    }

    #[test]
    fn the_row_greys_while_off_where_refused_and_says_its_memory() {
        let refused = RowFacts { size: Some(UVec2::new(1920, 1080)), samples: 8, supported: Some(false) };
        assert_eq!(refused_status(refused, false), Some(REFUSED), "off and refused: greyed");
        assert_eq!(refused_status(refused, true), None, "on: live, so it can be turned off");
        assert_eq!(note_of(refused, true).as_deref(), Some("Not with this anti-aliasing on this GPU, so this does nothing. It can be turned off, not on again."));
        let fine = RowFacts { size: Some(UVec2::new(1920, 1080)), samples: 4, supported: Some(true) };
        assert_eq!(refused_status(fine, false), None);
        let note = note_of(fine, false).unwrap();
        assert_eq!(note, "On: smooth pack materials also reflect what is on the screen. Uses about 99.5 MB at 1920x1080 with 4x multisampling. Takes effect at the next start. Not in the original.");
        assert!(nvf_play::settings::note_over_budget(&note).is_none());
        assert!(nvf_play::settings::note_says_next_start(&note));
        let single = note_of(RowFacts { size: Some(UVec2::new(3840, 2160)), samples: 1, supported: Some(true) }, true).unwrap();
        assert!(single.contains("Uses about 132.7 MB at 3840x2160. Takes effect"), "{single}");
        assert_eq!(note_of(RowFacts::default(), false), None, "before the view's size: its own note");
        assert_eq!(refused_status(RowFacts::default(), false), None, "before the adapter's answer: live");
    }

    #[test]
    fn the_check_line() {
        let bytes: Vec<u8> = [0u32, 1200, 921600, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(check_line(&bytes).as_deref(), Some("screen-space reflections self-test: 0 of 921600 pixels changed (1200 traced)"));
        assert_eq!(check_line(&bytes[..8]), None);
    }
}
