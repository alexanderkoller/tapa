use crate::compiler::{Compiler, id};
use crate::watch::{Stamp, stamp};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use typst::syntax::{Source, VirtualRoot};
use typst::{foundations::Bytes, syntax::FileId};
use typst_layout::PagedDocument;

const DESKTOP: u16 = 440;
const MOBILE: u16 = 240;

static RUNTIME: include_dir::Dir = include_dir::include_dir!("$CARGO_MANIFEST_DIR/runtime");

#[derive(Default)]
pub struct Previews {
    pub count: usize,
    pub editor: Option<Editor>,
    pub html: BTreeMap<usize, String>,
    pub pdf: typst::foundations::Dict,
}

type Inputs = HashMap<FileId, Bytes>;

#[derive(Default)]
pub struct Cache {
    renders: HashMap<String, Arc<Render>>,
    pub editor: Option<Editor>,
}

#[derive(Default)]
struct Render {
    inputs: Inputs,
    html: String,
    pdf: Option<Bytes>,
    warnings: Vec<String>,
    uses_today: bool,
}

impl Cache {
    pub fn editor_paths(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.editor.iter().flat_map(|e| e.metadata.keys().cloned())
    }

    pub fn verify(
        &mut self,
        world: &mut Compiler,
        root: &Path,
        out: &Path,
        previous: Option<&Path>,
    ) -> Result<Previews> {
        let mut previews = Previews::default();
        let mut examples: Vec<Value> =
            serde_json::from_slice(&fs::read(out.join("examples.json"))?)?;
        // Look up by program, not position. A page reorder changes the HTML
        // slots but leaves both rendered sizes and the PDF image reusable.
        let mut next = HashMap::new();
        let mut keys = Vec::new();
        for example in &examples {
            let key = serde_json::to_string(&(
                &example["main"],
                &example["files"],
                example["preview"].is_string(),
            ))?;
            if let Some(render) = self.renders.get(&key)
                && !render.uses_today
                && render
                    .inputs
                    .iter()
                    .all(|(&id, data)| world.files.file(id).as_ref().ok() == Some(data))
            {
                next.insert(key.clone(), Arc::clone(render));
            }
            keys.push(key);
        }
        let total = keys
            .iter()
            .filter(|k| !next.contains_key(*k))
            .collect::<HashSet<_>>()
            .len();
        let mut checked = 0;
        let mut inputs = Inputs::new();
        for (n, (example, key)) in examples.iter_mut().zip(keys).enumerate() {
            let preview = example["preview"].take();
            example["preview"] = Value::Bool(preview.is_string());
            let render = if let Some(hit) = next.get(&key) {
                for warning in &hit.warnings {
                    crate::report::warning(warning, world.verbose);
                }
                hit
            } else {
                checked += 1;
                crate::report::checking(checked, total);
                let render = verify_one(world, example, n)?;
                next.entry(key).or_insert(Arc::new(render))
            };
            inputs.extend(render.inputs.iter().map(|(&id, data)| (id, data.clone())));
            if let (Some(key), Some(pdf)) = (preview.as_str(), &render.pdf) {
                previews.html.insert(n, render.html.clone());
                previews
                    .pdf
                    .insert(key.into(), typst::foundations::Value::Bytes(pdf.clone()));
            }
        }
        self.renders = next;
        fs::write(
            out.join("examples.json"),
            serde_json::to_vec_pretty(&examples)?,
        )?;
        previews.count = examples.len();
        if let Some(previous) = previous
            && !examples.is_empty()
        {
            previews.editor = Some(package(
                world,
                out,
                root,
                inputs,
                previous,
                self.editor.as_ref(),
            )?);
        }
        Ok(previews)
    }
}

