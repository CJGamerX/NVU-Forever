//! FormID slots: the top byte each plugin's own forms carry (NVU-F local change 1,
//! `docs/new-vegas-uncut/LOCAL-CHANGES.md`).
//!
//! In the original game a plugin's load-order index is the top byte of its forms, so a
//! load order holds at most 255 plugins [documented: UESP "Tes4Mod:Mod File Format",
//! FormID section]. NVForever keeps exactly that for every load order of 255 plugins or
//! fewer: plugin `i` owns slot `i` ([`SlotPlan::identity`]).
//!
//! A longer load order (New Vegas Uncut Forever's runs to about 340 plugins) packs its
//! tail. The plugins before position [`SlotPlan::first_packed`] keep slot = position, as
//! in a short list, so their FormIDs are the ones every tool and save expects. The plugins
//! from there on share the slots from `first_packed` up to [`LAST_SHARED_SLOT`]: each new
//! record of theirs takes the next free object ID there, in load order and then file
//! order, starting at [`PACKED_FIRST_OBJECT`]. The packing is a pure function of the
//! plugins and their order, so the same list packs the same way on every start.
//!
//! Slots 0xFE and 0xFF stay the engine's (run-time clones, compiled forms, a save's
//! missing plugins; created references), so the shared slots end at 0xFD.
//!
//! A reference to an object ID a packed plugin does not define (a dangling FormID, which
//! names nothing in the original either) maps to [`PACKED_NOTHING`] in the first shared
//! slot, which no record holds.

use std::collections::HashMap;

/// The last slot a plugin's forms may use when the load order is packed.
pub const LAST_SHARED_SLOT: u8 = 0xFD;
/// The first object ID handed out in a shared slot.
pub const PACKED_FIRST_OBJECT: u32 = 0x00_0800;
/// The object ID a packed plugin's undefined FormIDs map to (names no record).
pub const PACKED_NOTHING: u32 = 0x00FF_FFFF;
/// Object IDs one shared slot holds.
pub const SHARED_SLOT_CAPACITY: u32 = PACKED_NOTHING - PACKED_FIRST_OBJECT;
/// The most plugins one load order takes. Positions are `u16` in [`crate::loadorder::DefRef`].
pub const MAX_PLUGINS: usize = 4096;
/// The longest load order whose FormIDs are the original's (slot = position).
pub const UNPACKED_LIMIT: usize = 255;

/// How a load order's plugins map onto FormID slots.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SlotPlan {
    /// Plugins in the load order.
    n: usize,
    /// Load position of the first packed plugin; `n` when none is packed.
    first_packed: usize,
    /// Per packed plugin (`position - first_packed`): its local object ID -> global FormID.
    packed: Vec<HashMap<u32, u32>>,
    /// A packed form's global FormID -> (load position, local object ID).
    owners: HashMap<u32, (u16, u32)>,
}

/// Why a load order cannot be given slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanError {
    /// More plugins than [`MAX_PLUGINS`].
    TooManyPlugins(usize),
    /// The packed plugins define more forms than the shared slots hold.
    TooManyPackedForms(u64),
}

impl SlotPlan {
    /// Slot = position for every plugin (any load order of up to 255 plugins).
    pub fn identity(n: usize) -> SlotPlan {
        SlotPlan { n, first_packed: n, packed: Vec::new(), owners: HashMap::new() }
    }

    /// The plan for `n` plugins. `own_objects(i)` lists the object IDs (low 24 bits) of
    /// plugin `i`'s own records (those whose FormID's top byte is at or past its master
    /// count), in file order; it is asked only for the plugins that are packed.
    pub fn new(n: usize, mut own_objects: impl FnMut(usize) -> Vec<u32>) -> Result<SlotPlan, PlanError> {
        if n <= UNPACKED_LIMIT {
            return Ok(SlotPlan::identity(n));
        }
        if n > MAX_PLUGINS {
            return Err(PlanError::TooManyPlugins(n));
        }
        // The tail's forms, read once; one shared slot is nearly always enough, more only
        // for a tail of millions of new records.
        let mut objects: HashMap<usize, Vec<u32>> = HashMap::new();
        for shared in 1..=8usize {
            let first = usize::from(LAST_SHARED_SLOT) + 1 - shared;
            let mut total: u64 = 0;
            for pi in first..n {
                let list = objects.entry(pi).or_insert_with(|| own_objects(pi));
                total += distinct(list) as u64;
            }
            if total <= u64::from(SHARED_SLOT_CAPACITY) * shared as u64 {
                return Ok(SlotPlan::pack(n, first, &objects));
            }
            if shared == 8 {
                return Err(PlanError::TooManyPackedForms(total));
            }
        }
        unreachable!("the loop returns at its last pass")
    }

