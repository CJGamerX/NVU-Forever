//! The shipped play schedule, built (#7899): Bevy's default plugins as the game takes them,
//! without a window, a GPU or a sound device, then [`nvf_play::PlayPlugin`] over a stub
//! load order of one small plugin made here (no game data), then every schedule of the
//! app initialized as the first frame would. A build error (a cycle, a set ordered against
//! itself, a system added twice where others order against it) fails here instead of at
//! a player's start, and so does a pair of systems that both touch the script runtime
//! ([`nvf_play::script::ScriptState`]), combat ([`nvf_play::combat::Combat`]) or the
//! player's moves ([`nvf_play::player::MoveIntent`]), one of them writing, with no order
//! between them: Bevy's ambiguity detection for those three resources. Such a pair runs in
//! whichever order the executor picks, which can change when an unrelated system is added
//! [documented: bevy_ecs 0.20 `ScheduleBuildSettings::ambiguity_detection`].
//!
//! Nothing is run: no system reads or writes the player's files (settings, key bindings,
//! saves), as the play mode's start would.

use bevy::ecs::component::ComponentId;
use bevy::prelude::*;
use fnv_esm::raw::{write_subrecords, Subrecord};
use std::any::TypeId;

fn sub(sig: &[u8; 4], data: Vec<u8>) -> Subrecord {
    Subrecord { sig: *sig, data, extended: false }
}

fn z(text: &str) -> Vec<u8> {
    [text.as_bytes(), &[0]].concat()
}

/// A record as the plugin format lays it out (docs/spec-notes/esm-format.md): signature,
/// data size, flags, FormID, version control info, form version 15, then the subrecords.
fn record(sig: &[u8; 4], flags: u32, id: u32, subs: &[Subrecord]) -> Vec<u8> {
    let body = write_subrecords(subs);
    [&sig[..], &(body.len() as u32).to_le_bytes(), &flags.to_le_bytes(), &id.to_le_bytes(), &[0; 4], &15u16.to_le_bytes(), &[0; 2], &body].concat()
}

fn group(sig: &[u8; 4], body: &[u8]) -> Vec<u8> {
    [&b"GRUP"[..], &((24 + body.len()) as u32).to_le_bytes(), &sig[..], &0i32.to_le_bytes(), &[0; 8], body].concat()
}

