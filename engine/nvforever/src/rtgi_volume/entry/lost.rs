//! A room whose bounce light lost the graphics device (#7974) [design]: the next start lights it with
//! the stock light rather than lose the device there again on every load.
//!
//! A lost device cannot be given back to the game: the run ends (crash.rs). What can be done is not
//! to lose it again. While the entry's worker has GPU work of a room on the queue ([`on_gpu`], from
//! the structures' build until the queue has done the last of it: [`OnGpu::until`], #8069), the
//! room is noted here, and for [`GRACE`] after the queue's done notice; if the device is lost
//! meanwhile, crash.rs calls [`device_lost`], which adds the room's cell to [`FILE`] in this build's cache folder, with the build that wrote it. A later start of the same build refuses the entry in
//! those rooms before anything of them is taken ([`marked`]), one line a visit, the stock light
//! there; every other room keeps the bounce light. A new build (an update) reads none of the old
//! lines: it may carry the fix, so it tries the room again.
//!
//! Only a run that keeps a cache folder writes or reads the file (pipeline_disk_cache.rs
//! `cache_root`): a test aid's unattended run without a home of its own never marks the player's
//! rooms. The developer aid [`AID`] marks cells as if the file named them (for the smoke).

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The file of rooms whose bounce light lost the device, in the cache folder.
pub(crate) const FILE: &str = "rtgi-lost-rooms.txt";
/// Developer aid: cells (hex, comma-separated) marked as if [`FILE`] named them for this build.
pub(crate) const AID: &str = "NVF_PLAY_DEBUG_RTGI_LOST_ROOMS";

/// The cells whose entry has GPU work on the queue now: one for each [`OnGpu`] not yet dropped.
static ON_GPU: Mutex<Queued> = Mutex::new(Queued::new());
/// How long a room stays noted after the queue said its work was done ([`OnGpu::done`]) [design,
/// #8134 review]. wgpu-core runs the done notices whenever the fence reads past their submission,
/// and on DX12 a removed device's fence reads `UINT64_MAX`, so the notices of a room whose work the
/// loss interrupted can run before the loss is reported (rtgi-entry.md). A loss this soon after is
/// counted as the room's; one later is not.
const GRACE: Duration = Duration::from_secs(5);
/// The cells marked for this build, read once: the file's, and the aid's.
static MARKED: LazyLock<Vec<u32>> = LazyLock::new(|| {
    let mut cells = folder().map(|f| read(&f.join(FILE), &this_build())).unwrap_or_default();
    cells.extend(crate::dev_aids::var(AID).map(|v| cells_of(&v)).unwrap_or_default());
    cells
});

/// The cells with entry work on the queue, one for each guard held [design]. Mostly one; a second
/// room's worker may start while the first room's last work is still queued (#8069: a worker that
/// gave up leaves its submitted work behind), and a loss then marks both. Beside them, the cells the
/// queue said were done, with when, kept for [`GRACE`].
struct Queued {
    held: Vec<u32>,
    done: Vec<(u32, Instant)>,
}

impl Queued {
    const fn new() -> Self {
        Queued { held: Vec::new(), done: Vec::new() }
    }

    fn armed(&mut self, cell: u32) {
        self.held.push(cell);
    }

    /// One guard of the cell let go; the cell's other guards, and other cells, stay.
    fn retired(&mut self, cell: u32) {
        if let Some(i) = self.held.iter().position(|c| *c == cell) {
            self.held.remove(i);
        }
    }

    /// One guard of the cell let go by the queue's done notice at `at`: kept as done for [`GRACE`].
    fn finished(&mut self, cell: u32, at: Instant) {
        self.retired(cell);
        self.done.retain(|(_, t)| at.saturating_duration_since(*t) < GRACE);
        self.done.push((cell, at));
    }

    /// The cells on the queue, each once, in the order they were armed.
    fn cells(&self) -> Vec<u32> {
        once_each(self.held.clone())
    }

    /// The cells a loss at `now` marks: those on the queue, then those done less than [`GRACE`]
    /// before; each once.
    fn lost_at(&self, now: Instant) -> Vec<u32> {
        let recent = self.done.iter().filter(|(_, t)| now.saturating_duration_since(*t) < GRACE).map(|(c, _)| *c);
        once_each(self.cells().into_iter().chain(recent).collect())
    }
}

/// The cells, each once, in their order.
fn once_each(mut cells: Vec<u32>) -> Vec<u32> {
    let mut seen = Vec::with_capacity(cells.len());
    cells.retain(|c| {
        let new = !seen.contains(c);
        seen.push(*c);
        new
    });
    cells
}

/// While held, the cell's entry has GPU work on the queue.
pub(super) struct OnGpu {
    cell: u32,
    queued: &'static Mutex<Queued>,
}

