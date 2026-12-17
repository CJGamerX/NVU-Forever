//! A Mod Organizer 2 merge's files reach the mods' file commands: the host answers for files
//! no read root has on disk (`Roots::list`, `Roots::reader`, `Roots::lookup`) [observed:
//! Nuclear Sunset's MAPMO and Immersive Fast Travel Encounters read their `Config` INI files
//! from their own mod folders; with nothing found the HUD drew black and an error box opened].
//!
//! The roots are process-wide, so each test holds [`ROOTS_LOCK`] while it sets and uses them.

mod common;

use common::*;
use fnv_esm::{LoadOrder, Plugin, Schema};
use fnv_game::game::{Game, GameConfig};
use fnv_game::mod_files::{self, set_roots, Roots};
use fnv_game::GameData;
use fnv_script::vm::XVal;
use fnv_script::FunctionTable;
use fnv_sim::{FormStore, RefTable, SimConfig, World};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

static ROOTS_LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    ROOTS_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

const INI: &str = r"config\lime\encounters.ini";

fn merged() {
    set_roots(Roots {
        list: Some(Arc::new(|pre: &str| {
            let all = [INI, r"config\lime\sleepencounters.ini", r"config\other.ini", r"meshes\x.nif"];
            all.iter().filter(|p| p.starts_with(&format!("{pre}\\"))).map(|p| p.to_string()).collect()
        })),
        reader: Some(Arc::new(|p: &str| p.eq_ignore_ascii_case(INI).then(|| b"[Main]\niChance=20\n".to_vec()))),
        lookup: Some(Arc::new(|p: &str| u8::from(p.eq_ignore_ascii_case(INI)))),
        ..Roots::default()
    });
}

#[test]
fn a_merges_files_are_listed_read_and_found() {
    let _held = lock();
    merged();
    assert_eq!(mod_files::files_in(r"Config\Lime"), vec!["encounters.ini".to_string(), "sleepencounters.ini".to_string()]);
    assert_eq!(mod_files::files_under("config"), vec![r"lime\encounters.ini".to_string(), r"lime\sleepencounters.ini".to_string(), "other.ini".to_string()]);
    let entries = mod_files::entries_in("config");
    assert!(entries.contains(&"lime".to_string()) && entries.contains(&"other.ini".to_string()), "{entries:?}");
    assert_eq!(mod_files::read_loose(r"Config/Lime/Encounters.ini").as_deref(), Some(&b"[Main]\niChance=20\n"[..]));
    assert!(mod_files::exists(r"Config\Lime\Encounters.ini"));
}

/// A mod's config the way Helmet Overlay ships one, in its own folder under Data: tabs
/// between the values, a commented header, a form, two texture names and a number a row.
const CONFIG: &str = r"helmet overlay\default.txt";
const CONFIG_TEXT: &[u8] = b"; formID\t\t\tTexture\t\tVisor\tBreathing\r\n@HO.esm:000800\t\t$t45d.dds\t\t$helm.dds\t1\t; A helmet\r\n@HO.esm:000801\t\t$glasses.dds\t$empty.dds\t0\t; Glasses\r\n";
/// A file the host holds inside an archive (lookup 2): no opened file reads it.
const PACKED: &str = r"helmet overlay\packed.txt";

