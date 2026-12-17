use flate2::read::GzDecoder;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn build(entry: &Path, out: &Path, errors: &[&str]) {
    let result = Command::new(env!("CARGO_BIN_EXE_typdoc"))
        .arg("build")
        .arg(entry)
        .arg("--out")
        .arg(out)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert_eq!(result.status.success(), errors.is_empty(), "{stderr}");
    assert!(!stderr.contains("panicked at"), "{stderr}");
    for message in errors {
        assert!(stderr.contains(message), "expected {message:?} in {stderr}");
    }
}

fn archive(path: &Path) -> Value {
    serde_json::from_reader(GzDecoder::new(fs::File::open(path).unwrap())).unwrap()
}

#[test]
fn editable_sources_listings_and_color_swatches_agree() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path();
    build(Path::new("tests/fixtures/manual.typ"), out, &[]);
    let examples: Value =
        serde_json::from_slice(&fs::read(out.join("examples.json")).unwrap()).unwrap();
    let main = "#import \"paint.typ\": paint\n#paint()";
    assert_eq!(
        examples,
        json!([
            {"main":main,"files":{"color.txt":"#cc2244"},"display":null,"focus":[[2,2]],"preview":true},
            {"main":main,"files":{"color.txt":"#2244cc"},"display":"color.txt","focus":[[2,2]],"preview":true},
            {"main":"#let hidden = 17\n#hidden + 1","files":{},"display":null,"focus":[[2,2]],"preview":false}
        ])
    );
    let sources = archive(&out.join("runtime/sources.json.gz"));
    assert_eq!(
        sources["files"],
        json!({"/paint.typ":include_str!("fixtures/paint.typ")})
    );
    let html = fs::read_to_string(out.join("index.html")).unwrap();
    let body = html
        .split_once("<main ")
        .unwrap()
        .1
        .split_once("</main>")
        .unwrap()
        .0;
    let fragment = format!("<main {body}</main>");
    let doc = roxmltree::Document::parse(&fragment).unwrap();
    assert!(!body.contains("Palette reference"));
    assert!(!body.contains("data-typdoc-preview"));
    let data = archive(&out.join("index.figures.json.gz"));
    let figures = data["figures"].as_array().unwrap();
    assert_eq!(figures.len(), 4);
    let blocks: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_attribute("data-example"))
        .collect();
    assert_eq!(blocks.len(), 3);
    for (i, block) in blocks.iter().enumerate() {
        assert_eq!(block.attribute("data-example").unwrap(), i.to_string());
        let code = block
            .descendants()
            .find(|n| n.has_tag_name("code"))
            .unwrap();
        let text: String = code
            .descendants()
            .filter(|n| n.is_text())
            .filter_map(|n| n.text())
            .collect();
        assert_eq!(text, ["#paint()", "#2244cc", "#hidden + 1"][i]);
        let slots: Vec<_> = block
            .descendants()
            .filter(|n| n.has_tag_name("svg"))
            .collect();
        if i == 2 {
            assert!(slots.is_empty());
            continue;
        }
        assert_eq!(slots.len(), 2);
        for (j, slot) in slots.iter().enumerate() {
            let width = [440, 240][j];
            assert_eq!(
                slot.parent().unwrap().attribute("class").unwrap(),
                ["preview-wide", "preview-narrow"][j]
            );
            assert_eq!(slot.attribute("width").unwrap(), format!("{width}pt"));
            let index = slot
                .attribute("data-illustration")
                .unwrap()
                .parse::<usize>()
                .unwrap();
            let svg = format!(
                r#"<svg xmlns:xlink="http://www.w3.org/1999/xlink"><defs>{}</defs>{}</svg>"#,
                data["symbols"].as_str().unwrap(),
                figures[index].as_str().unwrap()
            );
            let image = roxmltree::Document::parse(&svg).unwrap();
            let color = ["#cc2244", "#2244cc"][i];
            let rect = image
                .descendants()
                .find(|n| n.attribute("fill") == Some(color))
                .expect(color);
            assert_eq!(
                rect.attribute("d").unwrap().trim(),
                format!("M 0 0v 20h {}v -20Z", (width - 8) / 2)
            );
            let letters: Vec<_> = image
                .descendants()
                .filter(|n| n.has_tag_name("use"))
                .collect();
            assert_eq!(letters.len(), "Sample".len());
            for letter in letters {
                let id = letter
                    .attribute(("http://www.w3.org/1999/xlink", "href"))
                    .unwrap()
                    .strip_prefix('#')
                    .unwrap();
                assert_eq!(
                    image
                        .descendants()
                        .filter(|n| n.has_tag_name("symbol") && n.attribute("id") == Some(id))
                        .count(),
                    1,
                    "{id}"
                );
            }
        }
    }
}

