//! The vendored `pbr_functions.wesl` as one run's hooks leave it, for tests that read its
//! text (#6219): its `NVF_LIGHTS_*` defs resolved for the run's defs
//! ([`super::pbr_functions_defs`]) by `hook_resolve.rs`. The composition itself is the
//! shader cache's (wesl's conditional compilation); `nvf-shader-tests/tests/pbr_hooks.rs`
//! proves it equals what the six text patchers made.

pub(crate) use super::hook_resolve::{resolve, vendored};
use super::{pbr_functions_defs, PbrFunctionsRun};

/// The vendored file with `run`'s hooks resolved.
pub(crate) fn hooked(run: PbrFunctionsRun) -> String {
    resolve(&vendored(), &pbr_functions_defs(run))
}

/// The display-value sum with the gate (no SSS, no RT shadows).
pub(crate) fn display() -> String {
    hooked(PbrFunctionsRun { physical: false, sss: false, rt_hard: false, pairing: false })
}

/// Physical lighting without the pairing or SSS.
pub(crate) fn physical() -> String {
    hooked(PbrFunctionsRun { physical: true, sss: false, rt_hard: false, pairing: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_run_leaves_no_run_def_and_balanced_braces() {
        for physical in [false, true] {
            for sss in [false, true] {
                for other in [false, true] {
                    let run = PbrFunctionsRun { physical, sss, rt_hard: other && !physical, pairing: other && physical };
                    let text = hooked(run);
                    assert!(!text.contains("@if(NVF_LIGHTS_") && !text.lines().any(|l| l.contains("@if(") && l.contains("NVF_LIGHTS_")), "{run:?} left a run def");
                    assert_eq!(text.matches('{').count(), text.matches('}').count(), "{run:?}");
                }
            }
        }
    }
}
