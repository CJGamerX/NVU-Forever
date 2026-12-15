//! NVU-F local change 24: what `GetOptionalPatch` answers.
//!
//! JIP LN NVSE's `GetOptionalPatch "name"` asks whether one of its optional engine patches
//! is on. The names are the `[GamePatches]` keys of `jip_nvse.ini`, and the answer is 0 or
//! 1 [documented: GECK wiki GetOptionalPatch, "patchEnabled:0/1"; the keys and their
//! comments in JIP LN NVSE's `jip_nvse.ini`]. NVForever reads no extender's INI for its
//! patches: each wanted patch is a named NVForever option of its own
//! (`docs/design/extender-compat.md` §8.4). So the answer here is whether NVForever does
//! what the named patch does [design]:
//!
//! - `uNPCPerks`: always 1. Every actor holds the perks scripts give it, and AddPerk,
//!   HasPerk and RemovePerk work on any actor (`crate::functions::player`). That is what
//!   the patch's first mode unlocks [documented: the `jip_nvse.ini` comment for
//!   `uNPCPerks`]. Its second mode's random trait and perks for human NPCs are not built.
//! - The five patches NVForever has as named options answer that option's live setting:
//!   `bNPCWeaponMods` (`npc-weapon-mods`), `bLocalizedDTDR` (`localized-dt-dr`),
//!   `bSneakBoundingBoxFix` (`sneak-bounding-box`), `bLoadScreenFix`
//!   (`location-load-screens`) and `bQttSelectShortKeys` (`quantity-select-short-keys`).
//! - Any other name: 0, as JIP LN answers a name it does not know [observed: gaps2].
//!
//! `SetOptionalPatch` changes nothing: the options are the player's settings [design].
//! It answers 0, as for a name JIP LN does not know [observed: gaps4].

use crate::game::Game;

/// The named NVForever options that stand in for JIP LN patches and that the engine keeps
/// outside [`crate::tweaks::Tweaks`] (`npc-weapon-mods` is a tweak). The engine sets them
/// from its settings; all are off by default, as the options are.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PatchOptions {
    /// `localized-dt-dr`, for JIP LN's `bLocalizedDTDR`.
    pub localized_dt_dr: bool,
    /// `sneak-bounding-box`, for `bSneakBoundingBoxFix`.
    pub sneak_bounding_box: bool,
    /// `location-load-screens`, for `bLoadScreenFix`.
    pub location_load_screens: bool,
    /// `quantity-select-short-keys`, for `bQttSelectShortKeys`.
    pub quantity_select_short_keys: bool,
}

impl Game<'_> {
    /// `GetOptionalPatch name`: whether NVForever does what JIP LN's patch `name` does
    /// (module notes). A name matches whatever its case [design].
    pub fn optional_patch(&self, name: &str) -> bool {
        let o = &self.patch_options;
        match name.to_ascii_lowercase().as_str() {
            "unpcperks" => true,
            "bnpcweaponmods" => self.tweaks.npc_weapon_mods,
            "blocalizeddtdr" => o.localized_dt_dr,
            "bsneakboundingboxfix" => o.sneak_bounding_box,
            "bloadscreenfix" => o.location_load_screens,
            "bqttselectshortkeys" => o.quantity_select_short_keys,
            _ => false,
        }
    }
}

#[cfg(test)]
#[path = "optional_patches_tests.rs"]
mod tests;