    fn pack(n: usize, first: usize, objects: &HashMap<usize, Vec<u32>>) -> SlotPlan {
        let mut plan = SlotPlan { n, first_packed: first, packed: Vec::with_capacity(n - first), owners: HashMap::new() };
        let mut slot = first as u32;
        let mut next = PACKED_FIRST_OBJECT;
        for pi in first..n {
            let mut map = HashMap::new();
            for &low in objects.get(&pi).map(Vec::as_slice).unwrap_or(&[]) {
                if map.contains_key(&low) {
                    continue;
                }
                if next >= PACKED_NOTHING {
                    slot += 1;
                    next = PACKED_FIRST_OBJECT;
                }
                let global = (slot << 24) | next;
                next += 1;
                map.insert(low, global);
                plan.owners.insert(global, (pi as u16, low));
            }
            plan.packed.push(map);
        }
        plan
    }

    /// Plugins in the load order.
    pub fn plugins(&self) -> usize {
        self.n
    }

    /// Whether any plugin is packed (the load order is longer than 255).
    pub fn any_packed(&self) -> bool {
        self.first_packed < self.n
    }

    /// The first packed plugin's load position, if any plugin is packed.
    pub fn first_packed(&self) -> Option<usize> {
        self.any_packed().then_some(self.first_packed)
    }

    /// Whether plugin `pi` shares a slot.
    pub fn is_packed(&self, pi: usize) -> bool {
        pi >= self.first_packed && pi < self.n
    }

    /// The slot plugin `pi` owns alone, `None` for a packed plugin.
    pub fn own_slot(&self, pi: usize) -> Option<u8> {
        (!self.is_packed(pi)).then(|| u8::try_from(pi).ok()).flatten()
    }

    /// The global FormID of object `low` (low 24 bits) of plugin `pi`.
    pub fn global(&self, pi: usize, low: u32) -> u32 {
        let low = low & 0x00FF_FFFF;
        if !self.is_packed(pi) {
            return ((pi as u32) << 24) | low;
        }
        match self.packed[pi - self.first_packed].get(&low) {
            Some(&g) => g,
            None => ((self.first_packed as u32) << 24) | PACKED_NOTHING,
        }
    }

    /// The plugin (load position) a global FormID belongs to and its object ID there.
    /// `None` for a slot no plugin holds (0xFE, 0xFF, past the list) and for an ID of a
    /// shared slot that no packed record took.
    pub fn owner(&self, global: u32) -> Option<(usize, u32)> {
        let slot = (global >> 24) as usize;
        if slot < self.first_packed.min(self.n) {
            return Some((slot, global & 0x00FF_FFFF));
        }
        self.owners.get(&global).map(|&(pi, low)| (usize::from(pi), low))
    }

    /// A packed plugin's mapping as runs `[local start, global start, length]`, sorted by
    /// local start (for save headers); empty for a plugin that is not packed.
    pub fn runs(&self, pi: usize) -> Vec<[u32; 3]> {
        if !self.is_packed(pi) {
            return Vec::new();
        }
        let mut pairs: Vec<(u32, u32)> = self.packed[pi - self.first_packed].iter().map(|(&l, &g)| (l, g)).collect();
        pairs.sort_unstable();
        let mut runs: Vec<[u32; 3]> = Vec::new();
        for (l, g) in pairs {
            match runs.last_mut() {
                Some(r) if r[0] + r[2] == l && r[1] + r[2] == g => r[2] += 1,
                _ => runs.push([l, g, 1]),
            }
        }
        runs
    }

