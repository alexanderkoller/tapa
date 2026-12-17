use chrono::{DateTime, Utc};
use std::{env, path::Path, process::Command, time::SystemTime};

const INPUTS: &[&str] = &["build.rs", "Cargo.toml", "Cargo.lock", "src", "runtime"];

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn revision() -> String {
    // Don't report an unrelated enclosing repository when building a source archive.
    if Path::new(".git").exists() {
        // HEAD changes on checkout, the branch ref changes on commit. Ask Git
        // for the paths so this also works in a linked worktree.
        let branch = git(&["symbolic-ref", "-q", "HEAD"]);
        for name in [
            Some("HEAD"),
            Some("logs/HEAD"),
            branch.as_deref(),
            Some("packed-refs"),
        ]
        .into_iter()
        .flatten()
        {
            if let Some(path) = git(&["rev-parse", "--git-path", name])
                && Path::new(&path).exists()
            {
                println!("cargo:rerun-if-changed={path}");
            }
        }
        if let Some(mut hash) = git(&["rev-parse", "--short=12", "HEAD"]) {
            let mut args = vec!["--no-optional-locks", "status", "--porcelain", "--"];
            args.extend_from_slice(INPUTS);
            if git(&args).is_some_and(|s| !s.is_empty()) {
                hash.push_str("-dirty");
            }
            return hash;
        }
    }
    env::var("GITHUB_SHA")
        .ok()
        .filter(|s| s.len() >= 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|s| s[..12].to_owned())
        .unwrap_or_else(|| "unknown".into())
}

fn build_time() -> DateTime<Utc> {
    match env::var("SOURCE_DATE_EPOCH") {
        Ok(value) => value
            .parse()
            .ok()
            .and_then(|seconds| DateTime::from_timestamp(seconds, 0))
            .expect("SOURCE_DATE_EPOCH must be a valid Unix timestamp"),
        Err(_) => SystemTime::now().into(),
    }
}

fn main() {
    let version = env!("CARGO_PKG_VERSION");
    // Cargo adds the original manifest alongside the normalized one when
    // packaging for crates.io. A local --release build is still a checkout.
    if Path::new("Cargo.toml.orig").is_file() {
        println!("cargo:rustc-env=TYPDOC_VERSION={version}");
        return;
    }
    for input in INPUTS {
        println!("cargo:rerun-if-changed={input}");
    }
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    let time = build_time();
    let time = time.format("%Y-%m-%dT%H:%M:%SZ");
    println!(
        "cargo:rustc-env=TYPDOC_VERSION={version} (built {time}, git {})",
        revision()
    );
}