fn verify_one(world: &mut Compiler, example: &Value, n: usize) -> Result<Render> {
    let mut result = Render::default();
    world.reads = Some(Default::default());
    world.overlay.clear();
    let main = id("main.typ")?;
    world.overlay.insert(
        main,
        Source::new(
            main,
            example["main"]
                .as_str()
                .context("missing main source")?
                .into(),
        ),
    );
    let render = id("__typdoc_render.typ")?;
    for (path, text) in example["files"].as_object().context("missing files")? {
        let file = id(path)?;
        ensure!(
            file != render && !world.overlay.contains_key(&file),
            "duplicate or reserved path {path}"
        );
        world.overlay.insert(
            file,
            Source::new(file, text.as_str().context("expected text file")?.into()),
        );
    }
    for (width, class) in [(DESKTOP, "wide"), (MOBILE, "narrow")] {
        let code = format!(
            "#set page(width: {width}pt, height: auto, margin: 4pt)\n#set text(size: 12pt)\n#include \"main.typ\""
        );
        world.overlay.insert(render, Source::new(render, code));
        let doc = world
            .compile::<PagedDocument>("__typdoc_render.typ")
            .with_context(|| format!("Example {} failed to compile", n + 1))?;
        if example["preview"] == true {
            let svg = typst_svg::svg_merged(&doc, &Default::default(), typst::layout::Abs::pt(6.));
            result
                .html
                .push_str(&format!(r#"<div class="preview-{class}">{svg}</div>"#));
            if width == DESKTOP {
                result.pdf = Some(Bytes::from_string(svg));
            }
        }
    }
    let reads = world.reads.take().unwrap().into_inner().unwrap();
    result.warnings = reads.warnings;
    result.uses_today = reads.uses_today;
    for id in reads.files {
        result.inputs.insert(id, world.files.file(id)?);
    }
    Ok(result)
}

// Only publish the editor snapshot after the entire staged site succeeds.
pub struct Editor {
    inputs: Inputs,
    metadata: BTreeMap<PathBuf, Stamp>,
    bundle: Vec<PathBuf>,
}

// A new site is staged beside the live one. Link immutable files into it,
// falling back to copies on filesystems without hard links.
fn reuse_files(previous: &Path, out: &Path, files: &[PathBuf]) -> Result<bool> {
    for (i, file) in files.iter().enumerate() {
        let source = previous.join(file);
        let target = out.join(file);
        fs::create_dir_all(target.parent().unwrap())?;
        if !source.symlink_metadata().is_ok_and(|m| m.is_file()) {
            // Never overwrite a partially linked bundle in the live site.
            for linked in &files[..i] {
                fs::remove_file(out.join(linked))?;
            }
            return Ok(false);
        }
        if fs::hard_link(&source, &target).is_err() {
            fs::copy(source, target)?;
        }
    }
    Ok(true)
}

fn runtime_files(dir: &include_dir::Dir, paths: &mut Vec<PathBuf>) {
    paths.extend(dir.files().map(|file| file.path().to_owned()));
    for sub in dir.dirs() {
        runtime_files(sub, paths);
    }
}

/// Install the shared browser compiler independently of the edition's sources.
pub fn install_runtime(root: &Path, previous: Option<&Path>) -> Result<()> {
    let runtime = root.join("runtime");
    fs::create_dir_all(&runtime)?;
    if let Some(previous) = previous {
        let mut files = vec![];
        runtime_files(&RUNTIME, &mut files);
        if reuse_files(&previous.join("runtime"), &runtime, &files)? {
            return Ok(());
        }
    }
    RUNTIME.extract(&runtime)?;
    Ok(())
}

fn package(
    world: &mut Compiler,
    out: &Path,
    root: &Path,
    inputs: Inputs,
    previous: &Path,
    old: Option<&Editor>,
) -> Result<Editor> {
    let runtime = out.join("runtime");
    let previous = previous.join("runtime");
    ensure!(!runtime.exists(), "runtime/ is reserved for the playground");
    fs::create_dir(&runtime)?;
    let mut editor = Editor {
        inputs,
        metadata: Default::default(),
        bundle: vec![],
    };
    let bundle = old.filter(|old| {
        old.inputs == editor.inputs
            && old
                .metadata
                .iter()
                .all(|(path, before)| stamp(path) == *before)
    });
    if let Some(old) = bundle
        && reuse_files(&previous, &runtime, &old.bundle)?
    {
        editor.metadata = old.metadata.clone();
        editor.bundle = old.bundle.clone();
    }
    if editor.bundle.is_empty() {
        crate::report::stage("Preparing the example editor");

        editor.build_bundle(world, root, &runtime)?;
    }
    Ok(editor)
}

impl Editor {
    // Map each resolved package into the browser compiler's flat filesystem
    // and redirect literal imports to the package entry point.
    fn build_bundle(&mut self, world: &mut Compiler, root: &Path, runtime: &Path) -> Result<()> {
        let (loader, _) = world.files.dependencies();
        let license = root.join("LICENSE");
        self.metadata.insert(license.clone(), stamp(&license));
        let mut imports = BTreeMap::new();
        let mut notices = BTreeMap::new();
        if let Ok(license) = fs::read_to_string(license) {
            notices.insert("Project".to_owned(), license);
        }
        for &file in self.inputs.keys() {
            if let VirtualRoot::Package(spec) = file.root() {
                let key = spec.to_string();
                if imports.contains_key(&key) {
                    continue;
                }
                let folder = loader.root(file)?;
                let manifest_path = folder.path().join("typst.toml");
                self.metadata
                    .insert(manifest_path.clone(), stamp(&manifest_path));
                let manifest = fs::read_to_string(manifest_path)?.parse::<toml::Table>()?;
                let entry = manifest["package"]["entrypoint"]
                    .as_str()
                    .context("missing entrypoint")?;
                for item in fs::read_dir(folder.path())? {
                    let path = item?.path();
                    if path.is_file()
                        && path
                            .file_name()
                            .unwrap()
                            .to_string_lossy()
                            .starts_with("LICENSE")
                    {
                        self.metadata.insert(path.clone(), stamp(&path));
                        notices.insert(
                            format!("{key} {}", path.file_name().unwrap().to_string_lossy()),
                            fs::read_to_string(path)?,
                        );
                    }
                }
                imports.insert(
                    key.clone(),
                    format!("/packages/{}/{entry}", &key[1..].replace(':', "/")),
                );
            }
        }
        let mut files = BTreeMap::new();
        for (&file, data) in &self.inputs {
            let path = file.vpath().get_without_slash();
            let target = match file.root() {
                VirtualRoot::Project => format!("/{path}"),
                VirtualRoot::Package(spec) => format!(
                    "/packages/{}/{path}",
                    spec.to_string()[1..].replace(':', "/")
                ),
            };

            if path.ends_with(".typ") {
                let mut source = std::str::from_utf8(data.as_slice())?.to_owned();
                for (spec, entry) in &imports {
                    source = source.replace(&format!("\"{spec}\""), &format!("\"{entry}\""));
                }
                files.insert(target, Some(source));
            } else {
                let asset = Path::new("assets").join(&target[1..]);
                let binary = runtime.join(&asset);
                self.bundle.push(asset);
                fs::create_dir_all(binary.parent().unwrap())?;
                fs::write(binary, data.as_slice())?;
                files.insert(target, None);
            }
        }
        if world.verbose {
            crate::report::detail(format_args!(
                "Bundled files: {} · imported packages: {}",
                files.len(),
                imports.len()
            ));
        }
        let data = json!({"files":files,"imports":imports,"licenses":notices});
        fs::write(
            runtime.join("sources.json.gz"),
            crate::gzip(&serde_json::to_vec(&data)?)?,
        )?;
        self.bundle.push("sources.json.gz".into());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_bundle_does_not_leave_live_files_linked() -> Result<()> {
        let previous = tempfile::tempdir()?;
        let next = tempfile::tempdir()?;
        fs::create_dir(previous.path().join("assets"))?;
        let files = [PathBuf::from("assets/logo.png"), "sources.json.gz".into()];
        let original = previous.path().join(&files[0]);
        fs::write(&original, b"old")?;
        assert!(!reuse_files(previous.path(), next.path(), &files)?);
        let staged = next.path().join(&files[0]);
        assert!(!staged.exists());
        fs::write(staged, b"new")?;
        assert_eq!(fs::read(original)?, b"old");
        Ok(())
    }

    #[test]
    fn reordering_examples_reuses_renders_but_reassigns_slots() -> Result<()> {
        let root = tempfile::tempdir()?;
        let out = root.path();
        let mut world = Compiler::new(out, &[], false)?;
        let mut cache = Cache::default();
        let example = |color: &str| {
            json!({
                "main": r#"#square(fill: rgb(read("color.txt")))"#,
                "files": {"color.txt":color},
                "preview":color,
            })
        };
        let red = example("#cc2244");
        let blue = example("#2244cc");
        let manifest = out.join("examples.json");
        fs::write(&manifest, serde_json::to_vec(&[&red, &blue])?)?;
        let first = cache.verify(&mut world, out, out, None)?;
        assert_ne!(first.html[&0], first.html[&1]);
        let old = cache.renders.clone();

        world.reset();
        fs::write(&manifest, serde_json::to_vec(&[&blue, &red, &blue])?)?;
        let second = cache.verify(&mut world, out, out, None)?;
        assert_eq!(second.html[&0], first.html[&1]);
        assert_eq!(second.html[&1], first.html[&0]);
        assert_eq!(second.html[&2], first.html[&1]);
        assert_eq!(second.pdf, first.pdf);
        assert_eq!(cache.renders.len(), 2);
        for (key, render) in old {
            assert!(Arc::ptr_eq(&render, &cache.renders[&key]));
        }
        Ok(())
    }
}
