//! Terminal presentation shared by single builds and the preview server.
use std::{
    cell::RefCell,
    io::{self, IsTerminal},
    time::Duration,
};
use unicode_width::UnicodeWidthStr;

fn interactive() -> bool {
    io::stdout().is_terminal() && std::env::var("TERM").as_deref() != Ok("dumb")
}

// Only the build thread writes this region. The watch header stays above it.
// Keep display widths, so wrapped lines count correctly after terminal resize.
#[derive(Default)]
struct Region {
    widths: Vec<usize>,
    counter: bool,
}

impl Region {
    fn erase(&mut self, counter_only: bool, cols: usize, height: usize) -> usize {
        if counter_only && !self.counter {
            return 0;
        }
        self.counter = false;
        let start = if counter_only {
            self.widths.len().saturating_sub(1)
        } else {
            0
        };
        let rows: usize = self
            .widths
            .drain(start..)
            .map(|w| w.max(1).div_ceil(cols.max(1)))
            .sum();
        rows.min(height.saturating_sub(1))
    }
}

thread_local! {
    static REGION: RefCell<Region> = RefCell::new(Region::default());
}

fn clear(counter_only: bool) {
    let (cols, height) = terminal_size::terminal_size()
        .map(|(w, h)| (w.0 as usize, h.0 as usize))
        .unwrap_or((80, 24));
    let rows = REGION.with_borrow_mut(|region| region.erase(counter_only, cols, height));
    if rows > 0 {
        print!("\x1b[{rows}A\r\x1b[J");
    }
}

fn line(label: &str, color: &str, message: &str, diagnostic: bool) {
    let terminal = interactive() && (!diagnostic || io::stderr().is_terminal());
    if terminal {
        REGION.with_borrow_mut(|region| {
            region.counter = false;
            for (i, s) in message.split('\n').enumerate() {
                let prefix = if i == 0 { label.width() } else { 0 };
                region.widths.push(prefix + s.width());
            }
        });
    }
    let label = if terminal && !color.is_empty() && std::env::var_os("NO_COLOR").is_none() {
        format!("\x1b[{color}m{label}\x1b[0m")
    } else {
        label.to_owned()
    };
    if diagnostic {
        eprintln!("{label}{message}");
    } else {
        println!("{label}{message}");
    }
}

pub fn preview(addr: std::net::SocketAddr) {
    line("Preview ", "1;36", &format!("http://{addr}/"), false);
}

pub fn watching(entry: &str) {
    line(
        "Watching ",
        "1;36",
        &format!("{entry}  ·  Ctrl-C to stop\n"),
        false,
    );
}

pub fn rebuilding(changed: Option<&std::path::Path>, ready: Option<std::net::SocketAddr>) {
    if interactive() {
        clear(false);
        if let Some(addr) = ready {
            preview(addr);
        }
    }
    if let Some(path) = changed {
        line("Changed ", "1;36", &path.display().to_string(), false);
    }
}

pub fn stage(message: impl std::fmt::Display) {
    line("  › ", "36", &message.to_string(), false);
}

pub fn detail(message: impl std::fmt::Display) {
    line("    ", "2", &message.to_string(), false);
}

pub fn checking(index: usize, total: usize) {
    if interactive() {
        clear(true);
        stage(format_args!("Checking example {index} of {total}"));
        REGION.with_borrow_mut(|region| region.counter = true);
    } else if index == 1 {
        stage(format_args!("Checking {}", count(total, "example")));
    }
}

pub fn failed(error: &anyhow::Error) {
    line(
        "✗ Failed  ",
        "1;31",
        &format!("{error:#}\n  Waiting for edits…"),
        true,
    );
}

pub fn warning(message: &str, verbose: bool) {
    if verbose
        || !matches!(
            message,
            "bundle export is experimental" | "v was ignored during HTML export"
        )
    {
        line("warning: ", "33", message, true);
    }
}
fn count(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

pub struct Build {
    pub pages: usize,
    pub examples: usize,
    pub pdf: bool,
}

impl Build {
    pub fn success(&self, elapsed: Duration, rebuilt: bool) {
        let action = if rebuilt { "✓ Rebuilt" } else { "✓ Built" };
        let time = if elapsed.as_secs() == 0 {
            format!("{} ms", elapsed.as_millis())
        } else {
            format!("{:.2} s", elapsed.as_secs_f64())
        };
        let mut parts = vec![count(self.pages, "page")];
        if self.examples > 0 {
            parts.push(count(self.examples, "example"));
        }
        if self.pdf {
            parts.push("1 PDF".into());
        }
        line(
            action,
            "1;32",
            &format!(" in {time}  ·  {}", parts.join("  ·  ")),
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replaces_only_owned_rows() {
        let mut region = Region {
            widths: vec![10, 0, 81],
            counter: true,
        };
        assert_eq!(region.erase(true, 80, 24), 2);
        assert_eq!(region.erase(true, 80, 24), 0);
        assert_eq!(region.erase(false, 80, 24), 2);
        assert!(region.widths.is_empty());
        region.widths.push(200);
        assert_eq!(region.erase(false, 10, 5), 4);
    }
}
