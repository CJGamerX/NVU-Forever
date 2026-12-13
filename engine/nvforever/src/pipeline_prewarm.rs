//! Under a start's or a travel's loading screen, and under a seamless door's black once the
//! place entered is the current one (`nvf_play::seamless::Staged::arrival_black`), every mesh
//! of the loaded cells is drawn whatever the view's frustum, so the pipelines of what is
//! behind the camera are compiled before the screen comes down instead of while the player
//! turns and walks.
//!
//! Bevy specializes a mesh's material pipelines only for the views that see it [documented:
//! bevy_pbr 0.20.1 `material.rs` `specialize_material_meshes`, over each view's visible
//! entities; the shadows' `specialize_shadows` over each light view's], and a draw whose
//! pipeline is not ready is skipped (`pipeline_gate.rs`). So on the first walk after a screen
//! the meshes coming into view asked for theirs: 45 pipelines in the first seconds at Novac
//! 22:00 (the material, prepass, blended and sun shadow variants), each drawn only once it
//! was ready [observed 2026-11-19, NVF_PLAY_TEST_PIPELINE_LOG, before this module].
//!
//! While the screen is up each mesh without `NoFrustumCulling` gets it, with [`Prewarmed`]
//! to say so, and loses both once the screen only settles before coming down (everything in,
//! its pipelines ready: `Loading::settling`), before that frame's culling, so the first
//! frame seen is culled. The camera's own settings make
//! the view's key, so the variants asked for are those its later frames use; the sun's
//! cascades see the meshes too, for the shadow variants. Meshes hidden otherwise (Visibility,
//! a visibility range: the draw distance, LOD) stay hidden, so what lies beyond them is not
//! warmed. The screen waits for these pipelines like the others (`world::loading_gate`).
//! `NVF_PIPELINE_PREWARM=0` turns it off for comparing.
//!
//! What it gave at Novac [observed 2026-11-19, the same walk, NVF_PLAY_TEST_PIPELINE_DEFS=all]:
//! about 4,800 meshes drawn unculled, 6 more pipelines asked under the screen (152 to 158)
//! and 43 instead of 45 after it. Those after it differ from the screen's in what the
//! frustum does not decide: meshes coming within their visibility range as the player walks
//! (the draw distance, the fade-in's dither, `VISIBILITY_RANGE_DITHER`), actors streamed in
//! (`SKINNED`), and those meshes' material flags (`MAY_DISCARD`, `VERTEX_COLORS`). Widening
//! the visibility ranges under the screen would reach them, but the game's own fade-in and
//! draw distance drive those ranges (fade.rs, draw_distance.rs), so it is not done here.
//!
//! An entity given `NoFrustumCulling` by other code while marked would lose it at the end;
//! none is (the game's own users add it when they spawn: particles, effects, the player's
//! body, which this leaves alone).

use bevy::camera::visibility::NoFrustumCulling;
use bevy::prelude::*;
use bevy::render::mesh::RenderMesh;
use bevy::render::render_asset::RenderAssets;
use bevy::render::{Render, RenderApp, RenderSystems};
use nvf_play::loading::Loading;
use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex};

/// Maximum newly unculled meshes queued per frame under an Android loading screen so a
/// multi-cell load never submits thousands of unculled draws in one Vulkan frame [design,
/// #7981].
const ANDROID_PREWARM_SLICE: usize = 256;
/// Maximum active unculled sliced meshes retained simultaneously if asset uploads lag behind
/// prewarm slices [design, #7981].
const ANDROID_PREWARM_MAX_IN_FLIGHT: usize = ANDROID_PREWARM_SLICE * 2;
/// Frames each uploaded Android batch keeps `NoFrustumCulling` before returning to normal
/// frustum culling while keeping [`Prewarmed`] until the screen settles [design, #7981].
const ANDROID_PREWARM_HOLD_FRAMES: u8 = 2;
/// Bounded wait frames for a mesh handle whose GPU upload is stalled or missing so the
/// loading screen can never deadlock on prewarm [design, #7981].
const ANDROID_PREWARM_MAX_DEFER_FRAMES: u8 = 60;

