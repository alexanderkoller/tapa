mod compiler;
mod examples;
mod report;
mod serve;
mod svg;
mod versions;
mod watch;
use anyhow::{Context, Result, anyhow};
use clap::Parser;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use typst_bundle::Bundle;
use typst_layout::PagedDocument;
use versions::Publication;

#[derive(Parser)]
#[command(
    about = "Build a website and PDF from one Typst manual",
    version = env!("TYPDOC_VERSION"),
    disable_help_subcommand = true
)]
enum Command {
    /// Publish development docs or a versioned release.
    Build {
        /// Publish VERSION, or read the package version from typst.toml.
        #[arg(long, value_name="VERSION", num_args=0..=1)]
        release: Option<Option<String>>,
        #[command(flatten)]
        options: BuildOptions,
    },
    /// Preview the website and PDF locally and refresh both on edits.
    Watch {
        #[arg(long, default_value_t = 8798)]
        port: u16,
        #[command(flatten)]
        options: BuildOptions,
    },
}

#[derive(clap::Args)]
struct BuildOptions {
    /// Include processing details and all Typst warnings.
    #[arg(short, long)]
    verbose: bool,
    /// Typst source (defaults to manual.typ or <package-name>.typ).
    manual: Option<PathBuf>,
    /// Publication directory. Watch only reads existing releases here.
    #[arg(short, long, default_value = "web")]
    out: PathBuf,
    /// Omit the live editor and its bundled dependencies for this edition.
    #[arg(long = "no-playground", id = "no_playground", action = clap::ArgAction::SetFalse)]
    playground: bool,
    // Preserve existing build scripts that explicitly enabled the editor.
    #[arg(long = "playground", hide = true, conflicts_with = "no_playground")]
    legacy_playground: bool,
    /// Embed illustrations directly in HTML so they work without JavaScript.
    #[arg(long)]
    inline: bool,
}

fn gzip(data: &[u8]) -> Result<Vec<u8>> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    encoder.write_all(data)?;
    Ok(encoder.finish()?)
}

impl BuildOptions {
    fn source(&self) -> Result<PathBuf> {
        if let Some(path) = &self.manual {
            return Ok(path.clone());
        }
        let manual = PathBuf::from("manual.typ");
        if manual.is_file() {
            return Ok(manual);
        }
        if Path::new("typst.toml").is_file() {
            let manifest = fs::read_to_string("typst.toml")?.parse::<toml::Table>()?;
            if let Some(name) = manifest
                .get("package")
                .and_then(|p| p.get("name"))
                .and_then(|n| n.as_str())
            {
                let package = PathBuf::from(format!("{name}.typ"));
                if package.is_file() {
                    return Ok(package);
                }
            }
        }
        anyhow::bail!("No manual found. Create manual.typ or pass the Typst file as an argument.")
    }
}

fn main() -> Result<()> {
    match Command::parse() {
        Command::Watch { port, options } => watch::run(options.source()?, options, port),
        Command::Build { options, release } => {
            let start = std::time::Instant::now();
            let source = options.source()?;
            let publication = Publication::build(&source, &options.out, release)?;
            Project::new(source, options.verbose)?
                .build(&options, &publication)?
                .success(start.elapsed(), false);
            println!(
                "Site and PDF written to {}",
                publication.edition_dir(&options.out).display()
            );
            Ok(())
        }
    }
}

struct Project {
    entry: String,
    folder: PathBuf,
    compiler: compiler::Compiler,
    examples: compiler::Compiler,
    cache: examples::Cache,
}

impl Project {
    fn new(site: PathBuf, verbose: bool) -> Result<Self> {
        let root = std::env::current_dir()?;
        let site = site
            .canonicalize()
            .with_context(|| format!("opening {}", site.display()))?;
        let entry = site
            .strip_prefix(&root)
            .context("entry must be within current directory")?
            .to_str()
            .context("non-UTF8 path")?
            .to_owned();
        let folder = site.parent().unwrap().to_path_buf();
        Ok(Self {
            entry,
            compiler: compiler::Compiler::new(
                &root,
                &[typst::Feature::Html, typst::Feature::Bundle],
                verbose,
            )?,
            cache: Default::default(),
            examples: compiler::Compiler::new(&folder, &[], verbose)?,
            folder,
        })
    }

    fn build(&mut self, args: &BuildOptions, publication: &Publication) -> Result<report::Build> {
        let compiler = &mut self.compiler;
        compiler.reset();
        compiler.inputs(Default::default(), publication.edition(), args.playground);
        self.examples.reset();
        report::stage("Building the documentation");
        let bundle: Bundle = compiler
            .compile(&self.entry)
            .context("building the website (use #show: manual after importing typdoc)")?;
        let files =
            typst_bundle::export(&bundle, &Default::default()).map_err(|e| anyhow!("{e:?}"))?;
        let stage = publication.stage()?;
        let out = publication.edition_dir(stage.path());
        fs::create_dir_all(&out)?;
        let mut pages = 0;
        for (path, bytes) in files {
            let file = out.join(path.get_without_slash());
            fs::create_dir_all(file.parent().unwrap())?;
            // Let the staging filesystem decide which names alias one another.
            // Never truncate an earlier bundle entry, even on a case-folding volume.
            let mut output = match fs::File::create_new(&file) {
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let existing = file.canonicalize()?;
                    let root = out.canonicalize()?;
                    anyhow::bail!(
                        "output path collision: {} and {} resolve to the same file on this filesystem",
                        path.get_without_slash(),
                        existing.strip_prefix(root).unwrap_or(&existing).display()
                    );
                }
                result => result.with_context(|| format!("creating {}", file.display()))?,
            };
            output.write_all(bytes.as_slice())?;
            if file.extension().is_some_and(|e| e == "html") {
                pages += 1;
            }
        }
        let previews = if out.join("examples.json").exists() {
            self.cache.verify(
                &mut self.examples,
                &self.folder,
                &out,
                args.playground.then_some(publication.previous().as_path()),
            )?
        } else {
            Default::default()
        };
        {
            report::stage("Creating the PDF");
            compiler.inputs(previews.pdf, publication.edition(), args.playground);
            let doc: PagedDocument = compiler.compile(&self.entry)?;
            let bytes = typst_pdf::pdf(&doc, &Default::default()).map_err(|e| anyhow!("{e:?}"))?;
            fs::write(out.join("manual.pdf"), bytes)?;
        }
        report::stage("Preparing illustrations");
        svg::optimize(&out, args.inline, &previews.html, args.verbose)?;
        publication.commit(stage)?;
        self.cache.editor = previews.editor;
        Ok(report::Build {
            pages,
            examples: previews.count,
        })
    }
}
