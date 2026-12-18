//! NVU-F local change 34: **a mod's interface pictures keep their look under Menu Font
//! Sharp** [design: owner 2026-12-17, "there was a change in .10 ... It changed the UI files.
//! Need desert ranger interface functional again"].
//!
//! - **What changed in 0.10.0.** Upstream's #5223 made the Menu Font row's Sharp draw the
//!   HUD, the menus and the minigames as well. They are drawn in Roboto Condensed, with vector
//!   lines in place of the game's pictures (`crate::vector_hud`, `crate::vector_menu`;
//!   docs/design/sharp-interface.md). Before that, Sharp drew only the main and pause menus
//!   and Quick Loot. A mod that restyles the interface's pictures showed under 0.9.2 with
//!   Sharp, and under 0.10.0 it is never drawn. Desert Ranger Interface is one: it ships the
//!   shared sheet `textures\interface\interfaceshared0.dds` at 4096 texels, and the HUD's
//!   radiation bracket, compass ticks and grenade ring as their own files [observed: the
//!   owner's 0.10.0 runs of 2026-12-17 log "the HUD, menus and minigames in the sharp
//!   (Roboto Condensed) font"; the mod's files; `fnvtool vfs mods --path` gives the sheet
//!   to the mod].
//! - **The rule.** When the copy the game reads of any file the sharp lines stand in for is
//!   a mod's, the screens over the view keep the game's pictures and font, whatever the row
//!   says (`crate::vector_font::follow_menu_font`). A mod's copy is a loose file, or one in an
//!   archive the game does not ship (`fnv_vfs::is_game_archive`); `crate::tiles::vanilla`
//!   tells a mod's menu file the same way. The files are listed in [`mod_file`]. The main
//!   and pause menus and Quick Loot still follow the row
//!   (`crate::pause::MenuFont::drawn_sharp`), as before 0.10.0 [design].
//! - It is found once at start ([`detect`]), and one line names the file and the mod. The
//!   Box Background and Subtitle Position rows then change nothing, because they act on the
//!   sharp screens only.
//! - **Left alone:**
//!   - a mod's own new pictures, such as a widget's;
//!   - item icons, and the local map's icons, which icon packs restyle (the sharp lines
//!     stand in for the door icon only on the compass, under a tweak);
//!   - the Pip-Boy, which Sharp never draws.

use crate::interface::{atlas_index, AtlasPiece, Pictures, ATLAS_INDEX};
use bevy::prelude::*;
use std::collections::HashMap;

/// The HUD's pictures read through the shared atlas (`crate::interface::Pictures`) that the
/// sharp lines stand in for, as the interface names them:
/// - the corner brackets and the compass strip (`crate::hud`'s `load_art`);
/// - the crosshairs and the prompt's divider (`crate::reticle`);
/// - the corner message's bracket (`crate::corner_messages`);
/// - the quest messages' boxes (`crate::quest_messages`).
pub const ATLAS_PICTURES: [&str; 9] = [
    "interface\\hud\\glow_hud_left_seperatorglow.dds",
    "interface\\hud\\glow_hud_right_seperatorglow.dds",
    "interface\\hud\\glow_hud_comp_direction_strip.dds",
    "interface\\hud\\glow_crosshair.dds",
    "interface\\hud\\glow_crosshair_filled.dds",
    "interface\\hud\\glow_hud_bottom_info_seperator_divider.dds",
    "interface\\icons\\mood\\glow_messages_seperator_left.dds",
    "interface\\shared\\marker\\glow_square_small.dds",
    "interface\\shared\\marker\\glow_square_filled_small.dds",
];

