//! NVU-F local change 24: the named NVForever options that stand in for JIP LN patches and
//! live outside the tweak settings, handed to the scripts' game
//! (`fnv_game::optional_patches::PatchOptions`) for `GetOptionalPatch` to report.
//!
//! They reach a new game's scripts before any of them runs (`crate::script::run_scripts`).
//! They stay when a save is loaded (`Runtime::restore_save`), since the load's own scripts
//! run before the next frame's [`sync`]. And they follow a change made in the pause menu
//! ([`sync`]).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use fnv_game::optional_patches::PatchOptions;

/// The four settings, read together.
#[derive(SystemParam)]
pub struct PatchOptionSettings<'w> {
    localized_dt_dr: Option<Res<'w, crate::combat::LocalizedDtDr>>,
    sneak_bounding_box: Option<Res<'w, crate::player::SneakBoundingBox>>,
    location_load_screens: Option<Res<'w, crate::loading::LocationLoadScreens>>,
    quantity_select_short_keys: Option<Res<'w, crate::menu::QuantitySelectShortKeys>>,
}

impl PatchOptionSettings<'_> {
    /// The settings as they stand; one that is not there is off, as its default is.
    pub fn now(&self) -> PatchOptions {
        PatchOptions {
            localized_dt_dr: self.localized_dt_dr.as_deref().is_some_and(|s| s.0),
            sneak_bounding_box: self.sneak_bounding_box.as_deref().is_some_and(|s| s.0),
            location_load_screens: self.location_load_screens.as_deref().is_some_and(|s| s.0),
            quantity_select_short_keys: self.quantity_select_short_keys.as_deref().is_some_and(|s| s.0),
        }
    }
}

/// Hand the settings to the running game when they differ, and log the change.
pub(crate) fn sync(settings: PatchOptionSettings, script: Option<ResMut<crate::script::ScriptState>>) {
    let Some(mut script) = script else { return };
    let want = settings.now();
    // Looked at first, so a frame with nothing to hand over leaves the scripts' state unmarked.
    if script.rt.as_ref().is_none_or(|rt| rt.game.patch_options == want) {
        return;
    }
    if let Some(rt) = script.rt.as_mut() {
        info!("optional patches: the game takes {want:?}");
        rt.game.patch_options = want;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::ScriptState;
    use bevy::ecs::system::RunSystemOnce;

    fn options(app: &App) -> PatchOptions {
        app.world().resource::<ScriptState>().rt.as_ref().unwrap().game.patch_options
    }

    #[test]
    fn the_game_takes_the_settings_and_follows_a_change() {
        let mut app = App::new();
        app.insert_resource(ScriptState::over_no_plugins())
            .insert_resource(crate::combat::LocalizedDtDr(true))
            .insert_resource(crate::player::SneakBoundingBox(true))
            .insert_resource(crate::loading::LocationLoadScreens(false))
            .insert_resource(crate::menu::QuantitySelectShortKeys(true));
        assert_eq!(options(&app), PatchOptions::default(), "off until handed over");
        app.world_mut().run_system_once(sync).unwrap();
        let want = PatchOptions { localized_dt_dr: true, sneak_bounding_box: true, location_load_screens: false, quantity_select_short_keys: true };
        assert_eq!(options(&app), want);
        {
            let game = &app.world().resource::<ScriptState>().rt.as_ref().unwrap().game;
            assert!(game.optional_patch("bLocalizedDTDR") && game.optional_patch("bSneakBoundingBoxFix") && game.optional_patch("bQttSelectShortKeys"));
            assert!(!game.optional_patch("bLoadScreenFix"));
        }
        // Turned off in the pause menu: the next frame's answer follows.
        app.world_mut().resource_mut::<crate::combat::LocalizedDtDr>().0 = false;
        app.world_mut().run_system_once(sync).unwrap();
        assert!(!options(&app).localized_dt_dr);
        assert!(!app.world().resource::<ScriptState>().rt.as_ref().unwrap().game.optional_patch("bLocalizedDTDR"));
    }

    #[test]
    fn a_setting_that_is_not_there_is_off() {
        let mut app = App::new();
        app.insert_resource(ScriptState::over_no_plugins()).insert_resource(crate::loading::LocationLoadScreens(true));
        app.world_mut().run_system_once(sync).unwrap();
        assert_eq!(options(&app), PatchOptions { location_load_screens: true, ..Default::default() });
    }

    #[test]
    fn a_save_s_load_keeps_them() {
        let mut sim = crate::sim::test_world::sim(vec![], vec![]);
        let mut script = ScriptState::over_no_plugins();
        let rt = script.rt.as_mut().unwrap();
        let on = PatchOptions { localized_dt_dr: true, location_load_screens: true, ..Default::default() };
        rt.game.patch_options = on;
        let save = crate::script::with_world(rt, &mut sim, |rt| rt.game.snapshot());
        rt.restore_save(&mut sim, save).unwrap();
        assert_eq!(rt.game.patch_options, on, "the load's scripts run before the next sync");
        assert!(rt.game.optional_patch("bLocalizedDTDR"));
    }
}
