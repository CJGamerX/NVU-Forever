//! Whether a view may have a volume, asked before anything is made [design] (rtgi-volume.md
//! "Admission").

use crate::sun_visibility::{fullest_view_key, view_counts, world_material_counts, StageCounts};
use bevy::pbr::{MeshPipelineViewLayoutKey, MeshPipelineViewLayouts};
use bevy::render::render_resource::{TextureFormat, TextureFormatFeatureFlags, TextureUsages};
use bevy::render::renderer::{RenderAdapter, RenderDevice};

pub(super) const FORMAT: TextureFormat = TextureFormat::Rgba16Float;
pub(super) const USAGE: TextureUsages = TextureUsages::TEXTURE_BINDING.union(TextureUsages::COPY_DST);
/// Of a texture that live updates write (entry/live.rs): the kernel stores to it, and the check aid
/// copies it out.
pub(super) const LIVE_USAGE: TextureUsages = USAGE.union(TextureUsages::STORAGE_BINDING).union(TextureUsages::COPY_SRC);

/// The most bytes of a texture. Of one replacement the old one, the new one, its staging copy and the
/// main world's are four times that at the most; that counts the payload, and replacements still in
/// the queue add to it.
pub(super) const MOST_BYTES: u64 = 32 << 20;

/// The mesh bind group's, at the most: a lightmap, the morph targets, the mesh's and the skin's
/// uniforms where they are no storage buffers.
pub(super) const MESH: StageCounts = StageCounts { textures: 2, samplers: 2, uniforms: 4 };

/// The device's, as far as they concern this.
#[derive(Clone, Copy, Debug)]
pub(super) struct Limits {
    pub(super) stage: StageCounts,
    pub(super) side: u32,
    /// [`FORMAT`] can be filtered and has [`USAGE`].
    pub(super) format: bool,
}

impl Limits {
    fn of(device: &RenderDevice, adapter: &RenderAdapter) -> Limits {
        let l = device.limits();
        let features = adapter.get_texture_format_features(FORMAT);
        Limits {
            stage: StageCounts { textures: l.max_sampled_textures_per_shader_stage, samplers: l.max_samplers_per_shader_stage, uniforms: l.max_uniform_buffers_per_shader_stage },
            side: l.max_texture_dimension_3d,
            format: features.flags.contains(TextureFormatFeatureFlags::FILTERABLE) && features.allowed_usages.contains(USAGE),
        }
    }
}

/// The key of the fullest view with a volume: the cloud shadows' ([`fullest_view_key`]), without
/// the light volume's arrays where they are not bound, and with what that one leaves out, the
/// tonemapping's table and the contact shadows' uniform (light_shadow_detail.rs). Without the RT
/// effects' bindings, which the cloud shadows' key holds: their own admission adds them
/// (rt_shadows/admit.rs `view_key`), and a device short of room for them keeps the volume.
pub(super) fn view_key(clouds: bool) -> MeshPipelineViewLayoutKey {
    let key = (fullest_view_key() | MeshPipelineViewLayoutKey::TONEMAP_IN_SHADER | MeshPipelineViewLayoutKey::CONTACT_SHADOWS | MeshPipelineViewLayoutKey::NVF_RTGI_VOLUME)
        .difference(MeshPipelineViewLayoutKey::NVF_RT_EFFECTS);
    if clouds {
        key
    } else {
        key.difference(MeshPipelineViewLayoutKey::NVF_CLOUD_VOLUME)
    }
}

/// The fullest pipeline's: the view's ([`view_key`]), the mesh's and the material's with the most, of
/// all that draw in the view, whether they read or not (the layout is theirs too).
pub(super) fn counts(device: &RenderDevice, layouts: &MeshPipelineViewLayouts, clouds: bool) -> StageCounts {
    view_counts(layouts, view_key(clouds)).plus(MESH).plus(world_material_counts(device).0)
}

/// Whether the device has room for a pipeline of `counts` and for a texture of these sides.
pub(super) fn admit(limits: &Limits, counts: StageCounts, atlas: [u32; 3]) -> Result<(), String> {
    for (what, has, limit) in [
        ("sampled textures", counts.textures, limits.stage.textures),
        ("samplers", counts.samplers, limits.stage.samplers),
        ("uniform buffers", counts.uniforms, limits.stage.uniforms),
    ] {
        if has > limit {
            return Err(format!("the fullest pipeline has {has} {what} in its fragment stage, the device allows {limit}"));
        }
    }
    if !limits.format {
        return Err(format!("{FORMAT:?} cannot be filtered or written here"));
    }
    texture(limits.side, atlas)
}

