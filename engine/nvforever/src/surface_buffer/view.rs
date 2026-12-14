//! The surface buffer's developer view (#6151, slice S2; docs/design/graphics-enhanced.md §3.28)
//! [design]: a developer aid ([`AID`], builds with `dev-aids`), which also puts the buffer on.
//!
//! - **The count**, every frame, by a compute pass right after the first-sample resolve
//!   (surface_buffer_count.wesl): of the pixels the main pass drew (the main pass's rectangle
//!   under an upscaler), those with data (a mark above 0), and of those the ones with a
//!   roughness under 0.3 and under 0.45, the two cut-offs the reflection pass's tuning starts
//!   from. Read back every [`STATS_EVERY`] seconds (Bevy's `ReadbackOnce`) and said in one line
//!   ([`Stats::line`]): `surface buffer stats: ...`.
//! - **The picture**, unless the aid asks for the count alone (`stats`): one channel over the
//!   whole screen after the post-processing, before the interface (surface_buffer_view.wesl):
//!   `normal` (the decoded world-space normal, 0.5 + 0.5 n), `roughness` (grey), `mark` (blue
//!   for the view's cube, orange for the probes, white for the mark kept for later) or `weight`
//!   (the stored square root of W, per channel); a pixel without data is dark purple.

use bevy::camera::MainPassResolutionOverride;
use bevy::core_pipeline::core_3d::NvfSurfaceBuffer;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::gpu_readback::{ReadbackComplete, ReadbackOnce};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{storage_buffer_sized, texture_2d, uniform_buffer_sized};
use bevy::render::render_resource::{
    BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, BufferInitDescriptor, BufferUsages, CachedComputePipelineId,
    CachedRenderPipelineId, ColorTargetState, ColorWrites, ComputePassDescriptor, ComputePipelineDescriptor, FragmentState, LoadOp, Operations,
    PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, ShaderStages, StoreOp, TextureFormat, TextureSampleType,
};
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::storage::{GpuShaderBuffer, ShaderBuffer};
use bevy::render::view::ViewTarget;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::ShaderDefVal;
use std::num::NonZeroU64;

/// The developer aid: `normal`, `roughness`, `mark` or `weight` shows that channel and says the
/// count; `stats` says the count alone; unset, empty or `0` leaves the view off. Read once at the
/// start.
pub(crate) const AID: &str = "NVF_PLAY_DEBUG_SURFACE_BUFFER_VIEW";

/// The main texture's format of an HDR view (the buffer is on HDR views alone; scope_view.rs
/// takes the same), which the view's pipeline draws into.
const HDR_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

/// Seconds between two counts said.
pub(crate) const STATS_EVERY: f32 = 3.0;

/// What the view shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Channel {
    /// The count alone, no picture.
    Stats,
    Normal,
    Roughness,
    Mark,
    Weight,
}

impl Channel {
    /// The view shader's def for the channel; none for the count alone.
    pub(crate) fn def(self) -> Option<&'static str> {
        match self {
            Channel::Stats => None,
            Channel::Normal => Some("VIEW_NORMAL"),
            Channel::Roughness => Some("VIEW_ROUGHNESS"),
            Channel::Mark => Some("VIEW_MARK"),
            Channel::Weight => Some("VIEW_WEIGHT"),
        }
    }
}

/// The channel the aid's value asks for; `Err` with the warning for an unknown value (which
/// leaves the view off).
pub(crate) fn asked(value: Option<&str>) -> Result<Option<Channel>, String> {
    match value.map(str::trim) {
        None | Some("" | "0") => Ok(None),
        Some("stats") => Ok(Some(Channel::Stats)),
        Some("normal") => Ok(Some(Channel::Normal)),
        Some("roughness") => Ok(Some(Channel::Roughness)),
        Some("mark") => Ok(Some(Channel::Mark)),
        Some("weight") => Ok(Some(Channel::Weight)),
        Some(other) => Err(format!("{AID}={other:?} is not normal, roughness, mark, weight or stats; the surface buffer view stays off")),
    }
}

