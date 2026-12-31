//! Tools for tests: [`random_match`] and golden files.
//!
//! Golden files hold expected output that is committed to the repository and compared by tests.
//!
//! After an intended change, rewrite them with `UPDATE_GOLDEN=1 cargo test --workspace golden`
//! and review the diff like any other code change.
//!
//! `rts-sim` and `rts-ai` goldens use the host C library's rounding (such as `atan2f`, which glibc
//! 2.41 changed). The committed files come from glibc 2.41 (Debian 13), the image CI uses. On a
//! system that rounds differently, [`assert_all_golden`] says so: regenerate the files on the
//! commit you started from, then compare your change against those. Tests that link
//! `rts-skirmish`'s portable `libm` overrides (such as `rts-server`'s `view_golden`) use
//! [`assert_all_golden_portable`] and do not depend on the host C math library.

pub mod random_match;

use std::path::Path;

/// Compares `actual` with the committed file at `path`, or rewrites it when `UPDATE_GOLDEN` is set.
/// The error names the first line that differs.
pub fn check_golden(path: impl AsRef<Path>, actual: &str) -> Result<(), String> {
    let path = path.as_ref();
    if std::env::var_os("UPDATE_GOLDEN").is_some_and(|v| v != "0") {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        return std::fs::write(path, actual).map_err(|e| format!("{}: {e}", path.display()));
    }
    let expected = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    match first_difference(&expected, actual) {
        None => Ok(()),
        Some((line, want, got)) => Err(format!(
            "{}:{line} differs\n  expected: {want}\n  actual:   {got}\n\
             If this change is intended, rerun with UPDATE_GOLDEN=1 and commit the file.",
            path.display()
        )),
    }
}

/// Panics with every failure in `results`, so one run reports all stale golden files.
pub fn assert_all_golden(results: impl IntoIterator<Item = Result<(), String>>) {
    let failures: Vec<String> = results.into_iter().filter_map(Result::err).collect();
    let hint = if float_math_digest() == REFERENCE_FLOAT_MATH {
        ""
    } else {
        "\nThis system's math library rounds differently from the one that produced the golden \
         files, so simulation goldens can differ without any code change. See rts-testkit."
    };
    assert!(failures.is_empty(), "\n{}{hint}", failures.join("\n"));
}

/// Like [`assert_all_golden`], for tests that link `rts-skirmish`'s portable `libm` overrides and
/// therefore do not depend on how the host C math library rounds.
pub fn assert_all_golden_portable(results: impl IntoIterator<Item = Result<(), String>>) {
    let failures: Vec<String> = results.into_iter().filter_map(Result::err).collect();
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// [`float_math_digest`] on the system that produced the committed files.
const REFERENCE_FLOAT_MATH: u64 = 0x5ca7_3150_93f3_afa0;

/// Hashes the results of the C math functions the simulation uses, over a sweep of inputs.
fn float_math_digest() -> u64 {
    let mut hash = 0u64;
    for i in 1..20_000u16 {
        let x = std::hint::black_box(f32::from(i) * 0.0137);
        let y = std::hint::black_box(f32::from(i % 97) - 48.3);
        for v in [
            x.sin(),
            x.cos(),
            y.atan2(x),
            x.hypot(y),
            x.ln(),
            x.powf(0.37),
        ] {
            hash = (hash ^ u64::from(v.to_bits())).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

fn first_difference<'a>(expected: &'a str, actual: &'a str) -> Option<(usize, &'a str, &'a str)> {
    if expected == actual {
        return None;
    }
    let (mut want, mut got) = (expected.split('\n'), actual.split('\n'));
    let mut line = 1;
    loop {
        match (want.next(), got.next()) {
            (w, g) if w != g => return Some((line, w.unwrap_or("<end>"), g.unwrap_or("<end>"))),
            (None, None) => return None,
            _ => line += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_the_first_differing_line() {
        assert_eq!(first_difference("a\nb\n", "a\nb\n"), None);
        assert_eq!(first_difference("a\nb\n", "a\nc\n"), Some((2, "b", "c")));
        assert_eq!(first_difference("a\n", "a\nb\n"), Some((2, "", "b")));
        assert_eq!(first_difference("a\nb", "a"), Some((2, "b", "<end>")));
    }
}
