use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

struct Watch(Child);
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn get_bytes(addr: &str, path: &str) -> Vec<u8> {
    let mut socket = TcpStream::connect(addr).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write!(socket, "GET /{path} HTTP/1.0\r\nHost: {addr}\r\n\r\n").unwrap();
    let mut reply = vec![];
    socket.read_to_end(&mut reply).unwrap();
    let offset = reply.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    assert!(
        reply.starts_with(b"HTTP/1.0 200") || reply.starts_with(b"HTTP/1.1 200"),
        "{path}"
    );
    reply.split_off(offset + 4)
}

fn get(addr: &str, path: &str) -> String {
    String::from_utf8(get_bytes(addr, path)).unwrap()
}

fn wait(addr: &str, revision: u64, error: bool) {
    let start = Instant::now();
    loop {
        let state: serde_json::Value = serde_json::from_str(&get(addr, "__typdoc_status")).unwrap();
        if state["revision"] == revision && state["error"].is_string() == error {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(25),
            "last watch status {state}"
        );
        std::thread::sleep(Duration::from_millis(80));
    }
}

#[test]
fn rebuilds_on_included_files_and_recovers() {
    let tmp = tempfile::tempdir().unwrap();
    let page = tmp.path().join("content.typ");
    fs::write(
        tmp.path().join("manual.typ"),
        r#"#context if target() == "bundle" { document("index.html")[#include "content.typ"] } else { include "content.typ" }"#,
    )
    .unwrap();
    let log = tmp.path().join("watch.log");
    let stdout = fs::File::create(&log).unwrap();
    let stderr = stdout.try_clone().unwrap();
    let _proc = Watch(
        Command::new(env!("CARGO_BIN_EXE_typdoc"))
            .current_dir(tmp.path())
            .args(["watch", "--port", "0"])
            .stdout(Stdio::from(stdout))
            .stderr(Stdio::from(stderr))
            .spawn()
            .unwrap(),
    );
    let output_until = |needle: &str| {
        let start = Instant::now();
        loop {
            let text = fs::read_to_string(&log).unwrap();
            if text.contains(needle) {
                return text;
            }
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "waiting for {needle} in {text}"
            );
            std::thread::sleep(Duration::from_millis(60));
        }
    };
    let failed = output_until("Waiting for edits");
    assert!(failed.contains("Building the documentation"));
    assert!(!failed.contains("http://"));
    fs::write(&page, "First edition").unwrap();
    let ready = output_until("Preview http://");
    assert!(ready.find("✓ Built").unwrap() < ready.find("Preview http://").unwrap());
    assert!(ready.contains("Preparing illustrations"));
    let addr = ready
        .lines()
        .find_map(|line| line.strip_prefix("Preview http://"))
        .unwrap()
        .trim_end_matches('/');
    let first = get(addr, "");
    let pdf = get_bytes(addr, "manual.pdf");
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(first.contains("First edition") && first.contains("__typdoc_status"));
    wait(addr, 1, false);
    assert!(!tmp.path().join("web").exists());
    assert!(!tmp.path().join("dist").exists());
    fs::remove_file(&page).unwrap();
    wait(addr, 1, true);
    assert_eq!(pdf, get_bytes(addr, "manual.pdf"));
    assert!(get(addr, "").contains("First edition"));
    fs::write(page, "Revised edition").unwrap();
    wait(addr, 2, false);
    assert_ne!(pdf, get_bytes(addr, "manual.pdf"));
    assert!(get(addr, "").contains("Revised edition"));
    let rebuilt = output_until("✓ Rebuilt");
    assert!(rebuilt.contains("Changed content.typ"));
    assert_eq!(rebuilt.matches("Preview http://").count(), 1);
    assert!(!rebuilt.contains('\x1b'));
    assert!(rebuilt.contains("✓ Built") && rebuilt.contains("✗ Failed"));
}

#[test]
fn reuses_examples_and_editor_until_their_inputs_change() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let site = root.join("manual.typ");
    let lib = root.join("lib.typ");
    let log = root.join("watch.log");
    let source = r##"