/// A folder of the test's own under the system's temporary folder, removed at the end.
struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("nvf-mo2-root-{tag}-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(d.join("game").join("Data")).unwrap();
        std::fs::create_dir_all(d.join("layer")).unwrap();
        Dir(d)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The play build's roots over a Mod Organizer 2 merge (nvf-play `init_mod_file_roots`):
/// NVForever's layer first (also where it writes), then the mod folders, which the host
/// answers for (from index 1 on), the game's Data last.
fn merged_over(dir: &Path, write: bool) {
    set_roots(Roots {
        read: vec![dir.join("layer"), dir.join("mods").join("Helmet Overlay"), dir.join("game").join("Data")],
        hosted_from: Some(1),
        write: write.then(|| dir.join("layer")),
        list: Some(Arc::new(|pre: &str| {
            // The host lists loose files only; the archive's file is not among them.
            let all = [CONFIG, r"helmet overlay\notes.ini"];
            all.iter().filter(|p| p.starts_with(&format!("{pre}\\"))).map(|p| p.to_string()).collect()
        })),
        reader: Some(Arc::new(|p: &str| {
            if p.eq_ignore_ascii_case(CONFIG) {
                Some(CONFIG_TEXT.to_vec())
            } else if p.eq_ignore_ascii_case(PACKED) {
                Some(b"7\t8\r\n".to_vec())
            } else {
                None
            }
        })),
        lookup: Some(Arc::new(|p: &str| {
            if p.eq_ignore_ascii_case(CONFIG) {
                1
            } else if p.eq_ignore_ascii_case(PACKED) {
                2
            } else {
                0
            }
        })),
        ..Roots::default()
    });
}

fn with_game(f: impl FnOnce(&mut Game<'_>)) {
    let glob = |fid: u32, edid: &str| record(b"GLOB", 0, fid, &[sub(b"EDID", z(edid)), sub(b"FNAM", vec![b'f']), sub(b"FLTV", 0f32.to_le_bytes().to_vec())]);
    let bytes = [tes4(), top(b"GLOB", &[glob(0x800, "HOHelmet"), glob(0x801, "HOGlasses")].concat())].concat();
    let plugins = [Plugin::parse(&bytes, "HO.esm".into()).unwrap()];
    let order = LoadOrder::new(&plugins).unwrap();
    let schemas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    let schema = Schema::load_dir(schemas.join("fnv")).unwrap();
    let functions = schemas.join("script/functions.json");
    let catalogue = serde_json::from_slice(&std::fs::read(&functions).unwrap()).unwrap();
    let forms = FormStore::build(&order, &schema);
    let refs = RefTable::build(&order, &schema);
    let data = GameData::build(&order, &schema, FunctionTable::load(&functions).unwrap(), &catalogue, &refs);
    let mut game = Game::new(&data, World::new(&forms, &refs, SimConfig::default()), GameConfig { strict: true, ..Default::default() });
    f(&mut game);
}

/// `body` run as a function; its value is that of `result`.
fn ask(g: &mut Game<'_>, body: &str, result: &str) -> XVal {
    let src = format!("array_var aFiles\narray_var aRows\narray_var a\nstring_var sPath\nstring_var sText\nref rForm\nBegin Function {{ }}\n{body}\nSetFunctionValue ({result})\nEnd\n");
    g.run_query(&src, Default::default()).unwrap_or_else(|e| panic!("{src}: {e}"))
}

#[test]
fn game_folder_data_paths_read_a_merges_loose_files() {
    // JIP's file readers take paths under the game's folder [documented: pWriteFile,
    // "relative to the game's installation path"]; `Data\...` is the Data the game sees,
    // a Mod Organizer 2 merge's mod folders included [observed: Helmet Overlay 1.10 lists
    // `Helmet Overlay\*.txt` and reads each as `data\Helmet Overlay\<name>`; under MO2 the
    // file was only in its mod folder, read as missing, and no overlay showed].
    let _held = lock();
    let dir = Dir::new("read");
    merged_over(&dir.0, true);
    with_game(|g| {
        // The loader's steps: the folder listed, each file read as a table, a string kept
        // on the form of each row.
        let load = r#"let aFiles := GetFilesInFolder "Helmet Overlay/" "*.txt"
let sPath := "data\Helmet Overlay\" + aFiles[0]
let aRows := ReadArrayFromFile $sPath"#;
        assert_eq!(ask(g, load, "ar_Size aFiles"), XVal::Num(1.0), "the merge's loose .txt only");
        assert_eq!(ask(g, load, "aFiles[0]"), XVal::Str("default.txt".into()));
        assert_eq!(ask(g, load, "ar_Size aRows[0]"), XVal::Num(2.0), "two rows, columns first");
        assert_eq!(ask(g, load, "aRows[0][0]"), XVal::Ref(0x800));
        assert_eq!(ask(g, load, "aRows[1][0]"), XVal::Str("t45d.dds".into()));
        assert_eq!(ask(g, load, "aRows[2][1]"), XVal::Str("empty.dds".into()));
        assert_eq!(ask(g, load, "aRows[3][0]"), XVal::Num(1.0));
        let keep = format!("{load}\nlet rForm := aRows[0][0]\nAuxVarSetStr \"*Overlay\" (\"Helmet Overlay\\interface\\hud\\\" + aRows[1][0]), -1, rForm");
        assert_eq!(ask(g, &keep, "AuxVarGetStr \"*Overlay\", 0, HOHelmet"), XVal::Str(r"Helmet Overlay\interface\hud\t45d.dds".into()));

        // The same reader under JIP's and ppNVSE's line readers, the path's case and
        // slashes as the script has them.
        assert_eq!(ask(g, r#"let sText := ReadStringFromFile "data\Helmet Overlay\default.txt" 2 1"#, "sText"), XVal::Str("@HO.esm:000800\t\t$t45d.dds\t\t$helm.dds\t1\t; A helmet".into()));
        assert_eq!(ask(g, r#"let a := pReadFile "Data/helmet overlay/DEFAULT.TXT" 2 3"#, "a[0]"), XVal::Str("@HO.esm:000801\t\t$glasses.dds\t$empty.dds\t0\t; Glasses".into()));

        // Inside an archive is no opened file; without `Data\` the path is under the game's
        // folder, not Data.
        assert_eq!(ask(g, r#"let a := ReadArrayFromFile "data\Helmet Overlay\packed.txt""#, "ar_Size a"), XVal::Num(-1.0), "an archive's file");
        assert_eq!(ask(g, r#"let a := ReadArrayFromFile "Helmet Overlay\default.txt""#, "ar_Size a"), XVal::Num(-1.0), "not a Data path");

        // The game's own Data on disk, any case, as Windows opens it.
        let ho = dir.0.join("game").join("Data").join("HO");
        std::fs::create_dir_all(&ho).unwrap();
        std::fs::write(ho.join("plain.txt"), "5\t6\r\n").unwrap();
        assert_eq!(ask(g, r#"let a := ReadArrayFromFile "Data\ho\PLAIN.txt""#, "a[1]"), XVal::Num(6.0));

        // NVForever's own copy under its layer's game folder comes before the merge's.
        let mine = dir.0.join("layer").join("GameRoot").join("data").join("Helmet Overlay");
        std::fs::create_dir_all(&mine).unwrap();
        std::fs::write(mine.join("default.txt"), "@HO.esm:000801\t$mine.dds\t$empty.dds\t0\r\n").unwrap();
        assert_eq!(ask(g, load, "aRows[1]"), XVal::Str("mine.dds".into()), "NVForever's copy first");
    });
}

#[test]
fn a_data_file_written_this_session_is_read_through_the_game_folder() {
    // A Data write with no folder to write to stays in memory for the session
    // (`mod_files`); the game folder's `Data\...` path reads it too.
    let _held = lock();
    let dir = Dir::new("write");
    merged_over(&dir.0, false);
    with_game(|g| {
        let write = r#"let a := ar_List "first", "second"
pWriteFileAlt "HO\note.txt" a"#;
        assert_eq!(ask(g, write, r#"ReadStringFromFile "data\HO\note.txt" 2 1"#), XVal::Str("second".into()));
    });
    assert!(!dir.0.join("layer").join("HO").exists(), "nothing written to disk");
}