/// Whether the device can have a texture of these sides: none past `side` (its
/// `max_texture_dimension_3d`), at most [`MOST_BYTES`]. Asked by [`admit`] at the bind and by the
/// entry's worker before it makes its texture (gpu.rs `premake`), so that a side the device would
/// refuse is a refusal of the visit, never a validation error at the texture's creation.
pub(super) fn texture(side: u32, atlas: [u32; 3]) -> Result<(), String> {
    if let Some(over) = atlas.into_iter().find(|s| *s > side) {
        return Err(format!("a texture of {atlas:?} has a side of {over}, the device allows {side}"));
    }
    let bytes = atlas.iter().fold(8u64, |b, s| b.saturating_mul(u64::from(*s)));
    if bytes > MOST_BYTES {
        return Err(format!("a texture of {atlas:?} has {bytes} bytes, {MOST_BYTES} are allowed"));
    }
    Ok(())
}

/// Stage one of the entry's admission (docs/design/rtgi-entry.md "Admission"), asked once a device
/// before anything of a room is read: the ray queries the device was made with and the kernels'
/// limits (`nvf_rtgi_live::supported`), and the fullest view's layout, with the light volume's arrays,
/// and the format for the smallest texture. Stage two (the room's tables, the budget, the points)
/// is the entry's own; a bind still asks [`Asked`] of its texture.
pub(super) fn stage_one(device: &RenderDevice, adapter: &RenderAdapter, layouts: &MeshPipelineViewLayouts) -> Result<(), String> {
    nvf_rtgi_live::supported(device.wgpu_device())?;
    admit(&Limits::of(device, adapter), counts(device, layouts, true), super::EMPTY)
}

/// AMD's PCI vendor id, as wgpu's `AdapterInfo::vendor` gives it [documented: the PCI ID
/// repository, pci-ids.ucw.cz, vendor 1002 "Advanced Micro Devices, Inc. [AMD/ATI]"].
pub(crate) const AMD: u32 = 0x1002;

/// Developer aid: `1` admits an adapter the known-crash rule refuses ([`driver_rule`]), so that
/// the crash can still be studied on such a machine. Read through dev_aids.rs, so a build without
/// the aids never admits it.
pub(crate) const KNOWN_CRASH_AID: &str = "NVF_PLAY_DEBUG_RTGI_ADMIT_KNOWN_CRASH";

/// Why the known-crash rule refuses, for the log lines (the entry's, the window's and the RT
/// effects') [design]:
/// our words, with the issue to follow.
pub(crate) const KNOWN_CRASH_WHY: &str = "off on this graphics driver for a known crash (AMD integrated graphics on Windows lose the device with it, issue #8069)";

/// The known-crash rule's answer for an adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DriverRule {
    /// Not an adapter the rule names: stage one decides, as before.
    Clear,
    /// The rule names it: the bounce light is refused, indoors and outdoors, and the RT effects.
    KnownCrash,
    /// The rule names it, but the developer aid [`KNOWN_CRASH_AID`] admits it anyway: stage one
    /// decides, and the log says so where it then admits the device.
    Overridden,
}

/// The known-crash rule (#8069), a stopgap [design: the project user's decision, 14 Dec 2026]:
/// the bounce light and what needs it (the entry's stage one, the exterior window's and the RT
/// effects', and the four rows: rt_settings.rs `hear_known_crash`) is refused where the adapter is
/// AMD's (`vendor` [`AMD`]), integrated (`device_type`), and the driver is AMD's own Windows
/// driver, until the crash itself is understood. Each asks it after the device's ray queries (its
/// features, which make nothing), so a device without them still says no ray tracing.
///
/// [observed, 14 Dec 2026, Radeon 780M, AMD Windows driver 26.11.2, three builds including main
/// with #7985] With the rows on the graphics device was lost about 20 to 28 s into the Prospector
/// Saloon and about 55 s outdoors at Goodsprings; the same runs completed with the rows off. The
/// loss follows a driver hang, during the room's GPU work or when the finished volume is first
/// drawn. The lost-room guard (entry/lost.rs) marks a room only after its crash, and the outdoor
/// window has no such mark; this rule keeps the first crash from happening at all.
///
/// [design] "AMD's own Windows driver" is recognised by the build, not by a driver string: a
/// Windows build (`windows`) not running under Wine or Proton (`wine`, wine.rs: such a run reports
/// itself as Windows while the driver beneath is Linux's, Mesa's RADV on the Steam Deck). On
/// Windows itself an AMD adapter is driven by AMD's driver, so no driver name needs matching and
/// no name was invented. Linux (RADV on the Steam Deck and elsewhere), discrete AMD cards and every
/// other vendor are admitted exactly as before. [observed, 14 Dec 2026, Radeon 780M, the run log's
/// AdapterInfo line] The 780M reports vendor 4098 (0x1002) and `IntegratedGpu` through wgpu
/// (driver "AMD proprietary driver", Vulkan). `aid`: the developer aid [`KNOWN_CRASH_AID`] is set
/// to `1`.
pub(crate) fn driver_rule(vendor: u32, device_type: wgpu::DeviceType, windows: bool, wine: bool, aid: bool) -> DriverRule {
    let named = windows && !wine && vendor == AMD && device_type == wgpu::DeviceType::IntegratedGpu;
    match (named, aid) {
        (false, _) => DriverRule::Clear,
        (true, false) => DriverRule::KnownCrash,
        (true, true) => DriverRule::Overridden,
    }
}

