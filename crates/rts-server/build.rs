//! Embeds the git commit of the build, which the server tells every client.

use std::path::Path;
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let text = text.trim();
    (out.status.success() && !text.is_empty()).then(|| text.to_string())
}

fn main() {
    println!("cargo:rerun-if-env-changed=OA_GIT_COMMIT");
    let commit = std::env::var("OA_GIT_COMMIT")
        .ok()
        .filter(|c| !c.trim().is_empty())
        // The same as in scripts/build-wasm.sh. Ends in `-dirty` if there are uncommitted changes.
        .or_else(|| {
            git(&[
                "describe",
                "--always",
                "--dirty",
                "--abbrev=12",
                "--exclude=*",
            ])
        })
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=OA_GIT_COMMIT={commit}");

    // Commits and checkouts append to this log. The crates tell whether the build is dirty.
    if let Some(log) = git(&["rev-parse", "--git-path", "logs/HEAD"]) {
        if Path::new(&log).exists() {
            println!("cargo:rerun-if-changed={log}");
        }
    }
    println!("cargo:rerun-if-changed=..");
}