#context if target() == "bundle" {
document("index.html")[First edition]
asset("examples.json", bytes(json.encode((
    (main: "#include \"lib.typ\"", files: (:), preview: "first"),
    (main: "Independent", files: (:), preview: "second"),
))))
} else { [PDF] }
"##;
    fs::write(&site, source).unwrap();
    fs::write(&lib, "Original").unwrap();
    assert!(
        Command::new(env!("CARGO_BIN_EXE_typdoc"))
            .current_dir(root)
            .args(["build", "--release", "1.0.0"])
            .status()
            .unwrap()
            .success()
    );
    let published = fs::read(root.join("web/_typdoc/versions.json")).unwrap();
    let archived = fs::read(root.join("web/index.html")).unwrap();
    let stdout = fs::File::create(&log).unwrap();
    let _proc = Watch(
        Command::new(env!("CARGO_BIN_EXE_typdoc"))
            .current_dir(root)
            .args(["watch", "--port", "0"])
            .stderr(stdout.try_clone().unwrap())
            .stdout(stdout)
            .spawn()
            .unwrap(),
    );
    let start = Instant::now();
    let addr = loop {
        let text = fs::read_to_string(&log).unwrap();
        if let Some(url) = text.lines().find_map(|s| s.strip_prefix("Preview http://")) {
            break url.trim_end_matches('/').to_owned();
        }
        assert!(start.elapsed() < Duration::from_secs(20), "{text}");
        std::thread::sleep(Duration::from_millis(60));
    };
    let stages = || {
        let text = fs::read_to_string(&log).unwrap();
        (
            text.matches("Checking 2 examples").count(),
            text.matches("Checking 1 example").count(),
            text.matches("Preparing the example editor").count(),
        )
    };
    let bundle = || get_bytes(&addr, "runtime/sources.json.gz");
    let original = bundle();
    let catalog: serde_json::Value =
        serde_json::from_str(&get(&addr, "_typdoc/versions.json")).unwrap();
    assert_eq!(catalog["versions"], serde_json::json!(["1.0.0", "dev"]));
    assert!(get(&addr, "1.0.0/").contains("First edition"));
    assert!(get(&addr, "_typdoc/runtime/play.js").contains("openExample"));
    assert_eq!(stages(), (1, 0, 1));

    let revised = source.replace("First edition", "Second edition");
    fs::write(&site, &revised).unwrap();
    wait(&addr, 2, false);
    assert_eq!(stages(), (1, 0, 1));
    assert_eq!(bundle(), original);
    assert!(get(&addr, "").contains("Second edition"));

    fs::write(&site, revised.replace("Independent", "Edited")).unwrap();
    wait(&addr, 3, false);
    assert_eq!(stages(), (1, 1, 1));

    fs::write(&lib, "#panic(\"broken\")").unwrap();
    wait(&addr, 3, true);
    assert_eq!(bundle(), original);
    fs::write(&lib, "Updated").unwrap();
    wait(&addr, 4, false);
    assert_eq!(stages(), (1, 3, 2));
    assert_ne!(bundle(), original);
    assert_eq!(
        fs::read(root.join("web/_typdoc/versions.json")).unwrap(),
        published
    );
    assert_eq!(fs::read(root.join("web/index.html")).unwrap(), archived);
    assert!(!root.join("web/dev").exists());
    assert!(get(&addr, "1.0.0/").contains("First edition"));
    assert!(get(&addr, "dev/").contains("Second edition"));
    fs::write(root.join("LICENSE"), "New license").unwrap();
    wait(&addr, 5, false);
    assert_eq!(stages(), (1, 3, 3));
}

#[test]
fn serves_the_generated_unicode_symbol_url() {
    let tmp = tempfile::tempdir().unwrap();
    let log = tmp.path().join("watch.log");
    let stdout = fs::File::create(&log).unwrap();
    let _proc = Watch(
        Command::new(env!("CARGO_BIN_EXE_typdoc"))
            .args([
                "watch",
                "tests/fixtures/links.typ",
                "--no-playground",
                "--port",
                "0",
                "--out",
            ])
            .arg(tmp.path().join("web"))
            .stderr(stdout.try_clone().unwrap())
            .stdout(stdout)
            .spawn()
            .unwrap(),
    );
    let start = Instant::now();
    let addr = loop {
        let text = fs::read_to_string(&log).unwrap();
        if let Some(url) = text.lines().find_map(|s| s.strip_prefix("Preview http://")) {
            break url.trim_end_matches('/').to_owned();
        }
        assert!(start.elapsed() < Duration::from_secs(20), "{text}");
        std::thread::sleep(Duration::from_millis(60));
    };
    let guide = get(&addr, "");
    let url = guide
        .split("href=\"")
        .find(|s| s.starts_with("api/caf"))
        .unwrap();
    let path = url.split('#').next().unwrap();
    assert_eq!(path, "api/caf%C3%A9/index.html");
    for url in [format!("{path}?edition=dev"), "api/caf%C3%A9/".into()] {
        let html = get(&addr, &url);
        assert!(html.contains("Make coffee.") && html.contains("id=\"café\""));
    }
}