impl Drop for OnGpu {
    fn drop(&mut self) {
        self.queued.lock().unwrap_or_else(PoisonError::into_inner).retired(self.cell);
    }
}

impl OnGpu {
    /// The guard for the worker's whole span, however it ends (a result, a refusal, cancelled, the
    /// give-up limit): on its end, `hand` is given the guard to hold until the queue has done the
    /// work submitted so far (entry.rs hands it to `on_submitted_work_done`) [design, #8069]. A
    /// worker that gave up has returned while its last waves may still be on the queue; a device
    /// lost behind them is still this room's.
    pub(super) fn until<H: FnOnce(OnGpu)>(self, hand: H) -> UntilDone<H> {
        UntilDone { guard: Some(self), hand: Some(hand) }
    }

    /// Let go by the queue's done notice (entry.rs, in `on_submitted_work_done`): the cell stays
    /// noted for [`GRACE`], since the notice may come from a lost device's fence (rtgi-entry.md).
    pub(super) fn done(self) {
        self.done_at(Instant::now());
    }

    fn done_at(self, at: Instant) {
        let guard = std::mem::ManuallyDrop::new(self);
        guard.queued.lock().unwrap_or_else(PoisonError::into_inner).finished(guard.cell, at);
    }
}

/// An [`OnGpu`] handed on when dropped ([`OnGpu::until`]).
pub(super) struct UntilDone<H: FnOnce(OnGpu)> {
    guard: Option<OnGpu>,
    hand: Option<H>,
}

impl<H: FnOnce(OnGpu)> Drop for UntilDone<H> {
    fn drop(&mut self) {
        if let (Some(guard), Some(hand)) = (self.guard.take(), self.hand.take()) {
            hand(guard);
        }
    }
}

/// The cell's entry puts work on the queue until the guard is dropped.
pub(super) fn on_gpu(cell: u32) -> OnGpu {
    on_gpu_in(&ON_GPU, cell)
}

fn on_gpu_in(queued: &'static Mutex<Queued>, cell: u32) -> OnGpu {
    queued.lock().unwrap_or_else(PoisonError::into_inner).armed(cell);
    OnGpu { cell, queued }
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
    let Some(folder) = folder() else { return };
    lost_in(&ON_GPU, &folder.join(FILE), &this_build());
}

/// The cells with work on `queued` marked in the file at `path` for `build`, a line each; the cells.
fn lost_in(queued: &Mutex<Queued>, path: &Path, build: &str) -> Vec<u32> {
    lost_in_at(queued, path, build, Instant::now())
}