/// The pictures read from their own files that the sharp lines stand in for:
/// - the enemy's bracket and the condition bar's arrows (`crate::hud`);
/// - the experience meter's bracket and pointer (`crate::xp_meter`);
/// - the radiation meter's bracket and pointer (`crate::radiation`);
/// - the compass's tick and marks (`crate::compass`);
/// - the grenade ring (`crate::grenade_indicator`);
/// - the "How many?" prompt's ticks (`crate::menu::look`).
///
/// The base game ships each of them on its own as well as in the shared sheet [observed:
/// `fnvtool bsa list` of `Fallout - Textures2.bsa`].
pub const OWN_FILES: [&str; 13] = [
    "textures\\interface\\hud\\glow_enemy_health_seperator.dds",
    "textures\\interface\\shared\\arrow\\repair_meter_pips.dds",
    "textures\\interface\\hud\\glow_xp_bar_over.dds",
    "textures\\interface\\hud\\glow_xp_bar_pointer.dds",
    "textures\\interface\\hud\\glow_messages_radiation_seperator_right.dds",
    "textures\\interface\\hud\\glow_messages_radiation_seperator_arrow.dds",
    "textures\\interface\\hud\\glow_hud_tick_mark.dds",
    "textures\\interface\\hud\\glow_hud_compass_landmark.dds",
    "textures\\interface\\hud\\glow_hud_compass_landmark_discovered.dds",
    "textures\\interface\\hud\\glow_hud_compass_objective_marker.dds",
    "textures\\interface\\hud\\glow_hud_compass_pc_marker.dds",
    "textures\\interface\\hud\\explosive_indicator.dds",
    "textures\\interface\\hud\\hud_tick_mark.dds",
];

/// The shared atlas's sheet. It is checked even when the index cannot be read
/// [documented: interfaceshared.tai's heading, "InterfaceShared<idx>.dds"; observed: the base
/// game's index names this one sheet, `Fallout - Textures2.bsa`].
pub const FIRST_SHEET: &str = "textures\\interface\\interfaceshared0.dds";

/// Who restyles the interface's pictures, found at start ([`detect`]).
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct ModInterface {
    /// The first of [`mod_file`]'s files that a mod gives, and who gives it: the mod's
    /// folder, or an archive's name. `None`: the game's own pictures.
    pub by: Option<(String, String)>,
}

impl ModInterface {
    /// Whether a mod gives the pictures. If so, the screens over the view keep them, and the
    /// game's font, whatever the Menu Font row says.
    pub fn keeps_game_look(&self) -> bool {
        self.by.is_some()
    }
}

/// Whether the screens over the view may follow the Menu Font row's Sharp: unless a mod
/// gives the pictures the sharp lines stand in for (`mods`, [`ModInterface`]).
pub fn lets_sharp(mods: Option<&ModInterface>) -> bool {
    !mods.is_some_and(ModInterface::keeps_game_look)
}

/// Whether a source the VFS names (`"loose"`, or an archive's name) is a mod's: a loose file,
/// or an archive the game does not ship. This is the test `crate::tiles::vanilla` makes for a
/// mod's menu file.
pub fn is_mods(source: &str) -> bool {
    source == "loose" || !fnv_vfs::is_game_archive(source)
}

/// The first file the sharp lines stand in for whose copy the game reads is a mod's, with
/// its source as `source_of` names it (`"loose"`, or an archive's name). `None` when the
/// game's own files give them all. The files, in order:
/// 1. the shared atlas index ([`ATLAS_INDEX`]);
/// 2. [`FIRST_SHEET`], and every other sheet `index` names, under `textures\interface\` (as
///    `crate::interface::Pictures::locate` reads them);
/// 3. [`ATLAS_PICTURES`], where they are read from: their sheet, or their own file when
///    `index` lacks them;
/// 4. [`OWN_FILES`].
pub fn mod_file<'a>(index: &HashMap<String, AtlasPiece>, source_of: impl Fn(&str) -> Option<&'a str>) -> Option<(String, &'a str)> {
    let mut sheets: Vec<String> = index.values().map(|p| format!("textures\\interface\\{}", p.atlas)).filter(|s| s != FIRST_SHEET).collect();
    sheets.sort();
    sheets.dedup();
    let mut pictures = Pictures::with_atlas(index.clone());
    let through_atlas: Vec<String> = ATLAS_PICTURES.iter().map(|p| pictures.locate(p, None, &|_| None).texture).collect();
    std::iter::once(ATLAS_INDEX.to_string())
        .chain(std::iter::once(FIRST_SHEET.to_string()))
        .chain(sheets)
        .chain(through_atlas)
        .chain(OWN_FILES.iter().map(|f| (*f).to_string()))
        .find_map(|file| source_of(&file).filter(|s| is_mods(s)).map(|s| (file, s)))
}