/// The stub load order: one master with its header and the player's base record.
fn stub_data() -> nvf_play::PlayData {
    let header = record(b"TES4", 1, 0, &[sub(b"HEDR", [1.34f32.to_le_bytes(), 0u32.to_le_bytes(), 0x1000u32.to_le_bytes()].concat())]);
    let player = record(b"NPC_", 0, fnv_sim::FormId::PLAYER_BASE.0, &[sub(b"EDID", z("Player")), sub(b"DATA", [100i32.to_le_bytes().to_vec(), vec![5; 7]].concat())]);
    let plugin = fnv_esm::Plugin::parse(&[header, group(b"NPC_", &player)].concat(), "ScheduleStub.esm".into()).unwrap();
    let plugins = Box::leak(vec![plugin].into_boxed_slice());
    let lo = Box::leak(Box::new(fnv_esm::LoadOrder::new(plugins).unwrap()));
    let schema = Box::leak(Box::new(fnv_esm::Schema::load_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/fnv")).unwrap()));
    nvf_play::PlayData {
        lo,
        schema,
        index: Box::leak(Box::default()),
        world: 0,
        interior: None,
        eye: [0.0; 3],
        heading_deg: 0.0,
        pitch_deg: 0.0,
        auto_walk: 0.0,
        start_at_cell_spot: false,
        packages: false,
    }
}

/// The app as nvforever's `--play` builds it, as far as this crate can: Bevy's default
/// plugins with nvforever's choices (engine/nvforever/src/main.rs), less what needs a
/// window, a GPU or a sound device, then the play mode's plugins.
fn play_app() -> App {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .build()
            // No GPU: the renderer's plugins are built, without a render world.
            .set(bevy::render::RenderPlugin {
                render_creation: bevy::render::settings::WgpuSettings { backends: None, ..default() }.into(),
                ..default()
            })
            .set(WindowPlugin { primary_window: None, exit_condition: bevy::window::ExitCondition::DontExit, close_when_requested: false, ..default() })
            .disable::<bevy::winit::WinitPlugin>()
            .disable::<bevy::log::LogPlugin>()
            // As nvforever: its own sound output, and the parts of Bevy the game never uses.
            .disable::<bevy::audio::AudioPlugin>()
            .disable::<bevy::sprite::SpritePlugin>()
            .disable::<bevy::world_serialization::WorldSerializationPlugin>()
            .disable::<bevy::animation::AnimationPlugin>()
            .disable::<bevy::clipboard::ClipboardPlugin>()
            .disable::<bevy::ui_widgets::ButtonPlugin>()
            .disable::<bevy::ui_widgets::CheckboxPlugin>()
            .disable::<bevy::ui_widgets::TextInputPlugin>()
            .disable::<bevy::ui_widgets::ListBoxPlugin>()
            .disable::<bevy::ui_widgets::MenuPlugin>()
            .disable::<bevy::ui_widgets::DialogPlugin>()
            .disable::<bevy::ui_widgets::ModalDialogPlugin>()
            .disable::<bevy::ui_widgets::popover::PopoverPlugin>()
            .disable::<bevy::ui_widgets::RadioGroupPlugin>()
            .disable::<bevy::ui_widgets::ScrollAreaPlugin>()
            .disable::<bevy::ui_widgets::ScrollbarPlugin>()
            .disable::<bevy::ui_widgets::SliderPlugin>()
            .disable::<bevy::ui_widgets::TabPlugin>()
            .disable::<bevy::input_focus::pointer_focus::PointerFocusPlugin>(),
    );
    app.add_plugins(nvf_play::PlayPlugin(stub_data())).add_plugins(nvf_play::doors::DoorsPlugin);
    app.finish();
    app.cleanup();
    app
}

/// The resources whose unordered pairs fail the test (#7899).
fn watched(world: &World) -> Vec<(ComponentId, &'static str)> {
    let id = |t: TypeId| world.components().get_id(t);
    [
        (id(TypeId::of::<nvf_play::script::ScriptState>()), "ScriptState"),
        (id(TypeId::of::<nvf_play::combat::Combat>()), "Combat"),
        (id(TypeId::of::<nvf_play::player::MoveIntent>()), "MoveIntent"),
    ]
    .into_iter()
    .filter_map(|(c, n)| Some((c?, n)))
    .collect()
}

#[test]
fn the_play_schedule_builds_and_orders_what_scripts_combat_and_moves_share() {
    let mut app = play_app();
    let world = app.world_mut();
    let labels: Vec<_> = world.resource::<Schedules>().iter().map(|(l, _)| l.intern()).collect();
    let mut errors = Vec::new();
    let mut pairs = Vec::new();
    let mut systems = 0;
    for label in labels {
        world.schedule_scope(label, |world, schedule| {
            if let Err(e) = schedule.initialize(world) {
                errors.push(format!("{label:?}: {}", e.to_string(schedule.graph(), world)));
                return;
            }
            systems += schedule.systems_len();
            let watched = watched(world);
            for (a, b, on) in schedule.graph().conflicting_systems().iter() {
                let names: Vec<&str> = watched.iter().filter(|(id, _)| on.contains(id)).map(|(_, n)| *n).collect();
                if names.is_empty() {
                    continue;
                }
                let graph = schedule.graph();
                let name = |k| graph.get_node_name(&bevy::ecs::schedule::NodeId::System(k));
                pairs.push(format!("{label:?}: {} / {} on {}", name(*a), name(*b), names.join(", ")));
            }
        });
    }
    assert!(errors.is_empty(), "schedules that do not build:\n{}", errors.join("\n"));
    // The play mode's systems are there (a stub that dropped them would pass anything).
    assert!(systems > 1000, "only {systems} systems");
    pairs.sort();
    assert!(pairs.is_empty(), "{} pairs with no order between them:\n{}", pairs.len(), pairs.join("\n"));
}
