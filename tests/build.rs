use quick_xml::{Reader, events::Event};
use std::{collections::BTreeSet, fs, io::Read, path::Path, process::Command};

fn build(example: &str, out: &Path, options: &[&str]) {
    let output = Command::new(env!("CARGO_BIN_EXE_tapa"))
        .arg("build")
        .arg(format!(
            "examples/{example}/{}",
            if example == "pergamon" {
                "pergamon.typ"
            } else {
                "manual.typ"
            }
        ))
        .arg("--out")
        .arg(out)
        .args(options)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let log = String::from_utf8_lossy(&output.stdout);
    assert!(log.contains("Checking ") && !log.contains("width"), "{log}");
}

#[test]
fn minimal_inline() {
    let tmp = tempfile::tempdir().unwrap();
    build("minimal", tmp.path(), &["--inline", "--no-playground"]);
    let html = fs::read_to_string(tmp.path().join("index.html")).unwrap();
    assert!(html.contains("api/tile/index.html"));
    assert!(html.contains("class=\"version\""));
    assert!(html.contains("<svg"));
    assert!(html.contains(r#"class="layout guide""#));
    let api = fs::read_to_string(tmp.path().join("api/tile/index.html")).unwrap();
    assert!(api.contains(r#"class="layout api symbol""#));
    assert!(api.contains(r#"href="../../custom.css""#));
    assert!(api.contains(r##"href="#size"><code>size</code></a>: <code>16pt</code>"##));
    assert!(tmp.path().join("custom.css").is_file());
    assert!(!html.contains("data-illustration"));
    assert!(html.contains(r#"data-playground="false""#));
    assert!(!tmp.path().join("runtime").exists());
}

#[test]
fn pergamon() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    build("pergamon", dir, &[]);
    assert!(
        fs::read(dir.join("manual.pdf"))
            .unwrap()
            .starts_with(b"%PDF-")
    );
    let examples: Vec<serde_json::Value> =
        serde_json::from_slice(&fs::read(dir.join("examples.json")).unwrap()).unwrap();
    let reference = fs::read_to_string(dir.join("api/format-reference/index.html")).unwrap();
    let signature = reference
        .split_once(r#"class="signature">"#)
        .unwrap()
        .1
        .split_once("</div>")
        .unwrap()
        .0;
    assert!(signature.contains(": bool = <code>true</code>"));
    assert!(!signature.contains("<h2"));
    assert_eq!(examples.len(), 37);
    let mut json = String::new();
    flate2::read::GzDecoder::new(fs::File::open(dir.join("index.figures.json.gz")).unwrap())
        .read_to_string(&mut json)
        .unwrap();
    let archive: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(archive["figures"].as_array().unwrap().len(), 18);
    assert!(!archive["figures"].to_string().contains("<symbol"));
    assert!(archive["symbols"].as_str().unwrap().contains("<symbol"));
    let mut pages = vec![dir.join("index.html")];
    for item in fs::read_dir(dir.join("api")).unwrap() {
        let path = item.unwrap().path();
        pages.push(if path.is_dir() {
            path.join("index.html")
        } else {
            path
        });
    }
    assert_eq!(pages.len(), 40);
    let guide = fs::read_to_string(dir.join("index.html")).unwrap();
    let overview = fs::read_to_string(dir.join("api/index.html")).unwrap();
    assert!(guide.contains("href=\"api/index.html\""));
    assert!(guide.contains("href=\"api/index.html#"));
    assert!(!guide.contains("class=\"entries\""));
    assert!(overview.contains("class=\"entries\"") && overview.contains("Main functions"));
    assert!(overview.contains("href=\"cite/index.html#"));
    let cite = fs::read_to_string(dir.join("api/cite/index.html")).unwrap();
    assert!(cite.contains("href=\"../index.html#") && cite.contains("href=\"../../index.html\""));
    assert!(guide.contains("class=\"version\""));
    for file in ["editor.js", "editor-deps.js", "editor-licenses.txt"] {
        assert!(dir.join("_tapa/runtime").join(file).is_file());
    }
    assert!(guide.contains(r#"id="builtin-citation-styles""#));
    assert!(cite.contains(r#"id="form""#));
    assert!(
        fs::read_to_string(dir.join("api/print-bibliography/index.html"))
            .unwrap()
            .contains(r#"id="sorting""#)
    );
    let mut slots = BTreeSet::new();
    let mut links = 0;
    for page in pages {
        let text = fs::read_to_string(&page).unwrap();
        let mut reader = Reader::from_str(&text);
        reader.config_mut().check_end_names = false;
        reader.config_mut().allow_dangling_amp = true;
        loop {
            match reader.read_event().unwrap() {
                Event::Eof => break,
                Event::Start(tag) => {
                    if tag.name().as_ref() == b"div"
                        && let Some(attr) = tag.try_get_attribute("data-example").unwrap()
                    {
                        assert!(
                            slots.insert(
                                String::from_utf8_lossy(&attr.value)
                                    .parse::<usize>()
                                    .unwrap()
                            )
                        );
                    }
                    if tag.name().as_ref() != b"a" {
                        continue;
                    }
                    let Some(attr) = tag.try_get_attribute("href").unwrap() else {
                        continue;
                    };
                    let href = String::from_utf8_lossy(&attr.value);
                    if href.contains(':') {
                        continue;
                    }
                    let (file, fragment) = href.split_once('#').unwrap_or((&href, ""));
                    let target = if file.is_empty() {
                        page.clone()
                    } else {
                        page.parent().unwrap().join(file)
                    };
                    assert!(target.is_file(), "missing {href} in {page:?}");
                    if !fragment.is_empty() {
                        let dest = fs::read_to_string(target).unwrap();
                        assert!(
                            dest.contains(&format!("id=\"{fragment}\"")),
                            "broken {href} in {page:?}"
                        );
                    }
                    links += 1;
                }
                _ => {}
            }
        }
    }
    assert_eq!(slots, (0..37).collect());
    println!("Checked {links} internal links");
}

#[test]
fn scoped_examples_follow_references() {
    let tmp = tempfile::tempdir().unwrap();
    build("scopes", tmp.path(), &["--inline"]);
    let examples: Vec<serde_json::Value> =
        serde_json::from_slice(&fs::read(tmp.path().join("examples.json")).unwrap()).unwrap();
    assert!(tmp.path().join("_tapa/runtime/editor.js").is_file());
    assert_eq!(examples.len(), 7);
    assert_eq!(
        examples[0]["main"],
        "#import \"lib.typ\": *\nOuter\n  #tile()\nEnd"
    );
    assert_eq!(examples[0]["focus"], serde_json::json!([[3, 3]]));
    assert_eq!(
        examples[1]["main"],
        "#import \"lib.typ\": *\nInner\n#tile()\nEnd"
    );
    assert_eq!(examples[2]["files"]["note.txt"], "Hello");
    assert_eq!(examples[2]["display"], "note.txt");
    assert_eq!(examples[3], examples[0]);
    assert_eq!(examples[4]["main"], "#import \"lib.typ\": *\n#tile()");
    assert_eq!(examples[5], examples[1]);
    assert_eq!(
        examples[6]["main"],
        "#import \"lib.typ\": *\nDefault override\n#tile()"
    );
    let api = fs::read_to_string(tmp.path().join("api/tile/index.html")).unwrap();
    assert!(api.contains("data-example=\"5\"") && api.contains("data-example=\"6\""));
    assert!(!api.contains("data-tapa-preview"));
    assert!(api.contains("<svg"));
}

#[test]
fn filters_only_the_two_expected_html_warnings() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("manual.typ"),
        r#"#context if target() == "bundle" { document("index.html")[#v(2pt) #h(4pt) Test] } else { [PDF] }"#,
    )
    .unwrap();
    for verbose in [false, true] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_tapa"));
        command.current_dir(dir.path()).arg("build");
        if verbose {
            command.arg("--verbose");
        }
        let output = command.output().unwrap();
        let log = String::from_utf8(output.stdout).unwrap();
        let warnings = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{warnings}");
        assert!(log.contains("1 page") && !log.contains("1 pages"));
        assert!(!log.contains('\x1b'));
        assert!(warnings.contains("h was ignored during HTML export"));
        assert_eq!(warnings.contains("bundle export is experimental"), verbose);
        assert_eq!(
            warnings.contains("v was ignored during HTML export"),
            verbose
        );
    }
}

#[test]
fn discovers_package_manual_and_resolves_duplicate_anchors() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("package")).unwrap();
    for file in [
        "lib.typ",
        "typst.toml",
        "style.css",
        "site.js",
        "fonts/LibertinusSerif-Regular.otf",
        "fonts/LibertinusSerif-Bold.otf",
        "fonts/OFL.txt",
    ] {
        let path = Path::new("package").join(file);
        fs::create_dir_all(root.join(path.parent().unwrap())).unwrap();
        fs::copy(&path, root.join(&path)).unwrap();
    }
    fs::write(
        root.join("typst.toml"),
        "[package]\nname = 'tiles'\nversion = '1.0.0'",
    )
    .unwrap();
    fs::write(
        root.join("tiles.typ"),
        r#"#import "package/lib.typ": manual
#show: manual.with(title: "Tiles")
= An explicit anchor <sec:citation-styles>
== Repeated
== Repeated
== Repeated
#heading(level: 2)[]
"#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_tapa"))
        .current_dir(root)
        .arg("build")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let html = fs::read_to_string(root.join("web/dev/index.html")).unwrap();
    for id in [
        "citation-styles",
        "repeated",
        "repeated-2",
        "repeated-3",
        "section",
    ] {
        assert_eq!(html.matches(&format!("id=\"{id}\"")).count(), 1);
    }
    assert!(root.join("web/dev/manual.pdf").is_file());
    for face in ["Regular", "Bold"] {
        let font = format!("fonts/LibertinusSerif-{face}.otf");
        assert_eq!(
            fs::read(root.join("web/_tapa").join(&font)).unwrap(),
            fs::read(root.join("package").join(&font)).unwrap()
        );
    }
}