fn lost_in_at(queued: &Mutex<Queued>, path: &Path, build: &str, now: Instant) -> Vec<u32> {
    // Copied out first: the lock is not held while the file is written.
    let Some(cells) = queued.try_lock().ok().map(|q| q.lost_at(now)) else { return Vec::new() };
    for &cell in &cells {
        match mark(path, build, cell) {
            Ok(true) => bevy::log::warn!("rtgi entry: the graphics device was lost with {cell:08X}'s bounce light on the queue; the next start of this build gives that room the stock light ({FILE} in the cache folder)"),
            Ok(false) => {}
            Err(e) => bevy::log::warn!("rtgi entry: the graphics device was lost with {cell:08X}'s bounce light on the queue; {FILE} could not be written: {e}"),
        }
    }
    cells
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
        static Q: Mutex<Queued> = Mutex::new(Queued::new());
        let path = scratch("held").join(FILE);
        {
            let _g = on_gpu_in(&Q, 0x0010_3DF9);
            assert_eq!(Q.lock().unwrap().cells(), vec![0x0010_3DF9]);
        }
        assert!(Q.lock().unwrap().cells().is_empty());
        assert!(lost_in(&Q, &path, "b").is_empty(), "nothing on the queue: nothing marked");
        assert!(!path.exists());
    }

    fn scratch(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nvf-rtgi-lost-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// #8069: a worker that gives up (or is cancelled, or refused) returns while its last waves may
    /// still be on the queue. The guard goes with them to the queue, not away: a loss before the
    /// queue has done them marks the room; the queue done, the guard is let go.
    #[test]
    fn a_give_up_with_work_queued_keeps_the_room_until_the_queue_is_done() {
        static Q: Mutex<Queued> = Mutex::new(Queued::new());
        let dir = scratch("give-up");
        let path = dir.join(FILE);
        // What the queue still holds: here the guards handed to it (entry.rs: on_submitted_work_done).
        let mut queue: Vec<OnGpu> = Vec::new();
        {
            let _on_gpu = on_gpu_in(&Q, 0x0010_6185).until(|g| queue.push(g));
            // The worker past the give-up limit: it returns, its last waves still queued.
        }
        assert_eq!(queue.len(), 1, "handed to the queue on the worker's return");
        assert_eq!(Q.lock().unwrap().cells(), vec![0x0010_6185], "given up with work queued: still held");
        assert_eq!(lost_in(&Q, &path, "b"), vec![0x0010_6185], "a loss meanwhile is the room's");
        assert_eq!(read(&path, "b"), vec![0x0010_6185], "and the room marked");
        drop(queue); // the queue has done the work
        assert!(Q.lock().unwrap().cells().is_empty(), "the queue done: let go");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The queue done with the room's work, a loss afterwards is not the room's (here the guard
    /// dropped outright; the done notice's grace is the test below).
    #[test]
    fn the_queue_done_releases_the_room() {
        static Q: Mutex<Queued> = Mutex::new(Queued::new());
        let path = scratch("drained").join(FILE);
        let mut queue: Vec<OnGpu> = Vec::new();
        drop(on_gpu_in(&Q, 0x0010_6185).until(|g| queue.push(g)));
        queue.clear();
        assert!(Q.lock().unwrap().cells().is_empty());
        assert!(lost_in(&Q, &path, "b").is_empty(), "nothing marked");
        assert!(!path.exists());
    }

    /// A room admitted: held from the build through the worker as before, a loss in that span marks
    /// it; its result handed on and the queue done, it is let go.
    #[test]
    fn an_admitted_room_behaves_as_before() {
        static Q: Mutex<Queued> = Mutex::new(Queued::new());
        let dir = scratch("admitted");
        let path = dir.join(FILE);
        let mut queue: Vec<OnGpu> = Vec::new();
        {
            let _on_gpu = on_gpu_in(&Q, 0x0010_3DF9).until(|g| queue.push(g));
            assert!(read(&path, "b").is_empty());
            assert_eq!(Q.lock().unwrap().cells(), vec![0x0010_3DF9], "held while the worker is at work");
        }
        queue.clear();
        assert!(Q.lock().unwrap().cells().is_empty());
        assert!(lost_in(&Q, &path, "b").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A second room's worker armed while the first room's work is still queued: each guard lets go
    /// of its own cell alone, and a loss with both on the queue marks both.
    #[test]
    fn rooms_on_the_queue_together_are_each_kept() {
        static Q: Mutex<Queued> = Mutex::new(Queued::new());
        let dir = scratch("two");
        let path = dir.join(FILE);
        let mut queue: Vec<OnGpu> = Vec::new();
        drop(on_gpu_in(&Q, 0x0000_0001).until(|g| queue.push(g)));
        let second = on_gpu_in(&Q, 0x0000_0002);
        assert_eq!(Q.lock().unwrap().cells(), vec![1, 2]);
        assert_eq!(lost_in(&Q, &path, "b"), vec![1, 2]);
        assert_eq!(read(&path, "b"), vec![1, 2]);
        queue.clear();
        assert_eq!(Q.lock().unwrap().cells(), vec![2], "the first room's queue done: the second still held");
        drop(second);
        assert!(Q.lock().unwrap().cells().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The review of #8134, finding 3: on DX12 a removed device's fence reads `UINT64_MAX`, so the
    /// queue's done notice may let a room go just before the loss is reported. A loss within the
    /// grace still marks the room; one after it does not, and old done notes are dropped.
    #[test]
    fn a_done_notice_just_before_the_loss_still_marks_the_room() {
        static Q: Mutex<Queued> = Mutex::new(Queued::new());
        let dir = scratch("grace");
        let path = dir.join(FILE);
        let t0 = Instant::now();
        let mut queue: Vec<OnGpu> = Vec::new();
        drop(on_gpu_in(&Q, 0x0010_6185).until(|g| queue.push(g)));
        queue.pop().unwrap().done_at(t0); // the notice runs (the fence read past the work)
        assert!(Q.lock().unwrap().cells().is_empty(), "off the queue");
        assert_eq!(lost_in_at(&Q, &path, "b", t0 + GRACE + Duration::from_secs(1)), Vec::<u32>::new(), "a loss long after: not the room's");
        assert!(!path.exists());
        assert_eq!(lost_in_at(&Q, &path, "b", t0 + Duration::from_millis(20)), vec![0x0010_6185], "the loss reported just after: the room's");
        assert_eq!(read(&path, "b"), vec![0x0010_6185], "and the room marked");
        // A second room done later drops the first's note once the grace is past.
        on_gpu_in(&Q, 0x0000_0002).done_at(t0 + GRACE);
        assert_eq!(Q.lock().unwrap().done.iter().map(|(c, _)| *c).collect::<Vec<_>>(), vec![2]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_queued_cells_count_each_guard() {
        let mut q = Queued::new();
        q.armed(5);
        q.armed(5);
        q.armed(7);
        assert_eq!(q.cells(), vec![5, 7], "each cell once");
        q.retired(5);
        assert_eq!(q.cells(), vec![5, 7], "one guard of 5 left");
        q.retired(5);
        q.retired(9);
        assert_eq!(q.cells(), vec![7]);
    }
}
