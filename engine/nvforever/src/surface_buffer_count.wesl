// The surface buffer's count (#6151, slice S2; nvforever surface_buffer/view.rs, a developer
// aid) [design]: of the pixels the main pass drew, those with data, and of those the ones with a
// roughness under 0.3 and under 0.45. One workgroup sums its 8 x 8 pixels, then adds them once.

import nvf_assets::surface_buffer::nvf_surface_mark;

@group(0) @binding(0) var surface_0: texture_2d<f32>;
// The main pass's rectangle from the origin (x, y).
@group(0) @binding(1) var<uniform> rect: vec4<u32>;
// 0: data
// 1: under 0.3
// 2: under 0.45
// 3: pixels
@group(0) @binding(2) var<storage, read_write> counts: array<atomic<u32>, 4>;

var<workgroup> group_counts: array<atomic<u32>, 4>;

@compute @workgroup_size(8, 8, 1)
fn count(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) local: u32) {
    if local < 4u {
        atomicStore(&group_counts[local], 0u);
    }
    workgroupBarrier();
    if all(id.xy < rect.xy) {
        let t0 = textureLoad(surface_0, id.xy, 0);
        atomicAdd(&group_counts[3], 1u);
        if nvf_surface_mark(t0) != 0u {
            atomicAdd(&group_counts[0], 1u);
            if t0.b < 0.3 {
                atomicAdd(&group_counts[1], 1u);
            }
            if t0.b < 0.45 {
                atomicAdd(&group_counts[2], 1u);
            }
        }
    }
    workgroupBarrier();
    if local < 4u {
        atomicAdd(&counts[local], atomicLoad(&group_counts[local]));
    }
}