    /// Map a FormID local to plugin `pi`, whose master list is `masters` (load positions),
    /// to its global FormID. A master index at or past the list means the plugin itself
    /// (see [`crate::loadorder::LoadOrder::to_global`]).
    pub fn to_global(&self, masters: &[u16], pi: usize, local: u32) -> u32 {
        let idx = (local >> 24) as usize;
        let target = if idx < masters.len() { usize::from(masters[idx]) } else { pi };
        self.global(target, local & 0x00FF_FFFF)
    }
}

/// How many distinct values a list holds.
fn distinct(list: &[u32]) -> usize {
    let mut v = list.to_vec();
    v.sort_unstable();
    v.dedup();
    v.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(n: usize, objects: &dyn Fn(usize) -> Vec<u32>) -> SlotPlan {
        SlotPlan::new(n, objects).expect("plans")
    }

    #[test]
    fn up_to_255_plugins_every_plugin_owns_its_position() {
        let p = plan(255, &|_| panic!("a short list reads no records"));
        assert!(!p.any_packed());
        assert_eq!(p.global(0, 0x14), 0x0000_0014);
        assert_eq!(p.global(254, 0x800), 0xFE00_0800);
        assert_eq!(p.owner(0x0300_1234), Some((3, 0x1234)));
        assert_eq!(p.owner(0xFF00_0001), None);
        assert_eq!(p.own_slot(200), Some(200));
    }

    #[test]
    fn the_tail_shares_slot_fd_in_load_order_then_file_order() {
        let p = plan(300, &|pi| match pi {
            253 => vec![0x800, 0x801, 0x900],
            254 => vec![],
            255 => vec![0x800, 0x800, 0x123456],
            _ => vec![0xABC],
        });
        assert_eq!(p.first_packed(), Some(253));
        assert_eq!(p.own_slot(252), Some(252));
        assert_eq!(p.own_slot(253), None);
        // Plugins before the tail keep slot = position.
        assert_eq!(p.global(252, 0x800), 0xFC00_0800);
        // The tail: dense, in order.
        assert_eq!(p.global(253, 0x800), 0xFD00_0800);
        assert_eq!(p.global(253, 0x801), 0xFD00_0801);
        assert_eq!(p.global(253, 0x900), 0xFD00_0802);
        assert_eq!(p.global(255, 0x800), 0xFD00_0803, "a repeated ID takes one object");
        assert_eq!(p.global(255, 0x123456), 0xFD00_0804);
        assert_eq!(p.global(256, 0xABC), 0xFD00_0805);
        // An ID a packed plugin does not define names nothing.
        assert_eq!(p.global(254, 0x800), 0xFD00_0000 | PACKED_NOTHING);
        assert_eq!(p.owner(0xFD00_0000 | PACKED_NOTHING), None);
        // Back again.
        assert_eq!(p.owner(0xFD00_0804), Some((255, 0x123456)));
        assert_eq!(p.owner(0xFC00_0800), Some((252, 0x800)));
        assert_eq!(p.owner(0xFE00_0001), None);
    }

    #[test]
    fn runs_join_consecutive_ids() {
        let p = plan(256, &|pi| if pi == 253 { vec![0x800, 0x801, 0x802, 0x900, 0x901] } else { vec![] });
        assert_eq!(p.runs(253), vec![[0x800, 0xFD00_0800, 3], [0x900, 0xFD00_0803, 2]]);
        assert!(p.runs(10).is_empty());
    }

    #[test]
    fn to_global_follows_the_master_list() {
        let p = plan(260, &|pi| if pi == 254 { vec![0x801] } else { vec![] });
        // Plugin 256 has masters [0, 254]: index 1 is the packed plugin 254.
        let masters = [0u16, 254];
        assert_eq!(p.to_global(&masters, 256, 0x0000_0014), 0x0000_0014);
        assert_eq!(p.to_global(&masters, 256, 0x0100_0801), 0xFD00_0800);
        // Its own index (2) and past it: itself, which defines nothing here.
        assert_eq!(p.to_global(&masters, 256, 0x0200_0801), 0xFD00_0000 | PACKED_NOTHING);
    }

    #[test]
    fn too_many_plugins_is_refused() {
        assert_eq!(SlotPlan::new(MAX_PLUGINS + 1, |_| vec![]), Err(PlanError::TooManyPlugins(MAX_PLUGINS + 1)));
    }
}