/// Whether sliced Android pipeline prewarming still has unmarked or active meshes to draw
/// behind the loading screen (`world::loading_gate`).
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PrewarmPending(pub(crate) bool);

#[derive(Default)]
struct UploadBridgeState {
    enabled: bool,
    watching: HashSet<AssetId<Mesh>>,
    ready: HashSet<AssetId<Mesh>>,
}

#[derive(Resource, Clone, Default)]
struct MeshUploadBridge(Arc<Mutex<UploadBridgeState>>);

/// A mesh drawn unculled under the loading screen by this module.
#[derive(Component)]
pub struct Prewarmed;

pub struct PipelinePrewarmPlugin;

impl Plugin for PipelinePrewarmPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("NVF_PIPELINE_PREWARM").is_ok_and(|v| v == "0") {
            info!("pipeline prewarm: off (NVF_PIPELINE_PREWARM=0)");
            return;
        }
        let bridge = MeshUploadBridge::default();
        // Before this frame's culling, so the frame the screen comes down on is culled
        // already (the marks' removal is applied at the sync point Bevy puts before it).
        app.init_resource::<PrewarmState>()
            .init_resource::<PrewarmPending>()
            .insert_resource(bridge.clone())
            .add_systems(
                PostUpdate,
                screen_up
                    .pipe(prewarm)
                    .before(bevy::camera::visibility::VisibilitySystems::CheckVisibility),
            );
        if cfg!(target_os = "android") {
            if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
                render_app
                    .insert_resource(bridge)
                    .add_systems(Render, check_uploaded_meshes.in_set(RenderSystems::QueueMeshes));
            }
        }
    }
}

#[derive(Clone, Copy)]
struct ActiveSliceEntry {
    entity: Entity,
    mesh: AssetId<Mesh>,
    ready_frames: u8,
    total_frames: u8,
}

#[derive(Resource, Default)]
struct PrewarmState {
    /// Meshes marked under the screen now up.
    marked: usize,
    /// The screen now up settled once and its marks came off: none again until it is down.
    released: bool,
    /// Sliced Android entities currently holding `NoFrustumCulling` until uploaded + drawn.
    active: VecDeque<ActiveSliceEntry>,
}

fn check_uploaded_meshes(
    meshes: Option<Res<RenderAssets<RenderMesh>>>,
    bridge: Res<MeshUploadBridge>,
) {
    let Ok(mut guard) = bridge.0.lock() else {
        return;
    };
    guard.enabled = true;
    if guard.watching.is_empty() {
        guard.ready.clear();
        return;
    }
    let Some(meshes) = meshes else {
        return;
    };
    let ready: Vec<AssetId<Mesh>> = guard
        .watching
        .iter()
        .copied()
        .filter(|id| meshes.get(*id).is_some())
        .collect();
    guard.ready.clear();
    guard.ready.extend(ready);
}

/// The screen as prewarming sees it: whether one that warms is up (a start's or a
/// travel's, not a cover's: a save loading in a new run, the main menu; or a seamless door's
/// black after its swap), and whether it only settles before coming down (`Loading::settling`:
/// everything is in and its pipelines are ready; the door's black: its place drawn).
fn screen_up(loading: Option<Res<Loading>>, staged: Option<Res<nvf_play::seamless::Staged>>) -> (bool, bool) {
    let (screen, settling) = loading.map_or((false, false), |l| (l.starting() || l.travelling(), l.settling()));
    let black = staged.as_deref().and_then(nvf_play::seamless::Staged::arrival_black);
    (screen || black.is_some(), settling || black == Some(true))
}

/// Marks the meshes while a warming screen is up; takes the marks off once it settles,
/// so the frame it comes down on is culled already, and for good: removing them can make
/// the screen wait a frame more (it starts settling again), and marking again then would
/// draw everything unculled once more [observed 2026-11-20: without this, the marks came
/// off and went back on one frame apart at the `GSDocMitchellHouse` start of smoke's
/// pipeline-cache scenarios, two "pipeline prewarm" lines 12 ms apart].
type UnmarkedMeshFilter = (With<Mesh3d>, Without<NoFrustumCulling>, Without<Prewarmed>);