#[test]
fn failed_late_stages_leave_the_previous_publication_intact() {
    // Stay inside the project so the temporary manual can import /package.
    let project = tempfile::tempdir_in(".").unwrap();
    let entry = project.path().join("manual.typ");
    let out = project.path().join("site");
    let write = |body: &str| {
        fs::write(
            &entry,
            format!(
                r#"#import "/package/lib.typ": manual, example
#show: manual.with(library: none)
#example("First", preview: true)
{body}"#
            ),
        )
        .unwrap()
    };
    write("Original");
    build(&entry, &out, &[]);
    let snapshot = || {
        [
            "index.html",
            "dev/index.html",
            "manual.pdf",
            "examples.json",
            "index.figures.json.gz",
            "_typdoc/versions.json",
            "runtime/sources.json.gz",
        ]
        .map(|file| fs::read(out.join(file)).unwrap())
    };
    let original = snapshot();
    for (source, messages) in [
        (
            r##"#example("#missingfunc()")"##,
            &["Example 2 failed", "missingfunc"][..],
        ),
        (
            r##"#example("#layout(s => assert(s.width > 300pt, message: \"mobile failure\"))", preview: true)"##,
            &["Example 2 failed", "mobile failure"],
        ),
        (
            r#"#example("Test", files: ("__typdoc_render.typ": "x"))"#,
            &["reserved path __typdoc_render.typ"],
        ),
        (
            r#"#context if target() == "paged" { panic("print failure") }"#,
            &["print failure"],
        ),
    ] {
        write(source);
        build(&entry, &out, messages);
        assert!(snapshot() == original, "publication changed after {source}");
    }
    write("Repaired");
    build(&entry, &out, &[]);
    let page = fs::read_to_string(out.join("index.html")).unwrap();
    assert!(page.contains("Repaired") && !page.contains("Original"));
}

#[test]
fn case_only_symbols_never_overwrite_each_other() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    // Test the staging volume itself rather than guessing from the OS.
    fs::write(dir.join("probe"), "").unwrap();
    let out = dir.join("site");
    let source = Path::new("tests/fixtures/case-sensitive.typ");
    if dir.join("PROBE").exists() {
        build(Path::new("tests/fixtures/links.typ"), &out, &[]);
        let snapshot = || {
            [
                "index.html",
                "dev/index.html",
                "manual.pdf",
                "_typdoc/versions.json",
                "api/café/index.html",
            ]
            .map(|file| fs::read(out.join(file)).unwrap())
        };
        let original = snapshot();
        build(
            source,
            &out,
            &[
                "output path collision",
                "api/tile/index.html",
                "api/Tile/index.html",
            ],
        );
        assert!(
            snapshot() == original,
            "collision changed the published site"
        );
    } else {
        build(source, &out, &[]);
        for (name, description) in [("tile", "small"), ("Tile", "large")] {
            let html = fs::read_to_string(out.join(format!("api/{name}/index.html"))).unwrap();
            assert!(html.contains(&format!("Draw a {description} tile.")));
        }
    }
}
