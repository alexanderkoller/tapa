use crate::{BuildOptions, Project, serve};
use anyhow::Result;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
    thread,
    time::{Duration, Instant, SystemTime},
};

#[derive(Default)]
pub struct Status {
    pub revision: u64,
    pub error: Option<String>,
}
pub type Live = Arc<RwLock<Status>>;
pub(crate) type Stamp = Option<(SystemTime, u64)>;

pub(crate) fn stamp(path: &Path) -> Stamp {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

// Observe only compiler inputs. A missing file has a stamp too, so restoring a
// deleted dependency retriggers compilation while output writes never do.
fn changed(inputs: &BTreeMap<PathBuf, Stamp>) -> bool {
    inputs.iter().any(|(path, before)| stamp(path) != *before)
}

pub fn run(site: PathBuf, options: BuildOptions, port: u16) -> Result<()> {
    let server = Arc::new(serve::bind(port)?);
    // Let TempDir clean up the private preview on Ctrl-C.
    #[cfg(unix)]
    {
        use signal_hook::{
            consts::{SIGINT, SIGTERM},
            iterator::Signals,
        };
        let mut signals = Signals::new([SIGINT, SIGTERM])?;
        let server = Arc::clone(&server);
        thread::spawn(move || {
            if signals.forever().next().is_some() {
                server.unblock();
            }
        });
    }
    let addr = server.server_addr().to_ip().unwrap();
    crate::report::watching(&site.display().to_string());
    let mut project = Project::new(site.clone(), options.verbose)?;
    let live = Live::default();
    let status = live.clone();
    let temp = tempfile::Builder::new().prefix("typdoc-watch-").tempdir()?;
    let out = temp.path().join("preview");
    let archive = options.out.clone().unwrap_or_else(|| "docs".into());
    let publication = crate::versions::Publication::preview(&out, &archive);

    thread::spawn(move || {
        let mut inputs = BTreeMap::new();
        loop {
            let start = Instant::now();
            let started_at = SystemTime::now();
            let result = project.build(&options, &publication);
            comemo::evict(4);
            let mut paths = project.compiler.dependencies();
            paths.extend(project.examples.dependencies());
            paths.extend(project.cache.editor_paths());
            paths.push(site.clone());
            paths.push(archive.join("_typdoc/versions.json"));
            if let Some(pdf) = &options.pdf {
                paths.push(pdf.into());
            }
            // Keep the previous dependency list on errors, since an early
            // failure can stop Typst before it has loaded the rest.
            let edited = changed(&inputs)
                || paths.iter().any(|path| {
                    !inputs.contains_key(path)
                        && stamp(path).is_some_and(|(time, _)| time > started_at)
                });
            if result.is_ok() {
                inputs.clear();
            }
            for path in paths {
                inputs.insert(path.clone(), stamp(&path));
            }
            {
                let mut state = status.write().unwrap();
                match result {
                    Ok(build) => {
                        state.revision += 1;
                        state.error = None;
                        build.success(start.elapsed(), state.revision > 1);
                        if state.revision == 1 {
                            // Make the new revision visible to HTTP requests before advertising it.
                            drop(state);
                            crate::report::preview(addr);
                        }
                        if options.verbose {
                            crate::report::detail(format_args!(
                                "Monitoring {} source files",
                                inputs.len()
                            ));
                        }
                    }
                    Err(e) => {
                        crate::report::failed(&e);
                        state.error = Some(format!("{e:#}"));
                        for (path, before) in &mut inputs {
                            *before = stamp(path);
                        }
                    }
                }
            }
            if !edited {
                while !changed(&inputs) {
                    thread::sleep(Duration::from_millis(180));
                }
            }
            thread::sleep(Duration::from_millis(90));
            let root = std::env::current_dir().unwrap_or_default();
            let changed_path = inputs
                .iter()
                .find(|(path, before)| stamp(path) != **before)
                .map(|(path, _)| path.strip_prefix(&root).unwrap_or(path));
            let ready = (status.read().unwrap().revision > 0).then_some(addr);
            crate::report::rebuilding(changed_path, ready);
            for (path, before) in &mut inputs {
                *before = stamp(path);
            }
        }
    });
    serve::listen(&server, &out, Some(live))
}
