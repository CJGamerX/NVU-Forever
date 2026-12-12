//! Which build this is (docs/design/nightly-channel.md §3).
//!
//! The release version is the workspace's (`CARGO_PKG_VERSION`), which only a release
//! changes. A nightly build of `main` keeps that number and says what it is through
//! build-time variables, set by the nightly workflow and read here with `option_env!`
//! (Cargo rebuilds this crate when one changes):
//!
//! - `NVF_CHANNEL=nightly`: a nightly. Unset (or any other value): a stable release or a
//!   local build, which say exactly what they said before this crate existed.
//! - `NVF_BUILD_ID=20261210.1`: the nightly's id, its UTC build date and the day's run.
//! - `NVF_GIT_COMMIT`: the commit it was built from (the player reports already read it).
//!
//! [`describe`] is the one string every place that must tell builds apart uses:
//! `0.9.2` for a stable build, `0.9.2+nightly.20261210.1` for a nightly (semver build data,
//! which the launcher's version comparison already ignores). [`display`] is the player's
//! words for it.

use std::sync::OnceLock;

/// The release version, the workspace's.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Which line of builds a build belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// A release, or a local build.
    Stable,
    /// A nightly build of `main`.
    Nightly,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Nightly => "nightly",
        }
    }
}

/// A build's identity: its release version, and for a nightly its build id (empty when the
/// nightly was built without one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    pub version: String,
    pub nightly: Option<String>,
}

/// Whether `s` may stand in a build id: letters, digits and `.`, at most 32, not empty.
/// It ends up in file names, headers and the co-op service's lobby list.
fn safe_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.')
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

impl Build {
    /// The build that the variables `channel` (`NVF_CHANNEL`) and `id` (`NVF_BUILD_ID`) make
    /// of release `version`. An id that is not [`safe_id`] is left out.
    pub fn from_vars(version: &str, channel: Option<&str>, id: Option<&str>) -> Build {
        let nightly = (channel.map(str::trim) == Some("nightly")).then(|| id.map(str::trim).filter(|i| safe_id(i)).unwrap_or_default().to_string());
        Build { version: version.to_string(), nightly }
    }

    /// A [`Build::describe`] string read back (another game's, a save's). Build data other
    /// than a nightly's counts as stable.
    pub fn parse(s: &str) -> Build {
        let s = s.trim();
        let (version, meta) = s.split_once('+').unwrap_or((s, ""));
        let nightly = match meta {
            "nightly" => Some(String::new()),
            m => m.strip_prefix("nightly.").filter(|i| safe_id(i)).map(str::to_string),
        };
        Build { version: version.to_string(), nightly }
    }

    pub fn channel(&self) -> Channel {
        if self.nightly.is_some() {
            Channel::Nightly
        } else {
            Channel::Stable
        }
    }

    /// `0.9.2`, or `0.9.2+nightly.20261210.1` (`0.9.2+nightly` without an id).
    pub fn describe(&self) -> String {
        match self.nightly.as_deref() {
            None => self.version.clone(),
            Some("") => format!("{}+nightly", self.version),
            Some(id) => format!("{}+nightly.{id}", self.version),
        }
    }

    /// The player's words: `0.9.2`, or `Nightly 10 Dec 2026 (after 0.9.2)` (the id's date;
    /// `Nightly <id> (after 0.9.2)` when the id does not start with one).
    pub fn display(&self) -> String {
        let Some(id) = self.nightly.as_deref() else {
            return self.version.clone();
        };
        let date = id.get(..8).filter(|d| d.bytes().all(|b| b.is_ascii_digit())).and_then(|d| {
            let (y, m, day) = (&d[..4], d[4..6].parse::<usize>().ok()?, d[6..].parse::<u32>().ok()?);
            (1..=31).contains(&day).then_some(())?;
            Some(format!("{day} {} {y}", MONTHS.get(m.checked_sub(1)?)?))
        });
        match (date, id) {
            (Some(d), _) => format!("Nightly {d} (after {})", self.version),
            (None, "") => format!("Nightly (after {})", self.version),
            (None, id) => format!("Nightly {id} (after {})", self.version),
        }
    }

    /// Whether a co-op game between this build and `other` may start. Two stable builds
    /// leave it to the co-op protocol number, as before; a nightly plays only with the very
    /// same nightly, since a day's changes need not bump the protocol.
    pub fn plays_with(&self, other: &Build) -> bool {
        (self.nightly.is_none() && other.nightly.is_none()) || self == other
    }
}

/// This build.
pub fn this() -> &'static Build {
    static B: OnceLock<Build> = OnceLock::new();
    B.get_or_init(|| Build::from_vars(VERSION, option_env!("NVF_CHANNEL"), option_env!("NVF_BUILD_ID")))
}

