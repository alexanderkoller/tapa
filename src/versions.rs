//! Assemble a new publication beside the live one. Only the requested
//! edition is compiled. Existing editions are read-only inputs.
use anyhow::{Context, Result, ensure};
use quick_xml::{Reader, events::Event};
use semver::Version;
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const EDITION: &str = "typdoc edition v1\n";
const ARCHIVE: &str = "typdoc editions v1\n";

pub struct Publication {
    output: PathBuf,
    edition: String,
    // Watch reads the published archive but serves its own temporary tree.
    archive: PathBuf,
}

fn release_name(site: &Path, requested: Option<String>) -> Result<String> {
    let site = site
        .canonicalize()
        .with_context(|| format!("opening {}", site.display()))?;
    let dir = site.parent().context("missing site directory")?;
    let root = std::env::current_dir()?;
    let manifest = dir
        .ancestors()
        .take_while(|d| d.starts_with(&root))
        .map(|dir| dir.join("typst.toml"))
        .find(|p| p.is_file());
    let mut name = requested;
    if let Some(path) = manifest {
        let data = fs::read_to_string(&path)?.parse::<toml::Table>()?;
        let version = data
            .get("package")
            .and_then(|p| p.get("version"))
            .and_then(|v| v.as_str())
            .with_context(|| format!("missing package.version in {}", path.display()))?;
        if let Some(ref supplied) = name {
            ensure!(
                supplied == version,
                "release {supplied} does not match package version {version} in {}",
                path.display()
            );
        }
        name = Some(version.into());
    }
    let name = name.context("no typst.toml found, specify --release VERSION")?;
    Version::parse(&name).context("expected a semantic release version such as 0.8.0")?;
    Ok(name)
}

impl Publication {
    pub fn build(site: &Path, output: &Path, release: Option<Option<String>>) -> Result<Self> {
        let name = match release {
            Some(requested) => release_name(site, requested)?,
            None => "dev".into(),
        };
        Ok(Self {
            edition: name,
            output: output.into(),
            archive: output.into(),
        })
    }
    pub fn preview(output: &Path, archive: &Path) -> Self {
        Self {
            output: output.into(),
            archive: archive.into(),
            edition: "dev".into(),
        }
    }
    pub fn edition(&self) -> &str {
        &self.edition
    }
    pub fn edition_dir(&self, base: &Path) -> PathBuf {
        base.join(&self.edition)
    }
    pub fn previous(&self) -> PathBuf {
        self.edition_dir(&self.output)
    }

    pub fn stage(&self) -> Result<TempDir> {
        let dir = &self.output;
        ensure!(
            !dir.is_symlink()
                && !dir.join(".git").exists()
                && (!dir.exists()
                    || fs::read_dir(dir)?.next().is_none()
                    || fs::read_to_string(dir.join(".typdoc")).is_ok_and(|s| s == ARCHIVE)),
            "{} must be empty or a matching typdoc build directory. Choose a dedicated directory with --out",
            dir.display()
        );
        let parent = dir
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        Ok(tempfile::tempdir_in(parent)?)
    }

    pub fn commit(&self, stage: TempDir) -> Result<()> {
        let root = stage.path();
        self.assemble(root, &self.edition)?;
        fs::write(root.join(".typdoc"), ARCHIVE)?;
        if !self.output.exists() {
            return Ok(fs::rename(root, &self.output)?);
        }
        let backup = root.with_extension("previous");
        fs::rename(&self.output, &backup)?;
        if let Err(e) = fs::rename(root, &self.output) {
            fs::rename(&backup, &self.output)?;
            return Err(e.into());
        }
        fs::remove_dir_all(backup)?;
        Ok(())
    }

    fn retain_editions(&self, root: &Path, name: &str) -> Result<()> {
        if self.archive.join(".typdoc").is_file()
            && fs::read_to_string(self.archive.join(".typdoc"))? == ARCHIVE
        {
            for item in fs::read_dir(&self.archive)? {
                let item = item?;
                let key = item.file_name().to_string_lossy().into_owned();
                if key == name || (key != "dev" && Version::parse(&key).is_err()) {
                    continue;
                }
                ensure!(
                    item.file_type()?.is_dir()
                        && item.path().join("index.html").is_file()
                        && fs::read_to_string(item.path().join(".typdoc"))? == EDITION,
                    "invalid edition {}",
                    item.path().display()
                );
                fs::create_dir(root.join(&key))?;
                copy_tree(&item.path(), &root.join(&key), false)?;
            }
        }
        Ok(())
    }

