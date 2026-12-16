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
#[command(about = "Compile a Typst documentation bundle and verify its examples")]
struct Args {
    #[command(subcommand)]
    command: Option<Command>,
    /// Bundle entry point relative to the project root (current directory).
    site: Option<PathBuf>,
    /// Serve the output on localhost. Omit the site to preview an existing build.
    #[arg(long)]
    serve: Option<u16>,
    #[command(flatten)]
    options: BuildOptions,
}

#[derive(clap::Subcommand)]
enum Command {
    /// Publish development docs or a versioned release.
    Build {
        #[arg(default_value = "site.typ")]
        site: PathBuf,
        /// Publish VERSION, or read the package version from typst.toml.
        #[arg(long, value_name="VERSION", num_args=0..=1)]
        release: Option<Option<String>>,
        /// Serve the published site on localhost.
        #[arg(long)]
        serve: Option<u16>,
        #[command(flatten)]
        options: BuildOptions,
    },
    /// Build and serve a site, then rebuild and reload when its inputs change.
    Watch {
        #[arg(default_value = "site.typ")]
        site: PathBuf,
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
    /// Compile this Typst file into manual.pdf.
    #[arg(long)]
    pdf: Option<String>,
    /// Site directory (docs for build/watch, dist for a standalone export).
    #[arg(short, long)]
    out: Option<PathBuf>,
    /// Let readers edit and run examples in the browser.
    #[arg(long)]
    playground: bool,
    /// Embed illustrations directly in HTML so they work without JavaScript.
    #[arg(long)]
    inline: bool,
}

fn gzip(data: &[u8]) -> Result<Vec<u8>> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    encoder.write_all(data)?;
    Ok(encoder.finish()?)
}

fn main() -> Result<()> {
    let args = Args::parse();
    let (site, options, port, release, versioned) = match args.command {
        Some(Command::Watch {
            site,
            port,
            options,
        }) => return watch::run(site, options, port),
        Some(Command::Build {
            site,
            release,
            serve,
            options,
        }) => (Some(site), options, serve, release, true),
        None => (args.site, args.options, args.serve, None, false),
    };
    let default =
        if versioned || (site.is_none() && Path::new("docs/_typdoc/versions.json").is_file()) {
            "docs"
        } else {
            "dist"
        };
    let out = options.out.clone().unwrap_or_else(|| default.into());
    if let Some(site) = site {
        let start = std::time::Instant::now();
        let publication = if versioned {
            Publication::build(&site, &out, release)?
        } else {
            Publication::standalone(&out)
        };
        Project::new(site, options.verbose)?
            .build(&options, &publication)?
            .success(start.elapsed(), false);
        println!(
            "Site written to {}",
            publication.edition_dir(&out).display()
        );
    } else if port.is_none() {
        anyhow::bail!("provide a site or use typdoc build, watch or --serve PORT");
    }
    if let Some(port) = port {
        serve::serve(&out, port)?;
    }
    Ok(())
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
        let bundle: Bundle = compiler.compile(&self.entry)?;
        let files =
            typst_bundle::export(&bundle, &Default::default()).map_err(|e| anyhow!("{e:?}"))?;
        let stage = publication.stage()?;
        let out = publication.edition_dir(stage.path());
        fs::create_dir_all(&out)?;
        let mut pages = 0;
        for (path, bytes) in files {
            let file = out.join(path.get_without_slash());
            fs::create_dir_all(file.parent().unwrap())?;
            fs::write(&file, bytes.as_slice())?;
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
        if let Some(pdf) = &args.pdf {
            report::stage("Creating the PDF");
            compiler.inputs(previews.pdf, publication.edition(), args.playground);
            let doc: PagedDocument = compiler.compile(pdf)?;
            let bytes = typst_pdf::pdf(&doc, &Default::default()).map_err(|e| anyhow!("{e:?}"))?;
            fs::write(out.join("manual.pdf"), bytes)?;
        }
        report::stage("Preparing illustrations");
        svg::optimize(&out, args.inline, &previews.html, args.verbose)?;
        publication.commit(stage, previews.editor.is_some())?;
        self.cache.editor = previews.editor;
        Ok(report::Build {
            pages,
            examples: previews.count,
            pdf: args.pdf.is_some(),
        })
    }
}
