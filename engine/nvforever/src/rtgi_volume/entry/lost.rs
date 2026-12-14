//! A room whose bounce light lost the graphics device (#7974) [design]: the next start lights it with
//! the stock light rather than lose the device there again on every load.
//!
//! A lost device cannot be given back to the game: the run ends (crash.rs). What can be done is not
//! to lose it again. While the entry's worker has GPU work of a room on the queue ([`on_gpu`], from
//! the structures' build to the volume's texture), the room is noted here; if the device is lost
//! meanwhile, crash.rs calls [`device_lost`], which adds the room's cell to [`FILE`] in this build's
//! cache folder, with the build that wrote it. A later start of the same build refuses the entry in
//! those rooms before anything of them is taken ([`marked`]), one line a visit, the stock light
//! there; every other room keeps the bounce light. A new build (an update) reads none of the old
//! lines: it may carry the fix, so it tries the room again.
//!
//! Only a run that keeps a cache folder writes or reads the file (pipeline_disk_cache.rs
//! `cache_root`): a test aid's unattended run without a home of its own never marks the player's
//! rooms. The developer aid [`AID`] marks cells as if the file named them (for the smoke).

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

/// The file of rooms whose bounce light lost the device, in the cache folder.
pub(crate) const FILE: &str = "rtgi-lost-rooms.txt";
/// Developer aid: cells (hex, comma-separated) marked as if [`FILE`] named them for this build.
pub(crate) const AID: &str = "NVF_PLAY_DEBUG_RTGI_LOST_ROOMS";

/// The cell whose entry has GPU work on the queue now; none otherwise.
static ON_GPU: Mutex<Option<u32>> = Mutex::new(None);
/// The cells marked for this build, read once: the file's, and the aid's.
static MARKED: LazyLock<Vec<u32>> = LazyLock::new(|| {
    let mut cells = folder().map(|f| read(&f.join(FILE), &this_build())).unwrap_or_default();
    cells.extend(crate::dev_aids::var(AID).map(|v| cells_of(&v)).unwrap_or_default());
    cells
});

/// While held, the cell's entry has GPU work on the queue.
pub(super) struct OnGpu(());

impl Drop for OnGpu {
    fn drop(&mut self) {
        *ON_GPU.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// The cell's entry puts work on the queue until the guard is dropped.
pub(super) fn on_gpu(cell: u32) -> OnGpu {
    *ON_GPU.lock().unwrap_or_else(PoisonError::into_inner) = Some(cell);
    OnGpu(())
}

/// Whether the bounce light lost the device in this cell under this build.
pub(super) fn marked(cell: u32) -> bool {
    MARKED.contains(&cell)
}

/// Why a marked cell keeps the stock light, for its visit's line.
pub(super) fn why() -> String {
    "a run of this build lost the graphics device during this room's bounce light (#7974); the stock light here until the next update".to_string()
}

/// The device is lost (crash.rs, once). Where the entry had GPU work of a room on the queue, the room
/// is marked for the next start. Never waits: a lock held now is the entry's own, and a loss that
/// comes then is noted by the next call (crash.rs calls it from more than one place).
pub(crate) fn device_lost() {
    let Some(cell) = ON_GPU.try_lock().ok().and_then(|c| *c) else { return };
    let Some(folder) = folder() else { return };
    match mark(&folder.join(FILE), &this_build(), cell) {
        Ok(true) => bevy::log::warn!("rtgi entry: the graphics device was lost with {cell:08X}'s bounce light on the queue; the next start of this build gives that room the stock light ({FILE} in the cache folder)"),
        Ok(false) => {}
        Err(e) => bevy::log::warn!("rtgi entry: the graphics device was lost with {cell:08X}'s bounce light on the queue; {FILE} could not be written: {e}"),
    }
}

/// This build's cache folder, where it keeps one (pipeline_disk_cache.rs).
fn folder() -> Option<PathBuf> {
    crate::pipeline_disk_cache::cache_root()
}

/// This build, as its lines in the file say it.
fn this_build() -> String {
    nvf_build::describe().to_string()
}

/// The cells of a comma-separated list of hex numbers (an `0x` before each allowed); others skipped.
fn cells_of(text: &str) -> Vec<u32> {
    text.split(',').filter_map(|c| u32::from_str_radix(c.trim().trim_start_matches("0x").trim_start_matches("0X"), 16).ok()).collect()
}

/// The cells the file names for `build`: each line `<cell hex> <build>`; lines of other builds, and
/// lines that are not such, left out. No file: none.
fn read(path: &Path, build: &str) -> Vec<u32> {
    std::fs::read_to_string(path).map(|text| of_build(&text, build)).unwrap_or_default()
}

fn of_build(text: &str, build: &str) -> Vec<u32> {
    text.lines()
        .filter_map(|line| line.trim().split_once(' '))
        .filter(|(_, b)| b.trim() == build)
        .filter_map(|(cell, _)| u32::from_str_radix(cell, 16).ok())
        .collect()
}

/// Adds the cell for `build` to the file, keeping this build's other lines and dropping older
/// builds'; whether it was not there yet.
fn mark(path: &Path, build: &str, cell: u32) -> std::io::Result<bool> {
    let old = std::fs::read_to_string(path).unwrap_or_default();
    let mut cells = of_build(&old, build);
    if cells.contains(&cell) {
        return Ok(false);
    }
    cells.push(cell);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text: String = cells.iter().map(|c| format!("{c:08X} {build}\n")).collect();
    std::fs::write(path, text)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cell is marked for the build that lost the device there; a new build reads none of the old
    /// lines, and its own mark drops them.
    #[test]
    fn rooms_are_marked_for_their_build_alone() {
        let dir = std::env::temp_dir().join(format!("nvf-rtgi-lost-{}", std::process::id()));
        let path = dir.join(FILE);
        let _ = std::fs::remove_file(&path);
        assert!(read(&path, "0.9.2+nightly.1").is_empty(), "no file: no room");
        assert!(mark(&path, "0.9.2+nightly.1", 0x0010_3DF9).unwrap());
        assert!(!mark(&path, "0.9.2+nightly.1", 0x0010_3DF9).unwrap(), "once");
        assert!(mark(&path, "0.9.2+nightly.1", 0x0001_0000).unwrap());
        assert_eq!(read(&path, "0.9.2+nightly.1"), vec![0x0010_3DF9, 0x0001_0000]);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "00103DF9 0.9.2+nightly.1\n00010000 0.9.2+nightly.1\n");
        assert!(read(&path, "0.9.2+nightly.2").is_empty(), "an update tries the rooms again");
        assert!(mark(&path, "0.9.2+nightly.2", 0x0002_0000).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "00020000 0.9.2+nightly.2\n", "the old build's lines dropped");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_aid_takes_hex_cells() {
        assert_eq!(cells_of("00103DF9, 0x10A400 ,nope,"), vec![0x0010_3DF9, 0x0010_A400]);
        assert_eq!(of_build("garbage\n00103DF9 b\n00103DF9\nzz b\n", "b"), vec![0x0010_3DF9]);
    }

    /// The guard notes the cell while held and clears it when dropped; a loss with nothing on the
    /// queue marks nothing.
    #[test]
    fn the_guard_holds_the_cell_while_on_the_queue() {
        {
            let _g = on_gpu(0x0010_3DF9);
            assert_eq!(*ON_GPU.lock().unwrap(), Some(0x0010_3DF9));
        }
        assert_eq!(*ON_GPU.lock().unwrap(), None);
    }
}
