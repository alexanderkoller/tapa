use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn build(dir: &Path, args: &[&str], success: bool) {
    let output = Command::new(env!("CARGO_BIN_EXE_typdoc"))
        .current_dir(dir)
        .arg("build")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.success(),
        success,
        "{args:?} {}",
        String::from_utf8_lossy(&output.stderr)
    );
}
fn catalog(out: &Path) -> Value {
    serde_json::from_slice(&fs::read(out.join("_typdoc/versions.json")).unwrap()).unwrap()
}

#[test]
fn release_order_and_failure_recovery() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let out = dir.join("web");
    let site = dir.join("manual.typ");
    fs::write(
        &site,
        r#"#context if target() == "bundle" { document("index.html")[Edition #sys.inputs.edition] } else { [PDF] }"#,
    )
    .unwrap();
    let html = |file: &str| fs::read_to_string(out.join(file)).unwrap();
    build(dir, &[], true);
    assert!(html("index.html").contains("Edition dev"));
    assert_eq!(catalog(&out)["latest"], Value::Null);
    build(dir, &["--release"], false);
    build(dir, &["--release", "../outside"], false);
    build(dir, &["--release", "0.9.0"], true);
    let initial = html("0.9.0/index.html");
    build(dir, &["--release", "0.10.0"], true);
    assert_eq!(html("0.9.0/index.html"), initial);
    fs::write(
        &site,
        r#"#context if target() == "bundle" { document("index.html")[Revised #sys.inputs.edition] } else { [PDF] }"#,
    )
    .unwrap();
    build(dir, &["--release", "0.9.0"], true);
    build(dir, &["--release", "1.0.0-rc.1"], true);
    build(dir, &[], true);
    assert!(html("0.9.0/index.html").contains("Revised 0.9.0"));
    assert!(html("dev/index.html").contains("Revised dev"));
    assert!(html("index.html").contains("Edition 0.10.0"));
    let before = catalog(&out);
    assert_eq!(before["latest"], "0.10.0");
    assert_eq!(
        before["versions"],
        json!(["1.0.0-rc.1", "0.10.0", "0.9.0", "dev"])
    );
    fs::write(&site, "#panic(\"broken\")").unwrap();
    build(dir, &["--release", "0.10.0"], false);
    assert_eq!(catalog(&out), before);
    assert!(html("index.html").contains("Edition 0.10.0"));
}

#[test]
fn release_manifest_and_output_guard() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::create_dir(dir.join("manual")).unwrap();
    fs::write(
        dir.join("manual/manual.typ"),
        r#"#context if target() == "bundle" { document("index.html")[Version #sys.inputs.version] } else { [PDF] }"#,
    )
    .unwrap();
    fs::write(dir.join("typst.toml"), "[package]\nversion = \"2.1.0\"").unwrap();
    build(dir, &["manual/manual.typ", "--release", "2.0.0"], false);
    assert!(!dir.join("web").exists());
    fs::create_dir(dir.join("web")).unwrap();
    fs::write(dir.join("web/user.md"), "keep").unwrap();
    build(dir, &["manual/manual.typ", "--release"], false);
    assert!(dir.join("web/user.md").exists());
    build(
        dir,
        &["manual/manual.typ", "--release", "--out", "public"],
        true,
    );
    assert!(
        fs::read_to_string(dir.join("public/2.1.0/index.html"))
            .unwrap()
            .contains("Version 2.1.0")
    );
}

#[test]
fn shared_theme_and_edition_specific_examples() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path();
    let build = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_typdoc"))
            .args(["build", "examples/minimal/manual.typ", "--out"])
            .arg(out)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    build(&["--release", "1.2.0"]);
    let release = out.join("1.2.0/api/tile/index.html");
    let html = fs::read_to_string(&release).unwrap();
    assert!(html.contains("../../../_typdoc/site.js") && html.contains("data-edition=\"1.2.0\""));
    build(&[]);
    assert_eq!(html, fs::read_to_string(release).unwrap());
    assert!(
        fs::read_to_string(out.join("api/tile/index.html"))
            .unwrap()
            .contains("../../_typdoc/site.js")
    );
    assert!(
        fs::read_to_string(out.join("dev/index.html"))
            .unwrap()
            .contains("data-edition=\"dev\"")
    );
    assert_eq!(
        catalog(out)["pages"]["dev"],
        json!(["api/index.html", "api/tile/index.html"])
    );
    assert!(out.join("_typdoc/runtime/editor.js").exists());
    assert!(out.join("1.2.0/runtime/sources.json.gz").exists());
    assert!(!out.join("1.2.0/runtime/editor.js").exists());
    assert!(out.join("dev/runtime/sources.json.gz").is_file());
    assert!(html.contains(r#"data-playground="true""#));
    build(&["--no-playground"]);
    assert!(!out.join("dev/runtime").exists());
    assert!(out.join("_typdoc/runtime/editor.js").is_file());
    assert_eq!(
        html,
        fs::read_to_string(out.join("1.2.0/api/tile/index.html")).unwrap()
    );
}

#[test]
fn cli_version_is_embedded_and_independent_of_the_current_project() {
    let dir = tempfile::tempdir().unwrap();
    let version = format!("typdoc {}", env!("CARGO_PKG_VERSION"));
    let run = |arg: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_typdoc"))
            .current_dir(dir.path())
            .env("GITHUB_SHA", "0000000000000000000000000000000000000000")
            .env("SOURCE_DATE_EPOCH", "0")
            .arg(arg)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(output.stderr.is_empty());
        String::from_utf8(output.stdout).unwrap()
    };
    let output = run("--version");
    assert_eq!(output, run("-V"));
    assert_eq!(output, format!("typdoc {}\n", env!("TYPDOC_VERSION")));
    if Path::new("Cargo.toml.orig").is_file() {
        assert_eq!(output, format!("{version}\n"));
    } else {
        let details = output.strip_prefix(&format!("{version} (built ")).unwrap();
        let (timestamp, revision) = details
            .trim_end()
            .strip_suffix(')')
            .unwrap()
            .split_once(", git ")
            .unwrap();
        assert_eq!(timestamp.len(), 20);
        assert!(timestamp.ends_with('Z'));
        let hash = revision.trim_end_matches("-dirty");
        if let Ok(head) = Command::new("git").args(["rev-parse", "HEAD"]).output()
            && Path::new(".git").exists()
            && head.status.success()
        {
            assert!(
                hash.len() >= 12 && head.stdout.starts_with(hash.as_bytes()),
                "{output}"
            );
        }
    }
}