/// One count: the pixels with data, those of them with a roughness under 0.3 and under 0.45, and
/// the pixels counted (surface_buffer_count.wesl `counts`, in that order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stats {
    pub data: u32,
    pub under_0_3: u32,
    pub under_0_45: u32,
    pub pixels: u32,
}

impl Stats {
    /// The read-back buffer's four little-endian u32s.
    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        let word = |i: usize| bytes.get(i * 4..i * 4 + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        Some(Stats { data: word(0)?, under_0_3: word(1)?, under_0_45: word(2)?, pixels: word(3)? })
    }

    /// The line said every [`STATS_EVERY`] seconds: each share of the pixels counted.
    pub(crate) fn line(self) -> String {
        if self.pixels == 0 {
            return "surface buffer stats: no pixel counted this frame".to_string();
        }
        let share = |n: u32| 100.0 * f64::from(n) / f64::from(self.pixels);
        format!(
            "surface buffer stats: {:.1}% of {} pixels with data; roughness under 0.3: {:.1}%, under 0.45: {:.1}%",
            share(self.data),
            self.pixels,
            share(self.under_0_3),
            share(self.under_0_45)
        )
    }
}

/// The count's storage buffer: made in the main world (where Bevy's readback takes it from),
/// filled in the render world.
#[derive(Resource, Clone)]
struct StatsBuffer(Handle<ShaderBuffer>);

impl ExtractResource<RenderApp> for StatsBuffer {
    type Source = StatsBuffer;

    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

/// The channel, in the render world.
#[derive(Resource, Clone, Copy)]
struct ViewChannel(Channel);

/// The main world's part: the count's buffer and its readback every [`STATS_EVERY`] seconds.
pub(super) fn build_main(app: &mut App, channel: Channel) {
    let channel_name = format!("{channel:?}").to_lowercase();
    app.add_plugins(ExtractResourcePlugin::<StatsBuffer>::default())
        .add_systems(Startup, move |mut commands: Commands, mut buffers: ResMut<Assets<ShaderBuffer>>| {
            let mut buffer = ShaderBuffer::from(vec![0u32; 4]);
            buffer.buffer_usage |= BufferUsages::STORAGE | BufferUsages::COPY_SRC | BufferUsages::COPY_DST;
            commands.insert_resource(StatsBuffer(buffers.add(buffer)));
            info!("surface buffer view: {channel_name} (developer aid {AID}); stats every {STATS_EVERY} s");
        })
        .add_systems(Update, ask_stats);
}

/// The render world's part: the count after the resolve, and the picture after the
/// post-processing.
pub(super) fn build_render(render_app: &mut bevy::app::SubApp, channel: Channel) {
    render_app
        .insert_resource(ViewChannel(channel))
        .add_systems(RenderStartup, init)
        .add_systems(Render, reset_stats.in_set(RenderSystems::PrepareResources))
        .add_systems(
            Core3d,
            count
                .in_set(Core3dSystems::MainPass)
                .after(super::resolve::first_sample_resolve)
                .before(bevy::pbr::main_transmissive_pass_3d),
        );
    if channel != Channel::Stats {
        render_app.add_systems(Core3d, draw.after(Core3dSystems::PostProcess).before(bevy::ui_render::ui_pass));
    }
}

/// Every [`STATS_EVERY`] seconds of real time, one readback of this frame's count.
fn ask_stats(mut commands: Commands, buffer: Option<Res<StatsBuffer>>, time: Res<Time<Real>>, mut next: Local<f32>) {
    let Some(buffer) = buffer else { return };
    let now = time.elapsed_secs();
    if now < *next {
        return;
    }
    *next = now + STATS_EVERY;
    commands.spawn((Name::new("Surface buffer stats readback"), ReadbackOnce::buffer(buffer.0.clone()))).observe(
        |ev: On<ReadbackComplete>, mut commands: Commands| {
            match Stats::decode(&ev.data) {
                Some(stats) => info!("{}", stats.line()),
                None => warn!("surface buffer stats: a readback of {} bytes, not 16", ev.data.len()),
            }
            commands.entity(ev.entity).despawn();
        },
    );
}

/// The count's and the picture's pipelines.
#[derive(Resource)]
struct ViewPipelines {
    count_layout: BindGroupLayoutDescriptor,
    count: CachedComputePipelineId,
    view_layout: BindGroupLayoutDescriptor,
    view: Option<CachedRenderPipelineId>,
}

fn init(mut commands: Commands, channel: Res<ViewChannel>, cache: Res<PipelineCache>, assets: Res<AssetServer>, fullscreen: Res<FullscreenShader>) {
    let unfiltered = TextureSampleType::Float { filterable: false };
    let count_layout = BindGroupLayoutDescriptor::new(
        "nvf_surface_count_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (texture_2d(unfiltered), uniform_buffer_sized(false, NonZeroU64::new(16)), storage_buffer_sized(false, NonZeroU64::new(16))),
        ),
    );
    let count = cache.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some("nvf_surface_count".into()),
        layout: vec![count_layout.clone()],
        shader: assets.load("embedded://nvforever/surface_buffer_count.wesl"),
        entry_point: Some("count".into()),
        zero_initialize_workgroup_memory: true,
        ..default()
    });
    let view_layout = BindGroupLayoutDescriptor::new(
        "nvf_surface_view_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (texture_2d(unfiltered), texture_2d(unfiltered), uniform_buffer_sized(false, NonZeroU64::new(16))),
        ),
    );
    let view = channel.0.def().map(|def| {
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("nvf_surface_view".into()),
            layout: vec![view_layout.clone()],
            vertex: fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: assets.load("embedded://nvforever/surface_buffer_view.wesl"),
                entry_point: Some("view".into()),
                shader_defs: vec![ShaderDefVal::from(def)],
                targets: vec![Some(ColorTargetState { format: HDR_FORMAT, blend: None, write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        })
    });
    commands.insert_resource(ViewPipelines { count_layout, count, view_layout, view });
}