#[allow(clippy::too_many_arguments)]
fn prewarm(
    In((screen, settling)): In<(bool, bool)>,
    commands: Commands,
    state: ResMut<PrewarmState>,
    pending: Option<ResMut<PrewarmPending>>,
    bridge: Option<Res<MeshUploadBridge>>,
    unmarked: Query<(Entity, &Mesh3d), UnmarkedMeshFilter>,
    meshes: Query<&Mesh3d>,
    marked: Query<Entity, With<Prewarmed>>,
    gate: Option<Res<crate::pipeline_gate::PipelineGate>>,
) {
    let slice = cfg!(target_os = "android").then_some(ANDROID_PREWARM_SLICE);
    apply_prewarm(
        screen,
        settling,
        slice,
        commands,
        state,
        pending,
        bridge,
        unmarked,
        meshes,
        marked,
        gate,
    );
}

#[allow(clippy::too_many_arguments)]
fn apply_prewarm(
    screen: bool,
    settling: bool,
    android_slice: Option<usize>,
    mut commands: Commands,
    mut state: ResMut<PrewarmState>,
    mut pending: Option<ResMut<PrewarmPending>>,
    bridge: Option<Res<MeshUploadBridge>>,
    unmarked: Query<(Entity, &Mesh3d), UnmarkedMeshFilter>,
    meshes: Query<&Mesh3d>,
    marked: Query<Entity, With<Prewarmed>>,
    gate: Option<Res<crate::pipeline_gate::PipelineGate>>,
) {
    let mut set_pending = |value: bool| {
        if let Some(p) = pending.as_deref_mut() {
            if p.0 != value {
                p.0 = value;
            }
        }
    };
    let clear_bridge = || {
        if let Some(b) = bridge.as_deref() {
            if let Ok(mut guard) = b.0.lock() {
                guard.watching.clear();
                guard.ready.clear();
            }
        }
    };

    if !screen {
        state.released = false;
    }
    let has_backlog = android_slice.is_some() && (!unmarked.is_empty() || !state.active.is_empty());
    if screen && settling && !has_backlog {
        state.released = true;
    }
    if screen && !state.released {
        if let Some(slice) = android_slice {
            let (bridge_enabled, bridge_ready) = bridge
                .as_deref()
                .and_then(|b| b.0.lock().ok())
                .map_or((false, HashSet::new()), |guard| (guard.enabled, guard.ready.clone()));

            let mut next_active = VecDeque::with_capacity(state.active.len());
            while let Some(mut entry) = state.active.pop_front() {
                if meshes.get(entry.entity).is_err() {
                    continue;
                }
                entry.total_frames = entry.total_frames.saturating_add(1);
                let uploaded = !bridge_enabled || bridge_ready.contains(&entry.mesh);
                if uploaded {
                    entry.ready_frames = entry.ready_frames.saturating_add(1);
                }
                if entry.ready_frames >= ANDROID_PREWARM_HOLD_FRAMES
                    || entry.total_frames >= ANDROID_PREWARM_MAX_DEFER_FRAMES
                {
                    commands.entity(entry.entity).try_remove::<NoFrustumCulling>();
                } else {
                    next_active.push_back(entry);
                }
            }
            state.active = next_active;

            let max_in_flight = ANDROID_PREWARM_MAX_IN_FLIGHT.max(slice);
            let room = max_in_flight.saturating_sub(state.active.len()).min(slice);
            let unmarked_total = unmarked.iter().count();
            let mut added = 0usize;
            for (e, mesh3d) in unmarked.iter().take(room) {
                // A solid core (solid_cores.rs) may go before this is applied.
                commands.entity(e).try_insert((NoFrustumCulling, Prewarmed));
                state.active.push_back(ActiveSliceEntry {
                    entity: e,
                    mesh: mesh3d.id(),
                    ready_frames: 0,
                    total_frames: 0,
                });
                state.marked += 1;
                added += 1;
            }

            if let Some(b) = bridge.as_deref() {
                if let Ok(mut guard) = b.0.lock() {
                    let g = &mut *guard;
                    g.watching.clear();
                    for entry in &state.active {
                        g.watching.insert(entry.mesh);
                    }
                    g.ready.retain(|id| g.watching.contains(id));
                }
            }

            let still_pending = !state.active.is_empty() || unmarked_total > added;
            set_pending(still_pending);
        } else {
            for (e, _) in &unmarked {
                // A solid core (solid_cores.rs) may go before this is applied.
                commands.entity(e).try_insert((NoFrustumCulling, Prewarmed));
                state.marked += 1;
            }
            set_pending(false);
        }
    } else {
        set_pending(false);
        clear_bridge();
        if state.marked > 0 || !state.active.is_empty() {
            for e in &marked {
                commands.entity(e).try_remove::<(NoFrustumCulling, Prewarmed)>();
            }
            state.active.clear();
            info!(
                "pipeline prewarm: {} meshes drawn unculled under the screen; {} pipelines asked by then",
                state.marked,
                gate.map_or(0, |g| g.asked())
            );
            state.marked = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_meshes_while_the_screen_is_up_and_clears_them_after() {
        let mut app = test_app();
        let mesh = app.world_mut().spawn(Mesh3d::default()).id();
        let own = app.world_mut().spawn((Mesh3d::default(), NoFrustumCulling)).id();
        let not_a_mesh = app.world_mut().spawn(Transform::default()).id();
        app.update();
        assert!(!app.world().entity(mesh).contains::<Prewarmed>(), "no loading screen: nothing");

        app.insert_resource(Screen(true, false));
        app.update();
        assert!(app.world().entity(mesh).contains::<NoFrustumCulling>());
        assert!(app.world().entity(mesh).contains::<Prewarmed>());
        assert!(!app.world().entity(own).contains::<Prewarmed>(), "its own NoFrustumCulling: left alone");
        assert!(!app.world().entity(not_a_mesh).contains::<NoFrustumCulling>());

        app.insert_resource(Screen(false, false));
        app.update();
        assert!(!app.world().entity(mesh).contains::<NoFrustumCulling>(), "the screen is down: culled again");
        assert!(!app.world().entity(mesh).contains::<Prewarmed>());
        assert!(app.world().entity(own).contains::<NoFrustumCulling>(), "another's NoFrustumCulling stays");
    }

    #[derive(Resource)]
    struct Screen(bool, bool);

    fn test_app() -> App {
        let mut app = App::new();
        app.init_resource::<PrewarmState>()
            .insert_resource(Screen(false, false))
            .add_systems(Update, (|s: Res<Screen>| (s.0, s.1)).pipe(prewarm));
        app
    }

    #[test]
    fn the_marks_come_off_once_the_screen_settles_and_stay_off_until_the_next() {
        let mut app = test_app();
        let mesh = app.world_mut().spawn(Mesh3d::default()).id();
        app.insert_resource(Screen(true, false));
        app.update();
        assert!(app.world().entity(mesh).contains::<Prewarmed>());

        app.insert_resource(Screen(true, true));
        app.update();
        assert!(!app.world().entity(mesh).contains::<NoFrustumCulling>(), "settling: culled before the screen drops");

        app.insert_resource(Screen(true, false));
        app.update();
        assert!(
            !app.world().entity(mesh).contains::<Prewarmed>(),
            "waiting again after it settled once: not marked again"
        );

        app.insert_resource(Screen(false, false));
        app.update();
        app.insert_resource(Screen(true, false));
        app.update();
        assert!(app.world().entity(mesh).contains::<Prewarmed>(), "the next screen warms again");
    }

    /// #5771: a seamless door's black after its swap warms the place entered like a travel's
    /// screen, and settles once that place is drawn; before the swap, or with no crossing,
    /// nothing warms.
    #[test]
    fn a_seamless_doors_black_after_its_swap_warms_like_a_screen() {
        use fnv_world::doorway::DoorFrame;
        use nvf_play::seamless::{DoorLink, Staged};
        #[derive(Resource, Default)]
        struct Seen((bool, bool));
        let mut app = App::new();
        app.init_resource::<Staged>().init_resource::<Seen>().add_systems(Update, screen_up.pipe(|In(s): In<(bool, bool)>, mut seen: ResMut<Seen>| seen.0 = s));
        let frame = DoorFrame { origin: [0.0; 3], n: [0.0, 1.0], half_width: 50.0, height: 150.0 };
        let dest = nvf_play::Location { world: 0xDA726, interior: Some(0x106185) };
        let link = DoorLink { door: 0x10636F, partner: 0x10618E, kind: fnv_sim::refs::LinkKind::ExteriorInterior, near: frame, far: frame, dest, cell: 0x106185, arrival: ([0.0; 3], 0.0) };
        let look = |app: &mut App| {
            app.update();
            app.world().resource::<Seen>().0
        };
        assert_eq!(look(&mut app), (false, false), "no crossing");
        app.world_mut().resource_mut::<Staged>().cross(link, 0.0);
        assert_eq!(look(&mut app), (false, false), "held, before its swap");
        app.world_mut().resource_mut::<Staged>().crossing.as_mut().expect("crossing").swapped = Some(0.2);
        assert_eq!(look(&mut app), (true, false), "black after the swap: warming");
        app.world_mut().resource_mut::<Staged>().crossing.as_mut().expect("crossing").drawn = Some(1.4);
        assert_eq!(look(&mut app), (true, true), "its place drawn: settling");
    }

    fn sliced_test_app(slice: usize) -> App {
        let mut app = App::new();
        app.init_resource::<PrewarmState>()
            .init_resource::<PrewarmPending>()
            .init_resource::<MeshUploadBridge>()
            .insert_resource(Screen(true, false))
            .add_systems(
                Update,
                (|s: Res<Screen>| (s.0, s.1)).pipe(
                    move |In((screen, settling)): In<(bool, bool)>,
                          commands: Commands,
                          state: ResMut<PrewarmState>,
                          pending: Option<ResMut<PrewarmPending>>,
                          bridge: Option<Res<MeshUploadBridge>>,
                          unmarked: Query<(Entity, &Mesh3d), UnmarkedMeshFilter>,
                          meshes: Query<&Mesh3d>,
                          marked: Query<Entity, With<Prewarmed>>,
                          gate: Option<Res<crate::pipeline_gate::PipelineGate>>| {
                        apply_prewarm(screen, settling, Some(slice), commands, state, pending, bridge, unmarked, meshes, marked, gate);
                    },
                ),
            );
        app
    }

    #[test]
    fn android_prewarm_slices_and_retires_unculled_window_across_frames() {
        let mut app = sliced_test_app(2);
        let meshes: Vec<Entity> = (0..5).map(|_| app.world_mut().spawn(Mesh3d::default()).id()).collect();

        let count_unculled = |w: &World| meshes.iter().filter(|&&e| w.entity(e).contains::<NoFrustumCulling>()).count();
        let count_prewarmed = |w: &World| meshes.iter().filter(|&&e| w.entity(e).contains::<Prewarmed>()).count();

        app.update();
        assert_eq!(count_unculled(app.world()), 2);
        assert_eq!(count_prewarmed(app.world()), 2);
        assert!(app.world().resource::<PrewarmPending>().0);

        app.update();
        assert_eq!(count_unculled(app.world()), 4);
        assert_eq!(count_prewarmed(app.world()), 4);

        // Frame 3 retires the first 2 from NoFrustumCulling (keeping Prewarmed) and adds the 5th.
        app.update();
        assert_eq!(count_unculled(app.world()), 3);
        assert_eq!(count_prewarmed(app.world()), 5);

        app.update();
        assert_eq!(count_unculled(app.world()), 1);
        assert_eq!(count_prewarmed(app.world()), 5);

        app.update();
        assert_eq!(count_unculled(app.world()), 0);
        assert_eq!(count_prewarmed(app.world()), 5);
        assert!(!app.world().resource::<PrewarmPending>().0);

        // Settling now clears Prewarmed so the next screen warms again.
        app.insert_resource(Screen(true, true));
        app.update();
        assert_eq!(count_unculled(app.world()), 0);
        assert_eq!(count_prewarmed(app.world()), 0);

        app.insert_resource(Screen(false, false));
        app.update();
        app.insert_resource(Screen(true, false));
        app.update();
        assert_eq!(count_unculled(app.world()), 2);
        assert_eq!(count_prewarmed(app.world()), 2);
    }

    #[test]
    fn android_early_settling_drains_remaining_backlog_and_late_meshes() {
        let mut app = sliced_test_app(2);
        let mut meshes: Vec<Entity> = (0..5).map(|_| app.world_mut().spawn(Mesh3d::default()).id()).collect();

        // First slice runs, then settling turns true early before all 5 meshes drain.
        app.update();
        assert!(app.world().resource::<PrewarmPending>().0);
        app.insert_resource(Screen(true, true));
        app.update();
        assert_eq!(
            meshes.iter().filter(|&&e| app.world().entity(e).contains::<Prewarmed>()).count(),
            4,
            "early settling must not abandon unfinished Android prewarm slices"
        );
        assert!(app.world().resource::<PrewarmPending>().0);

        // A late mesh spawns between slices while settling is still true.
        let late = app.world_mut().spawn(Mesh3d::default()).id();
        meshes.push(late);

        for _ in 0..4 {
            app.update();
        }
        assert!(
            meshes.iter().all(|&e| !app.world().entity(e).contains::<NoFrustumCulling>()),
            "all original and late meshes should draw and retire NoFrustumCulling"
        );
        assert!(
            !app.world().resource::<PrewarmPending>().0,
            "pending clears once all backlog and active batches finish"
        );
        // Settled frame with drained backlog now releases and clears Prewarmed.
        app.update();
        assert!(meshes.iter().all(|&e| !app.world().entity(e).contains::<Prewarmed>()));
        assert!(app.world().resource::<PrewarmState>().released);
    }

    #[test]
    fn android_deferred_mesh_upload_waits_for_readiness_with_bounded_fallback() {
        let mut app = sliced_test_app(4);
        let bridge = app.world().resource::<MeshUploadBridge>().clone();
        let mut mesh_assets = Assets::<Mesh>::default();
        let fast_h = mesh_assets.add(Cuboid::default());
        let deferred_h = mesh_assets.add(Cuboid::default());
        let stuck_h = mesh_assets.add(Cuboid::default());
        let fast_id = fast_h.id();
        let deferred_id = deferred_h.id();

        {
            let mut guard = bridge.0.lock().unwrap();
            guard.enabled = true;
            guard.ready.insert(fast_id);
        }

        let fast = app.world_mut().spawn(Mesh3d(fast_h)).id();
        let deferred = app.world_mut().spawn(Mesh3d(deferred_h)).id();
        let stuck = app.world_mut().spawn(Mesh3d(stuck_h)).id();

        app.update();
        for _ in 0..2 {
            app.update();
        }
        assert!(
            !app.world().entity(fast).contains::<NoFrustumCulling>(),
            "uploaded mesh retires after hold frames"
        );
        assert!(
            app.world().entity(deferred).contains::<NoFrustumCulling>(),
            "upload-deferred mesh keeps NoFrustumCulling until uploaded"
        );
        assert!(app.world().entity(stuck).contains::<NoFrustumCulling>());

        bridge.0.lock().unwrap().ready.insert(deferred_id);
        app.update();
        assert!(app.world().entity(deferred).contains::<NoFrustumCulling>());
        app.update();
        assert!(
            !app.world().entity(deferred).contains::<NoFrustumCulling>(),
            "deferred mesh retires after upload + hold frames"
        );

        for _ in 0..ANDROID_PREWARM_MAX_DEFER_FRAMES {
            app.update();
        }
        assert!(!app.world().entity(stuck).contains::<NoFrustumCulling>());
        assert!(!app.world().resource::<PrewarmPending>().0);
    }
}