    fn assemble(&self, root: &Path, name: &str) -> Result<()> {
        let shared = root.join("_typdoc");
        let edition = root.join(name);
        ensure!(
            edition.join("index.html").is_file(),
            "site must generate index.html"
        );
        fs::write(edition.join(".typdoc"), EDITION)?;
        let theme = edition.join("_typdoc");
        if theme.is_dir() {
            fs::rename(theme, &shared)?;
        } else {
            // A plain bundle can provide its own HTML, CSS and JavaScript.
            fs::create_dir(&shared)?;
            let previous = self.archive.join("_typdoc");
            if previous.join("site.js").is_file() && previous.join("versions.json").is_file() {
                for file in ["site.js", "style.css"] {
                    fs::copy(previous.join(file), shared.join(file))?;
                }
                fs::create_dir(shared.join("fonts"))?;
                copy_tree(&previous.join("fonts"), &shared.join("fonts"), false)?;
            }
        }
        self.retain_editions(root, name)?;
        let mut releases = vec![];
        let mut pages = BTreeMap::new();
        let mut playground = false;
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            let key = entry.file_name().to_string_lossy().into_owned();
            if key == "_typdoc" {
                continue;
            }
            if key != "dev" {
                releases.push(Version::parse(&key)?);
            }
            playground |= entry.path().join("runtime/sources.json.gz").is_file();
            let mut routes = vec![];
            let api = entry.path().join("api");
            if api.join("index.html").is_file() {
                routes.push("api/index.html".to_owned());
                for symbol in fs::read_dir(api)? {
                    let symbol = symbol?;
                    if symbol.path().join("index.html").is_file() {
                        routes.push(format!(
                            "api/{}/index.html",
                            symbol.file_name().to_string_lossy()
                        ));
                    }
                }
            }
            routes.sort();
            pages.insert(key, routes);
        }
        if playground {
            let reuse = self.output != self.archive && self.output.is_dir();
            let previous = self.output.join("_typdoc");
            crate::examples::install_runtime(&shared, reuse.then_some(previous.as_path()))?;
        }
        releases.sort_by(|a, b| b.cmp(a));
        let latest = releases
            .iter()
            .find(|v| v.pre.is_empty())
            .or(releases.first())
            .map(ToString::to_string);
        let mut versions: Vec<_> = releases.iter().map(ToString::to_string).collect();
        if pages.contains_key("dev") {
            versions.push("dev".into());
        }
        let manifest = json!({"latest":latest, "versions":versions, "pages":pages});
        fs::write(
            shared.join("versions.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        // GitHub Pages otherwise omits paths starting with an underscore.
        fs::write(root.join(".nojekyll"), "")?;
        let home = if self.output != self.archive {
            "dev"
        } else {
            latest.as_deref().unwrap_or("dev")
        };
        copy_tree(&root.join(home), root, true)?;
        Ok(())
    }
}

// Rewrite only real URL attributes. A listing may itself be teaching readers
// to write <link href="../_typdoc/...">. Keep all other HTML bytes intact.
fn root_html(html: &str) -> Result<String> {
    let mut reader = Reader::from_str(html);
    reader.config_mut().check_end_names = false;
    reader.config_mut().allow_dangling_amp = true;
    let mut output = String::with_capacity(html.len());
    let mut pos = 0;
    loop {
        let tag = match reader.read_event()? {
            Event::Start(tag) | Event::Empty(tag) => tag,
            Event::Eof => break,
            _ => continue,
        };
        for attr in tag.html_attributes() {
            let attr = attr?;
            if !matches!(attr.key.as_ref(), b"href" | b"src") {
                continue;
            }
            let url = std::str::from_utf8(&attr.value)?;
            if url.starts_with("../") && url.trim_start_matches("../").starts_with("_typdoc/") {
                // The slice reader borrows the raw attribute directly from html.
                ensure!(
                    html.as_bytes().as_ptr_range().contains(&url.as_ptr()),
                    "expected borrowed URL"
                );
                let at = url.as_ptr() as usize - html.as_ptr() as usize;
                output.push_str(&html[pos..at]);
                pos = at + "../".len();
            }
        }
    }
    output.push_str(&html[pos..]);
    Ok(output)
}

// Link immutable files whenever possible. Root HTML is one level closer
// to the shared assets. All other relative URLs stay edition-local.
fn copy_tree(from: &Path, to: &Path, home: bool) -> Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        if home && entry.file_name() == ".typdoc" {
            continue;
        }
        let source = entry.path();
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        ensure!(
            !kind.is_symlink(),
            "unexpected symlink in {}",
            source.display()
        );
        ensure!(
            !target.exists(),
            "reserved output path {}",
            target.display()
        );
        if kind.is_dir() {
            fs::create_dir(&target)?;
            copy_tree(&source, &target, home)?;
        } else if home && source.extension().is_some_and(|s| s == "html") {
            let html = fs::read_to_string(&source)?;
            fs::write(target, root_html(&html)?)?;
        } else if fs::hard_link(&source, &target).is_err() {
            fs::copy(source, target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_copy_adjusts_shared_links_but_preserves_listings_and_edition() -> Result<()> {
        let source = tempfile::tempdir()?;
        let home = tempfile::tempdir()?;
        let file = "api/paint/index.html";
        fs::create_dir_all(source.path().join("api/paint"))?;
        let markup = r#"<link href="../../../_typdoc/style.css"><script src="../../../_typdoc/site.js"></script><a href="../../manual.pdf">PDF</a><code>&lt;link href="../../../_typdoc/style.css"></code>"#;
        fs::write(source.path().join(file), markup)?;
        copy_tree(source.path(), home.path(), true)?;
        assert_eq!(
            fs::read_to_string(home.path().join(file))?,
            r#"<link href="../../_typdoc/style.css"><script src="../../_typdoc/site.js"></script><a href="../../manual.pdf">PDF</a><code>&lt;link href="../../../_typdoc/style.css"></code>"#
        );
        assert_eq!(fs::read_to_string(source.path().join(file))?, markup);
        Ok(())
    }
}
