use anyhow::{Result, anyhow};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::Mutex,
};
use typst::{
    Feature, Library, LibraryExt, World, WorldExt,
    diag::FileResult,
    foundations::{Bytes, Datetime, Dict, Duration, Output, Value},
    syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot},
    text::{Font, FontBook},
    utils::LazyHash,
};
use typst_kit::{
    datetime::Time,
    downloader::SystemDownloader,
    files::{FileStore, FsRoot, SystemFiles},
    fonts::{self, FontStore},
    packages::SystemPackages,
};

pub fn id(path: &str) -> Result<FileId> {
    Ok(RootedPath::new(VirtualRoot::Project, VirtualPath::new(path)?).intern())
}

#[derive(Default)]
pub struct Reads {
    pub files: HashSet<FileId>,
    pub warnings: Vec<String>,
    pub uses_today: bool,
}

pub struct Compiler {
    pub reads: Option<Mutex<Reads>>,
    library: LazyHash<Library>,
    fonts: FontStore,
    time: Time,
    pub files: FileStore<SystemFiles>,
    pub overlay: HashMap<FileId, Source>,
    entry: FileId,
    pub verbose: bool,
}

impl Compiler {
    pub fn new(root: &Path, features: &[Feature], verbose: bool) -> Result<Self> {
        let mut fonts = FontStore::new();
        fonts.extend(fonts::embedded());
        fonts.extend(fonts::system());
        let packages = SystemPackages::new(SystemDownloader::new("typdoc/0.1"));
        Ok(Self {
            reads: None,
            library: LazyHash::new(
                Library::builder()
                    .with_features(features.iter().copied().collect())
                    .build(),
            ),
            fonts,
            verbose,
            time: Time::system(),
            files: FileStore::new(SystemFiles::new(
                FsRoot::new(root.canonicalize()?),
                packages,
            )),
            overlay: HashMap::new(),
            entry: id("main.typ")?,
        })
    }

    pub fn reset(&mut self) {
        self.reads = None;
        self.files.reset();
        self.overlay.clear();
        self.time.reset();
    }

    pub fn dependencies(&mut self) -> Vec<std::path::PathBuf> {
        let (loader, ids) = self.files.dependencies();
        ids.filter_map(|id| loader.resolve(id).ok()).collect()
    }

    pub fn inputs(&mut self, previews: Dict, edition: Option<&str>, playground: bool) {
        let mut inputs = Dict::new();
        if let Some(name) = edition {
            inputs.insert("edition".into(), Value::Str(name.into()));
            inputs.insert("typdoc-versioned".into(), Value::Bool(true));
            if name != "dev" {
                inputs.insert("version".into(), Value::Str(name.into()));
            }
        }
        inputs.insert("typdoc-playground".into(), Value::Bool(playground));
        if !previews.is_empty() {
            inputs.insert("typdoc-previews".into(), Value::Dict(previews));
        }
        self.library = LazyHash::new(
            Library::builder()
                .with_features([Feature::Html, Feature::Bundle].into_iter().collect())
                .with_inputs(inputs)
                .build(),
        );
    }

    pub fn compile<T: Output>(&mut self, entry: &str) -> Result<T> {
        self.entry = id(entry)?;
        let result = typst::compile::<T>(self);
        for warning in result.warnings {
            if let Some(reads) = &mut self.reads {
                reads
                    .get_mut()
                    .unwrap()
                    .warnings
                    .push(warning.message.to_string());
            }
            crate::report::warning(&warning.message, self.verbose);
        }
        result.output.map_err(|errors| {
            anyhow!(
                "{}",
                errors
                    .iter()
                    .map(|e| {
                        let at = e
                            .span
                            .id()
                            .and_then(|i| {
                                let s = self.source(i).ok()?;
                                let line = s.lines().byte_to_line(self.range(e.span)?.start)?;
                                Some(format!("{i:?}:{}", line + 1))
                            })
                            .unwrap_or_else(|| entry.into());
                        format!(
                            "{at}: {} {}",
                            e.message,
                            e.hints
                                .iter()
                                .map(|h| h.v.as_str())
                                .collect::<Vec<_>>()
                                .join(" ")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        })
    }
}

impl World for Compiler {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        self.fonts.book()
    }
    fn font(&self, i: usize) -> Option<Font> {
        self.fonts.font(i)
    }
    fn main(&self) -> FileId {
        self.entry
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if let Some(s) = self.overlay.get(&id) {
            return Ok(s.clone());
        }
        if let Some(reads) = &self.reads {
            reads.lock().unwrap().files.insert(id);
        }
        self.files.source(id)
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if let Some(s) = self.overlay.get(&id) {
            return Ok(Bytes::from_string(s.text().to_owned()));
        }
        if let Some(reads) = &self.reads {
            reads.lock().unwrap().files.insert(id);
        }
        self.files.file(id)
    }
    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        if let Some(reads) = &self.reads {
            reads.lock().unwrap().uses_today = true;
        }
        self.time.today(offset)
    }
}