/// What was asked last, and the answer.
pub(super) struct Asked {
    pub(super) clouds: bool,
    pub(super) atlas: [u32; 3],
    pub(super) granted: Result<(), String>,
}

impl Asked {
    pub(super) fn of(device: &RenderDevice, adapter: &RenderAdapter, layouts: &MeshPipelineViewLayouts, clouds: bool, atlas: [u32; 3]) -> Asked {
        Asked { clouds, atlas, granted: admit(&Limits::of(device, adapter), counts(device, layouts, clouds), atlas) }
    }

    /// Whether the answer still is.
    pub(super) fn is_of(&self, clouds: bool, atlas: [u32; 3]) -> bool {
        (self.clouds, self.atlas) == (clouds, atlas)
    }
}

#[cfg(test)]
mod tests {
    use super::{driver_rule, DriverRule, AMD, KNOWN_CRASH_AID, KNOWN_CRASH_WHY};
    use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu, Other, VirtualGpu};

    const NVIDIA: u32 = 0x10DE;
    const INTEL: u32 = 0x8086;

    /// #8069's laptop (a Radeon 780M on AMD's Windows driver) is refused; the same adapter under
    /// Linux (RADV: the Steam Deck), under Wine or Proton, a discrete AMD card and other vendors'
    /// integrated graphics are admitted as before.
    #[test]
    fn the_known_crash_rule_names_amd_integrated_on_windows_alone() {
        // (vendor, device type, Windows build, under Wine).
        assert_eq!(driver_rule(AMD, IntegratedGpu, true, false, false), DriverRule::KnownCrash, "the 780M on Windows");
        assert_eq!(driver_rule(AMD, IntegratedGpu, false, false, false), DriverRule::Clear, "the same on Linux (RADV, the Steam Deck)");
        assert_eq!(driver_rule(AMD, IntegratedGpu, true, true, false), DriverRule::Clear, "the Windows build under Wine or Proton: Linux's driver beneath");
        assert_eq!(driver_rule(AMD, DiscreteGpu, true, false, false), DriverRule::Clear, "a discrete AMD card on Windows");
        assert_eq!(driver_rule(INTEL, IntegratedGpu, true, false, false), DriverRule::Clear, "Intel integrated on Windows");
        assert_eq!(driver_rule(NVIDIA, IntegratedGpu, true, false, false), DriverRule::Clear, "NVIDIA integrated on Windows");
        assert_eq!(driver_rule(NVIDIA, DiscreteGpu, true, false, false), DriverRule::Clear);
        for kind in [DiscreteGpu, VirtualGpu, Cpu, Other] {
            assert_eq!(driver_rule(AMD, kind, true, false, false), DriverRule::Clear, "{kind:?}: only integrated");
        }
        for vendor in [0, 0x1022, INTEL, NVIDIA] {
            for windows in [false, true] {
                assert_eq!(driver_rule(vendor, IntegratedGpu, windows, false, false), DriverRule::Clear, "{vendor:#06X} windows {windows}");
            }
        }
    }

    /// The developer aid admits the named adapter anyway (said apart, `Overridden`), and changes
    /// nothing elsewhere.
    #[test]
    fn the_aid_admits_the_known_crash_anyway() {
        assert_eq!(driver_rule(AMD, IntegratedGpu, true, false, true), DriverRule::Overridden);
        assert_eq!(driver_rule(AMD, IntegratedGpu, false, false, true), DriverRule::Clear);
        assert_eq!(driver_rule(NVIDIA, DiscreteGpu, true, false, true), DriverRule::Clear);
        assert!(KNOWN_CRASH_AID.starts_with("NVF_PLAY_DEBUG_RTGI_"));
        assert!(KNOWN_CRASH_WHY.contains("#8069") && KNOWN_CRASH_WHY.contains("known crash"), "{KNOWN_CRASH_WHY}");
    }
}
