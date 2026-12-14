//! Cloud height (#4727, part B): a Graphics row that lifts the base of the volumetric clouds the
//! archetype march draws (docs/design/graphics-enhanced.md §3.23, "Cloud height").
//!
//! - **What it moves** [design, 14 Dec 2026]: the archetype march only, the clouds drawn while
//!   Physical lighting and Volumetric clouds are both on (cloud_archetypes.rs
//!   [`crate::cloud_archetypes::CloudMarch::Archetype`]). The refined march (Volumetric clouds on,
//!   Physical lighting off) keeps the cloud shadows' plane, as before. The row is greyed whenever
//!   the archetype clouds are not drawn (settings.rs `cloud_height_status`, nvf-settings-layout
//!   `NEEDS`).
//! - **How far** [design]: the base's height over the ground reference (the cloud shadows' plane
//!   above the worldspace's land median, cloud_shadows.rs `plane_above_ground`, 20,000 units) times
//!   a factor; the raise over today's base is `(factor - 1) x` that height ([`raise_for`]). The
//!   fair lift and the storm drop stay offsets over the raised base, the slab keeps its thickness,
//!   and the cirrus veil and the high layer keep their offsets above the slab (the march measures
//!   them from the base it is given). The horizon bend is worked out from the raised height
//!   (cloud_archetypes.rs `archetype_plane`), so the base still meets the ground reference's
//!   horizontal at the same distance.
//! - **Size** [design]: the clouds keep their real size: the maps' spans
//!   (`ARCHETYPE_WORLD_SPAN`) do not scale with the height, so higher clouds read smaller from
//!   the ground and more of them are in view.
//! - **The steps** [design: a first proposal, to be chosen by look from stills at a plain and at
//!   a peak, not from real cloud-base heights]: Default 1x (today's picture, bit for bit), High
//!   1.5x, Higher 2.5x, Highest 4x ([`CHOICES`]).
//! - **Live** [design]: the height in force is a resource ([`CloudHeight`]), not read once at the
//!   start. A change of the row while the archetype clouds draw is eased over [`EASE_SECS`] of
//!   real time (a smoothstep from the height in force), so it does not pop; at the first frame
//!   and while they do not draw it applies at once. Each change of the height asked for is
//!   logged in one line (`cloud height: ...`).
//! - **The developer aid**: `NVF_PLAY_DEBUG_CLOUD_HEIGHT=<factor>` (builds with the developer
//!   aids only, dev_aids.rs; 1.0 to 6.0; unset: the row's) takes the place of the row's factor,
//!   so a ladder of stills can be shot before the steps are fixed.
//! - **Known limit** [hypothesis, not looked at]: the clouds' aerial perspective is read from the
//!   frustum table, which reaches 360,000 units (physical_aerial.rs `AERIAL_MAX_DISTANCE`); a
//!   farther hit reads its last slice (medium_trace.wesl `medium_apply_aerial` clamps the
//!   distance). The bend keeps the base's horizon at the same distance at every step, but at a
//!   given elevation a higher base is hit farther away, so more of the raised deck reads the last
//!   slice. The march's light shafts under the deck cap their offset toward the sun at 260,000
//!   units (cloud_archetype_march.wesl), which a raised base reaches at a higher sun. Neither
//!   table is changed for it.

use bevy::prelude::*;
use fnv_world::sky::smoothstep;
use std::ops::RangeInclusive;

/// The row's key, its label and its note (our own words).
pub const KEY: &str = "cloud-height";
pub const LABEL: &str = "Cloud height";
pub const NOTE: &str = "How high the volumetric clouds float: higher, they look smaller and more of them show. Physical lighting only. Not in the original.";

/// The row's choices: name and factor of the base's height over the land, Default first
/// (module notes: a first proposal).
pub const CHOICES: [(&str, f32); 4] = [("Default", 1.0), ("High", 1.5), ("Higher", 2.5), ("Highest", 4.0)];

/// The developer aid in place of the row's factor, and its range.
pub const AID: &str = "NVF_PLAY_DEBUG_CLOUD_HEIGHT";
pub const AID_RANGE: RangeInclusive<f32> = 1.0..=6.0;

/// Real seconds a change of the row takes while the archetype clouds draw [design: long enough
/// not to pop, short enough to see the new height while the menu is still open].
pub const EASE_SECS: f32 = 1.5;

/// The row's choice: an index into [`CHOICES`] (Default when the row was never set).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CloudHeightSetting(pub usize);

impl CloudHeightSetting {
    fn choice(self) -> (&'static str, f32) {
        CHOICES[self.0.min(CHOICES.len() - 1)]
    }

    pub fn name(self) -> &'static str {
        self.choice().0
    }

    pub fn factor(self) -> f32 {
        self.choice().1
    }

    /// The choice named `text` (any case, spaces around it ignored).
    pub fn named(text: &str) -> Option<Self> {
        let t = text.trim();
        CHOICES.iter().position(|(n, _)| n.eq_ignore_ascii_case(t)).map(Self)
    }
}

/// The row's choices as the page lists them.
pub fn names() -> Vec<String> {
    CHOICES.iter().map(|(n, _)| (*n).to_string()).collect()
}