/// Each frame's count starts from zero: the write lands before the frame's commands.
fn reset_stats(buffer: Option<Res<StatsBuffer>>, buffers: Res<RenderAssets<GpuShaderBuffer>>, queue: Res<RenderQueue>) {
    if let Some(gpu) = buffer.and_then(|b| buffers.get(b.0.id())) {
        queue.write_buffer(&gpu.buffer, 0, &[0u8; 16]);
    }
}

/// The rectangle the main pass drew into, from the origin: the override's under an upscaler,
/// else the whole texture; as the shaders' uniform (x, y, 0, 0).
fn rect_uniform(device: &RenderDevice, size: UVec2, over: Option<&MainPassResolutionOverride>) -> (UVec2, bevy::render::render_resource::Buffer) {
    let rect = over.map_or(size, |o| o.0.min(size));
    let bytes: Vec<u8> = [rect.x, rect.y, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
    (rect, device.create_buffer_with_data(&BufferInitDescriptor { label: Some("nvf_surface_rect"), contents: &bytes, usage: BufferUsages::UNIFORM }))
}

fn count(
    view: ViewQuery<(&NvfSurfaceBuffer, Option<&MainPassResolutionOverride>)>,
    pipelines: Res<ViewPipelines>,
    stats: Option<Res<StatsBuffer>>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (buffer, over) = view.into_inner();
    let (Some(surface_0), Some(texture)) = (buffer.reader_view(0), buffer.textures.first()) else { return };
    let Some(gpu) = stats.and_then(|s| buffers.get(s.0.id())) else { return };
    let Some(pipeline) = cache.get_compute_pipeline(pipelines.count) else { return };
    let size = texture.resolved.texture.size();
    let (rect, uniform) = rect_uniform(&device, UVec2::new(size.width, size.height), over);
    let layout = cache.get_bind_group_layout(&pipelines.count_layout);
    let group = device.create_bind_group(
        "nvf_surface_count_group",
        &layout,
        &BindGroupEntries::sequential((surface_0, uniform.as_entire_binding(), gpu.buffer.as_entire_binding())),
    );
    let mut pass = ctx.command_encoder().begin_compute_pass(&ComputePassDescriptor { label: Some("nvf_surface_count"), timestamp_writes: None });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(rect.x.div_ceil(8), rect.y.div_ceil(8), 1);
}

/// The channel over the whole screen, the buffer's rectangle stretched over it (the picture is
/// the output's size after an upscaler).
fn draw(
    view: ViewQuery<(&ViewTarget, &NvfSurfaceBuffer, Option<&MainPassResolutionOverride>)>,
    pipelines: Res<ViewPipelines>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, buffer, over) = view.into_inner();
    if target.main_texture_format() != HDR_FORMAT {
        return;
    }
    let (Some(surface_0), Some(surface_1), Some(texture)) = (buffer.reader_view(0), buffer.reader_view(1), buffer.textures.first()) else { return };
    let Some(pipeline) = pipelines.view.and_then(|id| cache.get_render_pipeline(id)) else { return };
    let size = texture.resolved.texture.size();
    let (_, uniform) = rect_uniform(&device, UVec2::new(size.width, size.height), over);
    let layout = cache.get_bind_group_layout(&pipelines.view_layout);
    let group = device.create_bind_group("nvf_surface_view_group", &layout, &BindGroupEntries::sequential((surface_0, surface_1, uniform.as_entire_binding())));
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("nvf_surface_view"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: target.main_texture_view(),
            depth_slice: None,
            resolve_target: None,
            ops: Operations { load: LoadOp::Load, store: StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_aid_names_a_channel() {
        assert_eq!(asked(None), Ok(None));
        assert_eq!(asked(Some("")), Ok(None));
        assert_eq!(asked(Some("0")), Ok(None));
        assert_eq!(asked(Some("stats")), Ok(Some(Channel::Stats)));
        assert_eq!(asked(Some(" normal ")), Ok(Some(Channel::Normal)));
        assert_eq!(asked(Some("roughness")), Ok(Some(Channel::Roughness)));
        assert_eq!(asked(Some("mark")), Ok(Some(Channel::Mark)));
        assert_eq!(asked(Some("weight")), Ok(Some(Channel::Weight)));
        assert!(asked(Some("1")).is_err());
        assert_eq!(Channel::Stats.def(), None, "the count alone draws nothing");
    }

    /// Each channel's def is one the view shader has, and the count's order is the shader's.
    #[test]
    fn the_shaders_agree() {
        let view = include_str!("../surface_buffer_view.wesl");
        for channel in [Channel::Normal, Channel::Roughness, Channel::Mark, Channel::Weight] {
            assert!(view.contains(&format!("@if({})", channel.def().unwrap())), "{channel:?}");
        }
        let count = include_str!("../surface_buffer_count.wesl");
        for (n, name) in ["data", "under 0.3", "under 0.45", "pixels"].iter().enumerate() {
            assert!(count.contains(&format!("// {n}: {name}")), "{name}");
        }
    }

    #[test]
    fn the_stats_line() {
        let bytes: Vec<u8> = [250u32, 50, 100, 1000].iter().flat_map(|v| v.to_le_bytes()).collect();
        let stats = Stats::decode(&bytes).unwrap();
        assert_eq!(stats, Stats { data: 250, under_0_3: 50, under_0_45: 100, pixels: 1000 });
        assert_eq!(stats.line(), "surface buffer stats: 25.0% of 1000 pixels with data; roughness under 0.3: 5.0%, under 0.45: 10.0%");
        assert_eq!(Stats::decode(&bytes[..12]), None);
        assert_eq!(Stats { data: 0, under_0_3: 0, under_0_45: 0, pixels: 0 }.line(), "surface buffer stats: no pixel counted this frame");
    }
}