/// This build's channel.
pub fn channel() -> Channel {
    this().channel()
}

/// This nightly's build id (none on a stable build, or a nightly built without one).
pub fn build_id() -> Option<&'static str> {
    this().nightly.as_deref().filter(|i| !i.is_empty())
}

/// The commit this build was made from, when the build says (`NVF_GIT_COMMIT`).
pub fn commit() -> Option<&'static str> {
    option_env!("NVF_GIT_COMMIT").map(str::trim).filter(|c| !c.is_empty() && c.len() <= 64 && c.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// [`Build::describe`] of this build: `0.9.2` on a stable build.
pub fn describe() -> &'static str {
    static S: OnceLock<String> = OnceLock::new();
    S.get_or_init(|| this().describe())
}

/// [`Build::display`] of this build: `0.9.2` on a stable build.
pub fn display() -> &'static str {
    static S: OnceLock<String> = OnceLock::new();
    S.get_or_init(|| this().display())
}

/// [`describe`] on a nightly, nothing on a stable build: for fields that a stable build
/// leaves out, so what it writes stays as it was.
pub fn nightly_describe() -> Option<&'static str> {
    (channel() == Channel::Nightly).then(describe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_the_variables_a_build_is_its_version() {
        let b = Build::from_vars("0.9.2", None, None);
        assert_eq!((b.describe(), b.display(), b.channel()), ("0.9.2".into(), "0.9.2".into(), Channel::Stable));
        // Only `nightly` makes a nightly; an id alone does nothing.
        assert_eq!(Build::from_vars("0.9.2", Some("beta"), Some("1")).describe(), "0.9.2");
        assert_eq!(Build::from_vars("0.9.2", None, Some("20261210.1")).describe(), "0.9.2");
    }

    #[test]
    fn a_nightly_says_its_id_and_date() {
        let b = Build::from_vars("0.9.2", Some("nightly"), Some("20261210.1"));
        assert_eq!(b.channel(), Channel::Nightly);
        assert_eq!(b.describe(), "0.9.2+nightly.20261210.1");
        assert_eq!(b.display(), "Nightly 10 Dec 2026 (after 0.9.2)");
        assert_eq!(Build::from_vars("0.9.2", Some("nightly"), None).describe(), "0.9.2+nightly");
        assert_eq!(Build::from_vars("0.9.2", Some("nightly"), None).display(), "Nightly (after 0.9.2)");
        assert_eq!(Build::from_vars("0.9.2", Some("nightly"), Some("abc")).display(), "Nightly abc (after 0.9.2)");
        assert_eq!(Build::from_vars("0.9.2", Some("nightly"), Some("20261340.1")).display(), "Nightly 20261340.1 (after 0.9.2)", "no month 13");
    }

    #[test]
    fn an_unsafe_id_is_left_out() {
        for bad in ["", "a/b", "20261210 1", "x\"y", &"9".repeat(33), "-rf"] {
            assert_eq!(Build::from_vars("0.9.2", Some("nightly"), Some(bad)).describe(), "0.9.2+nightly", "{bad:?}");
        }
    }

    #[test]
    fn describe_reads_back() {
        for s in ["0.9.2", "0.9.2+nightly", "0.9.2+nightly.20261210.1"] {
            assert_eq!(Build::parse(s).describe(), s);
        }
        assert_eq!(Build::parse("0.9.2+local").channel(), Channel::Stable);
        assert_eq!(Build::parse("0.9.2+nightly.a/b"), Build { version: "0.9.2".into(), nightly: None });
    }

    #[test]
    fn nightlies_play_only_with_the_same_nightly() {
        let p = Build::parse;
        assert!(p("0.9.2").plays_with(&p("0.9.2")));
        assert!(p("0.9.2").plays_with(&p("0.9.1")), "stable builds leave it to the protocol number");
        assert!(p("0.9.2+nightly.20261210.1").plays_with(&p("0.9.2+nightly.20261210.1")));
        assert!(!p("0.9.2+nightly.20261210.1").plays_with(&p("0.9.2+nightly.20261211.1")));
        assert!(!p("0.9.2+nightly.20261210.1").plays_with(&p("0.9.2")));
        assert!(!p("0.9.2").plays_with(&p("0.9.2+nightly.20261210.1")));
    }

    /// A test build sets none of the variables, so it is what a stable release is.
    #[test]
    fn this_build_is_stable_in_tests() {
        if option_env!("NVF_CHANNEL").is_none() {
            assert_eq!((describe(), display(), channel(), build_id(), nightly_describe()), (VERSION, VERSION, Channel::Stable, None, None));
        }
    }
}