/// The row's choice now (also what the INI keeps).
pub fn chosen(w: &World) -> String {
    w.get_resource::<CloudHeightSetting>().copied().unwrap_or_default().name().to_string()
}

/// Take the choice named `text` from the page, the INI or a test aid; false: not one of them.
pub fn take(w: &mut World, text: &str) -> bool {
    let Some(next) = CloudHeightSetting::named(text) else { return false };
    match w.get_resource_mut::<CloudHeightSetting>() {
        Some(mut s) => {
            s.set_if_neq(next);
        }
        None => w.insert_resource(next),
    }
    true
}

/// The aid's factor from its text (`None`: unset, or not a number within [`AID_RANGE`], with a
/// warning).
pub fn parse_aid(text: Option<&str>) -> Option<f32> {
    let text = text?;
    let v = text.trim().parse::<f32>().ok().filter(|v| AID_RANGE.contains(v));
    if v.is_none() {
        warn!("{AID}={text:?} is not a factor within {AID_RANGE:?}; the row's height is used");
    }
    v
}

/// The raise of the base over today's for a `factor` of its height `above` over the ground
/// reference: `(factor - 1) x above`, exactly 0 at 1 (a factor or a height that is not a number
/// raises nothing).
pub fn raise_for(factor: f32, above: f32) -> f32 {
    let r = (factor - 1.0) * above;
    if r.is_finite() {
        r
    } else {
        0.0
    }
}

/// The height in force for the archetype clouds: the factor asked for ([`Self::target`]) and the
/// one the clouds stand at now ([`Self::factor`]), eased from `from` over [`EASE_SECS`].
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct CloudHeight {
    pub target: f32,
    pub factor: f32,
    from: f32,
    /// 0..1 through the ease under way (1: none).
    progress: f32,
    /// The first [`Self::aim`] is taken at once.
    started: bool,
}

impl Default for CloudHeight {
    fn default() -> Self {
        Self { target: 1.0, factor: 1.0, from: 1.0, progress: 1.0, started: false }
    }
}

impl CloudHeight {
    /// The raise over today's base in force (Bevy y units; 0 at Default).
    pub fn raise(&self) -> f32 {
        raise_for(self.factor, crate::cloud_shadows::plane_above_ground())
    }

    /// Ask for `target`; `at_once` (the clouds not drawn) takes it, and any ease under way,
    /// whole. True when the height asked for changed (the first call too).
    pub fn aim(&mut self, target: f32, at_once: bool) -> bool {
        let changed = !self.started || self.target != target;
        if changed {
            self.target = target;
            self.from = self.factor;
            self.progress = 0.0;
        }
        if at_once || !self.started {
            self.factor = target;
            self.from = target;
            self.progress = 1.0;
        }
        self.started = true;
        changed
    }

    /// Ease on by `dt` real seconds.
    pub fn step(&mut self, dt: f32) {
        if self.progress >= 1.0 {
            return;
        }
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.progress = (self.progress + dt / EASE_SECS).min(1.0);
        self.factor = if self.progress >= 1.0 { self.target } else { self.from + (self.target - self.from) * smoothstep(0.0, 1.0, self.progress) };
    }
}

/// The aid's factor, read once a run.
fn aid_factor() -> Option<f32> {
    static AID_FACTOR: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *AID_FACTOR.get_or_init(|| parse_aid(crate::dev_aids::var(AID).as_deref()))
}

/// The log line of a new height asked for: the choice (or the aid), its factor and the base's
/// height over the ground reference.
pub fn line(setting: CloudHeightSetting, aid: Option<f32>, target: f32, above: f32, at_once: bool) -> String {
    let what = match aid {
        Some(_) => format!("x{target:.2} from {AID}"),
        None => format!("{} (x{target:.2})", setting.name()),
    };
    let how = if at_once { "at once" } else { "eased" };
    format!("cloud height: {what}: the archetype clouds' base {:.0} units over the ground reference ({how})", target * above)
}