/// Who gives `file`, whose source the VFS names `source`. For an archive, its name. For a
/// loose file, the folder of the mod it lies in (the loose root, under Mod Organizer 2 the
/// mod's folder). For a loose file in the game's Data folder, its path.
pub fn giver(vfs: &fnv_vfs::Vfs, file: &str, source: &str) -> String {
    if source != "loose" {
        return source.to_string();
    }
    let Some(path) = vfs.loose_path(file) else { return source.to_string() };
    vfs.loose_roots()
        .iter()
        .rev()
        .find(|root| root.as_path() != vfs.data_dir() && path.starts_with(root))
        .and_then(|root| root.file_name())
        .map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// Find who restyles the interface's pictures, once at start, and tell it (module notes).
pub fn detect(mut commands: Commands, data: Option<Res<nvf_assets::GameData>>) {
    let Some(data) = data.as_deref() else { return };
    let index = data.read(ATLAS_INDEX).map(|b| atlas_index(&String::from_utf8_lossy(&b))).unwrap_or_default();
    let Some((file, source)) = mod_file(&index, |f| data.vfs.source_of(f)) else { return };
    let by = giver(&data.vfs, &file, source);
    info!(
        "interface: {by} gives {file}: the HUD, menus and minigames keep the game's pictures and font whatever the Menu Font row says; Sharp draws the main and pause menus and Quick Loot (NVU-F change 34)"
    );
    commands.insert_resource(ModInterface { by: Some((file, by)) });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    const SHEET: &str = FIRST_SHEET;
    const BASE: &str = "Fallout - Textures2.bsa";

    /// The base game's index, as far as these files go: every atlas picture on sheet 0
    /// [observed: interfaceshared.tai in `Fallout - Textures2.bsa`].
    fn base_index() -> HashMap<String, AtlasPiece> {
        ATLAS_PICTURES
            .iter()
            .map(|p| (crate::interface::file_name(p), AtlasPiece { atlas: "interfaceshared0.dds".into(), rect: [0.0, 0.0, 0.1, 0.1] }))
            .collect()
    }

    /// A source for every file: `mods` name theirs, every other file is the base game's.
    fn sources<'a>(mods: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<&'a str> + 'a {
        move |f: &str| Some(mods.iter().find(|(m, _)| m.eq_ignore_ascii_case(f)).map_or(BASE, |(_, s)| *s))
    }

    #[test]
    fn the_base_game_gives_every_file() {
        assert_eq!(mod_file(&base_index(), sources(&[])), None);
        // Nothing found at all (no game data) is not a mod's either.
        assert_eq!(mod_file(&base_index(), |_| None), None);
        // The base game's other archives and the DLCs' are the game's own.
        assert_eq!(mod_file(&base_index(), |_| Some("Update.bsa")), None);
        assert_eq!(mod_file(&base_index(), |_| Some("DeadMoney - Main.bsa")), None);
    }

    #[test]
    fn a_mods_sheet_restyles_the_interface_loose_or_in_its_archive() {
        let loose = [(SHEET, "loose")];
        assert_eq!(mod_file(&base_index(), sources(&loose)), Some((SHEET.to_string(), "loose")));
        let packed = [("Textures\\Interface\\InterfaceShared0.dds", "DesertRangerInterface.bsa")];
        assert_eq!(mod_file(&base_index(), sources(&packed)), Some((SHEET.to_string(), "DesertRangerInterface.bsa")));
    }

    #[test]
    fn a_mods_index_or_another_sheet_it_names_restyles_the_interface() {
        assert_eq!(mod_file(&base_index(), sources(&[(ATLAS_INDEX, "loose")])), Some((ATLAS_INDEX.to_string(), "loose")));
        let mut index = base_index();
        index.insert("glow_crosshair.dds".into(), AtlasPiece { atlas: "interfaceshared1.dds".into(), rect: [0.0, 0.0, 0.1, 0.1] });
        let second = "textures\\interface\\interfaceshared1.dds";
        assert_eq!(mod_file(&index, sources(&[(second, "loose")])), Some((second.to_string(), "loose")));
    }

    #[test]
    fn a_mods_own_file_of_a_hud_picture_read_on_its_own_restyles_the_interface() {
        for file in OWN_FILES {
            assert_eq!(mod_file(&base_index(), sources(&[(file, "loose")])), Some((file.to_string(), "loose")), "{file}");
        }
    }

    #[test]
    fn an_atlas_pictures_own_file_counts_only_when_the_index_lacks_it() {
        // The base game's index has the bracket: a loose copy of its own file is not what
        // the HUD reads, so the sharp lines are not standing in for it.
        let bracket = "textures\\interface\\hud\\glow_hud_left_seperatorglow.dds";
        assert_eq!(mod_file(&base_index(), sources(&[(bracket, "loose")])), None);
        // An index without the crosshair: its own file is read, and a mod's copy counts.
        let mut index = base_index();
        index.remove("glow_crosshair.dds");
        let cross = "textures\\interface\\hud\\glow_crosshair.dds";
        assert_eq!(mod_file(&index, sources(&[(cross, "loose")])), Some((cross.to_string(), "loose")));
    }

    #[test]
    fn a_mods_other_pictures_leave_the_sharp_lines() {
        let others = [
            ("textures\\interface\\icons\\local map\\icon_local_door.dds", "loose"),
            ("textures\\interface\\icons\\pipboyimages\\items\\items_stimpack.dds", "loose"),
            ("textures\\helmet overlay\\interface\\hud\\t45d.dds", "loose"),
            ("textures\\interface\\hud\\glow_hud_compass_objective_marker_above.dds", "loose"),
        ];
        assert_eq!(mod_file(&base_index(), sources(&others)), None);
    }

    #[test]
    fn the_row_is_followed_unless_a_mod_gives_the_pictures() {
        assert!(lets_sharp(None));
        assert!(lets_sharp(Some(&ModInterface::default())));
        assert!(!lets_sharp(Some(&ModInterface { by: Some((SHEET.into(), "Desert Ranger Interface 3.2".into())) })));
    }

    /// Each file listed is one the screens' code reads, so the lists follow the code: a
    /// path is in the module the lists name for it.
    #[test]
    fn the_lists_name_the_files_the_screens_read() {
        let hud = include_str!("hud.rs");
        let code = [
            ("glow_hud_left_seperatorglow", hud),
            ("glow_hud_right_seperatorglow", hud),
            ("glow_hud_comp_direction_strip", hud),
            ("glow_enemy_health_seperator", hud),
            ("interface\\\\shared\\\\arrow\\\\repair_meter_pips.dds", hud),
            ("interface\\\\hud\\\\glow_crosshair.dds", include_str!("reticle.rs")),
            ("interface\\\\hud\\\\glow_crosshair_filled.dds", include_str!("reticle.rs")),
            ("interface\\\\hud\\\\glow_hud_bottom_info_seperator_divider.dds", include_str!("reticle.rs")),
            ("interface\\\\icons\\\\mood\\\\glow_messages_seperator_left.dds", include_str!("corner_messages.rs")),
            ("interface\\\\shared\\\\marker\\\\glow_square_small.dds", include_str!("quest_messages.rs")),
            ("interface\\\\shared\\\\marker\\\\glow_square_filled_small.dds", include_str!("quest_messages.rs")),
            ("textures\\\\interface\\\\hud\\\\glow_xp_bar_over.dds", include_str!("xp_meter.rs")),
            ("textures\\\\interface\\\\hud\\\\glow_xp_bar_pointer.dds", include_str!("xp_meter.rs")),
            ("textures\\\\interface\\\\hud\\\\glow_messages_radiation_seperator_right.dds", include_str!("radiation.rs")),
            ("textures\\\\interface\\\\hud\\\\glow_messages_radiation_seperator_arrow.dds", include_str!("radiation.rs")),
            ("textures\\\\interface\\\\hud\\\\glow_hud_tick_mark.dds", include_str!("compass.rs")),
            ("textures\\\\interface\\\\hud\\\\glow_hud_compass_landmark.dds", include_str!("compass.rs")),
            ("textures\\\\interface\\\\hud\\\\glow_hud_compass_landmark_discovered.dds", include_str!("compass.rs")),
            ("textures\\\\interface\\\\hud\\\\glow_hud_compass_objective_marker.dds", include_str!("compass.rs")),
            ("textures\\\\interface\\\\hud\\\\glow_hud_compass_pc_marker.dds", include_str!("compass.rs")),
            ("textures\\\\interface\\\\hud\\\\explosive_indicator.dds", include_str!("grenade_indicator.rs")),
            ("textures\\\\interface\\\\hud\\\\hud_tick_mark.dds", include_str!("menu/look.rs")),
        ];
        for (path, source) in code {
            assert!(source.contains(path), "{path} is not in its module any more");
        }
        // Every listed file has its line above.
        let listed: Vec<String> = ATLAS_PICTURES.iter().chain(OWN_FILES.iter()).map(|p| crate::interface::file_name(p).trim_end_matches(".dds").to_string()).collect();
        for name in &listed {
            assert!(code.iter().any(|(path, _)| path.contains(name.as_str())), "{name} has no module to check");
        }
        assert_eq!(listed.len(), code.len());
    }

    /// A folder of the files `files` names, each holding its own name.
    fn folder(root: &std::path::Path, files: &[&str]) {
        for f in files {
            let p = root.join(f.replace('\\', "/"));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, f.as_bytes()).unwrap();
        }
    }

    #[test]
    fn a_mod_folders_sheet_is_found_and_named_at_start() {
        let root = tempfile::tempdir().unwrap();
        let (data, mod_dir, other) = (root.path().join("Data"), root.path().join("mods/Desert Ranger Interface 3.2"), root.path().join("mods/Some Widget"));
        std::fs::create_dir_all(&data).unwrap();
        folder(&mod_dir, &["textures\\Interface\\interfaceshared0.dds", "textures\\Interface\\HUD\\glow_messages_radiation_seperator_right.dds"]);
        folder(&other, &["textures\\interface\\somewidget\\frame.dds"]);
        let vfs = fnv_vfs::Vfs::open_for_plugins_layered(&data, &[other.clone(), mod_dir.clone()], &["FalloutNV.esm"]).unwrap();
        // No index here (no base archive): the first sheet is still looked at, and it is the
        // mod's; who gives it is the mod's folder.
        assert_eq!(giver(&vfs, SHEET, "loose"), "Desert Ranger Interface 3.2");
        assert_eq!(giver(&vfs, SHEET, "DesertRangerInterface.bsa"), "DesertRangerInterface.bsa");

        let mut app = App::new();
        app.insert_resource(nvf_assets::GameData::new(Arc::new(vfs), Arc::new(fnv_nif::Schema::default())));
        app.add_systems(Startup, detect);
        app.update();
        let found = app.world().get_resource::<ModInterface>().cloned();
        assert_eq!(found, Some(ModInterface { by: Some((SHEET.into(), "Desert Ranger Interface 3.2".into())) }));
    }

    #[test]
    fn a_loose_file_in_the_games_data_folder_is_named_by_its_path() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("Data");
        folder(&data, &["textures\\interface\\hud\\explosive_indicator.dds"]);
        let vfs = fnv_vfs::Vfs::open_for_plugins_layered(&data, &[], &["FalloutNV.esm"]).unwrap();
        let file = "textures\\interface\\hud\\explosive_indicator.dds";
        assert_eq!(mod_file(&HashMap::new(), |f| vfs.source_of(f)), Some((file.to_string(), "loose")));
        let named = giver(&vfs, file, "loose");
        assert!(named.ends_with("explosive_indicator.dds") && named.contains("Data"), "{named}");
    }

    #[test]
    fn without_a_mods_pictures_nothing_is_kept_at_start() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("Data");
        std::fs::create_dir_all(&data).unwrap();
        let vfs = fnv_vfs::Vfs::open_for_plugins_layered(&data, &[], &["FalloutNV.esm"]).unwrap();
        let mut app = App::new();
        app.insert_resource(nvf_assets::GameData::new(Arc::new(vfs), Arc::new(fnv_nif::Schema::default())));
        app.add_systems(Startup, detect);
        app.update();
        assert!(app.world().get_resource::<ModInterface>().is_none());
    }

    /// The Menu Font row at Sharp with a mod's pictures: the screens over the view stay in the
    /// game's look (`crate::vector_font::follow_menu_font`). No test sets the sharp flag on,
    /// so this one only ever sees it off unless the rule is broken.
    #[test]
    fn the_row_at_sharp_leaves_the_screens_in_the_games_look_with_a_mods_pictures() {
        let mut app = App::new();
        app.insert_resource(crate::pause::MenuFont { sharp: true })
            .insert_resource(ModInterface { by: Some((SHEET.into(), "Desert Ranger Interface 3.2".into())) })
            .init_resource::<Assets<bevy::text::Font>>()
            .add_systems(Update, crate::vector_font::follow_menu_font);
        app.update();
        assert!(!crate::vector_font::sharp());
    }
}