/// Follow the row (or the aid) into [`CloudHeight`], eased while the archetype march draws.
pub(crate) fn follow_cloud_height(
    setting: Option<Res<CloudHeightSetting>>,
    march: Option<Res<crate::cloud_archetypes::CloudMarch>>,
    time: Res<Time<Real>>,
    mut height: ResMut<CloudHeight>,
) {
    let setting = setting.as_deref().copied().unwrap_or_default();
    let aid = aid_factor();
    let target = aid.unwrap_or(setting.factor());
    let at_once = !march.is_some_and(|m| m.archetype());
    let mut next = *height;
    if next.aim(target, at_once) {
        let above = crate::cloud_shadows::plane_above_ground();
        info!("{}", line(setting, aid, target, above, at_once || !height.started));
    }
    next.step(time.delta_secs());
    height.set_if_neq(next);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_are_default_first_and_default_raises_nothing() {
        assert_eq!(CHOICES[0], ("Default", 1.0));
        assert_eq!(CloudHeightSetting::default().name(), "Default");
        assert_eq!(raise_for(1.0, 20_000.0).to_bits(), 0.0f32.to_bits(), "exactly no raise at Default");
        let raises: Vec<f32> = CHOICES.iter().map(|(_, f)| raise_for(*f, 20_000.0)).collect();
        assert_eq!(raises, [0.0, 10_000.0, 30_000.0, 60_000.0]);
        assert_eq!(raise_for(f32::NAN, 20_000.0), 0.0);
        assert_eq!(raise_for(2.0, f32::INFINITY), 0.0);
    }

    #[test]
    fn choices_are_taken_by_name_in_any_case() {
        assert_eq!(CloudHeightSetting::named(" highest "), Some(CloudHeightSetting(3)));
        assert_eq!(CloudHeightSetting::named("Higher").map(|s| s.factor()), Some(2.5));
        assert_eq!(CloudHeightSetting::named("2"), None, "no number: the row was never a slider");
        let mut w = World::new();
        assert_eq!(chosen(&w), "Default");
        assert!(take(&mut w, "High"));
        assert_eq!(chosen(&w), "High");
        assert!(!take(&mut w, "Tall"));
        assert_eq!(chosen(&w), "High", "an unknown word changes nothing");
        assert_eq!(names(), ["Default", "High", "Higher", "Highest"]);
    }

    #[test]
    fn the_aid_takes_a_factor_within_its_range() {
        assert_eq!(parse_aid(None), None);
        assert_eq!(parse_aid(Some(" 2.5 ")), Some(2.5));
        assert_eq!(parse_aid(Some("1")), Some(1.0));
        assert_eq!(parse_aid(Some("6")), Some(6.0));
        assert_eq!(parse_aid(Some("0.5")), None);
        assert_eq!(parse_aid(Some("7")), None);
        assert_eq!(parse_aid(Some("high")), None);
    }

    #[test]
    fn the_first_height_and_one_asked_while_not_drawn_apply_at_once() {
        let mut h = CloudHeight::default();
        assert!(h.aim(4.0, false), "the first call is a change");
        assert_eq!(h.factor, 4.0, "the first call applies at once");
        assert!(!h.aim(4.0, false), "the same height again is no change");
        assert!(h.aim(1.5, true));
        assert_eq!(h.factor, 1.5, "not drawn: at once");
    }

    #[test]
    fn a_change_while_drawn_eases_over_its_seconds_and_lands_exactly() {
        let mut h = CloudHeight::default();
        h.aim(1.0, false);
        assert!(h.aim(4.0, false));
        assert_eq!(h.factor, 1.0, "nothing moves before the first step");
        h.step(EASE_SECS / 2.0);
        assert!((h.factor - 2.5).abs() < 1e-4, "half way at half time (smoothstep): {}", h.factor);
        h.step(EASE_SECS);
        assert_eq!(h.factor, 4.0, "lands on the target exactly");
        // Turned round mid-way: from where it stands, no jump.
        h.aim(1.0, false);
        h.step(EASE_SECS / 4.0);
        let mid = h.factor;
        assert!(h.aim(2.5, false));
        assert_eq!(h.factor, mid, "a new target starts from the height in force");
        h.step(f32::NAN);
        assert_eq!(h.factor, mid, "a step that is not a number moves nothing");
    }

    #[test]
    fn the_line_names_the_choice_and_the_base() {
        assert_eq!(
            line(CloudHeightSetting(1), None, 1.5, 20_000.0, true),
            "cloud height: High (x1.50): the archetype clouds' base 30000 units over the ground reference (at once)"
        );
        assert_eq!(
            line(CloudHeightSetting(0), Some(4.0), 4.0, 20_000.0, false),
            "cloud height: x4.00 from NVF_PLAY_DEBUG_CLOUD_HEIGHT: the archetype clouds' base 80000 units over the ground reference (eased)"
        );
    }

    /// The row's choice, taken as the page takes it ([`take`]), reaches the height in force and
    /// its log line through [`follow_cloud_height`]: at once while the archetype clouds are not
    /// drawn (no march here), each step a change.
    #[test]
    fn a_choice_taken_reaches_the_height_in_force() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = World::new();
        w.insert_resource(Time::<Real>::default());
        w.init_resource::<CloudHeight>();
        w.init_resource::<CloudHeightSetting>();
        w.run_system_once(follow_cloud_height).unwrap();
        assert_eq!(w.resource::<CloudHeight>().factor, 1.0, "Default at the start");
        for (name, factor) in [("High", 1.5f32), ("Higher", 2.5), ("Highest", 4.0), ("Default", 1.0)] {
            assert!(take(&mut w, name), "{name}");
            let before = *w.resource::<CloudHeight>();
            w.run_system_once(follow_cloud_height).unwrap();
            let h = *w.resource::<CloudHeight>();
            assert_ne!(before.target, h.target, "{name}: a new height asked for");
            assert_eq!((h.target, h.factor), (factor, factor), "{name}: not drawn, taken at once");
        }
    }

    #[test]
    fn the_note_is_within_the_budget() {
        assert!(NOTE.chars().count() <= 200);
        assert!(!NOTE.contains("--"));
    }
}
