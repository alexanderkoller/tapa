//! Keep the original HTML bytes outside Typst frames. Tokenize the HTML for
//! boundaries, then use namespace-aware XML nodes for the actual SVG edits.
use anyhow::{Context, Result, ensure};
use quick_xml::{Reader, events::Event};
use serde_json::json;
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Default)]
struct Figures {
    symbols: BTreeMap<String, String>,
    bodies: Vec<String>,
    total: usize,
    original: usize,
}

impl Figures {
    fn extract(&mut self, frame: &str, body: &str, offset: usize) -> Result<usize> {
        let xml = roxmltree::Document::parse(frame)?;
        let mut cleaned = String::new();
        let mut pos = 0;
        for node in xml
            .descendants()
            .filter(|n| n.has_tag_name(("http://www.w3.org/2000/svg", "symbol")))
        {
            let Some(id) = node.attribute("id") else {
                continue;
            };
            if !(2..=33).contains(&id.len())
                || !id.starts_with('g')
                || !id[1..].bytes().all(|c| c.is_ascii_hexdigit())
            {
                continue;
            }
            let range = node.range();
            let markup = &frame[range.clone()];
            let existing = self
                .symbols
                .entry(id.to_owned())
                .or_insert_with(|| markup.into());
            ensure!(existing == markup, "conflicting definitions for glyph {id}");
            self.total += 1;
            ensure!(range.start >= offset + pos, "nested glyph definitions");
            cleaned.push_str(&body[pos..range.start - offset]);
            pos = range.end - offset;
        }
        cleaned.push_str(&body[pos..]);
        self.original += body.len();
        self.bodies.push(cleaned);
        Ok(self.bodies.len() - 1)
    }
}

fn transform(html: &str, inline: bool) -> Result<(String, Figures)> {
    let mut figures = Figures::default();
    let mut reader = Reader::from_str(html);
    reader.config_mut().check_end_names = false;
    reader.config_mut().allow_dangling_amp = true;
    let mut edits = Vec::new();
    let mut depth = 0;
    let mut opening = None;
    loop {
        let at = reader.buffer_position() as usize;
        match reader.read_event()? {
            Event::Eof => break,
            Event::Start(tag) if tag.name().as_ref() == b"svg" => {
                if depth == 0 && tag.try_get_attribute("xmlns:h5")?.is_some() {
                    opening = Some((at, reader.buffer_position() as usize));
                }
                depth += 1;
            }
            Event::End(tag) if tag.name().as_ref() == b"svg" && depth > 0 => {
                depth -= 1;
                if depth != 0 {
                    continue;
                }
                if let Some((start, inner)) = opening.take() {
                    let end = reader.buffer_position() as usize;
                    let index =
                        figures.extract(&html[start..end], &html[inner..at], inner - start)?;
                    edits.push((inner, at, index));
                }
            }
            _ => {}
        }
    }
    let mut result = String::new();
    let mut pos = 0;
    for (inner, end, index) in edits {
        if inline {
            result.push_str(&html[pos..inner]);
            result.push_str(&figures.bodies[index]);
        } else {
            result.push_str(&html[pos..inner - 1]);
            result.push_str(&format!(" data-illustration=\"{index}\">"));
        }
        pos = end;
    }
    result.push_str(&html[pos..]);
    if inline && !figures.symbols.is_empty() {
        let defs = figures.symbols.values().cloned().collect::<String>();
        let at = result.rfind("</body>").context("missing body")?;
        result.insert_str(at,&format!(r#"<svg aria-hidden="true" style="position:absolute;width:0;height:0"><defs>{defs}</defs></svg>"#));
    }
    Ok((result, figures))
}

pub fn optimize(
    dir: &Path,
    inline: bool,
    previews: &BTreeMap<usize, String>,
    verbose: bool,
) -> Result<()> {
    for item in fs::read_dir(dir)? {
        let path = item?.path();
        if path.is_dir() {
            optimize(&path, inline, previews, verbose)?;
            continue;
        }
        if path.extension().is_none_or(|x| x != "html") {
            continue;
        }
        let mut source = fs::read_to_string(&path)?;
        if source.contains("data-typdoc-preview") {
            for (index, svg) in previews {
                let slot = format!(r#"<div data-typdoc-preview="{index}"></div>"#);
                if source.contains(&slot) {
                    source = source.replace(&slot, &format!("<figure>{svg}</figure>"));
                }
            }
        }
        let (mut html, figs) =
            transform(&source, inline).with_context(|| format!("optimizing {}", path.display()))?;
        if figs.bodies.is_empty() {
            continue;
        }
        if verbose {
            crate::report::detail(format_args!(
                "SVG illustrations: {} · glyph definitions: {} → {} unique",
                figs.bodies.len(),
                figs.total,
                figs.symbols.len()
            ));
        }
        if !inline {
            let symbols = figs.symbols.values().cloned().collect::<String>();
            let archive = crate::gzip(&serde_json::to_vec(
                &json!({"symbols":symbols,"figures":figs.bodies}),
            )?)?;
            let name = path.with_extension("figures.json.gz");
            if verbose {
                crate::report::detail(format_args!(
                    "Illustrations before and after compression: {} → {} bytes",
                    figs.original,
                    archive.len()
                ));
            }
            ensure!(!name.exists(), "figure archive would overwrite an asset");
            fs::write(&name, archive)?;
            let at = html.rfind("</body>").context("missing body")?;
            html.insert_str(
                at,
                &format!("<script>{}</script>", include_str!("figures.js")),
            );
        }
        fs::write(path, html)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_nested_svg_and_non_glyphs() -> Result<()> {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:h5="http://www.w3.org/1999/xhtml"><svg><symbol id="keep"/></svg><symbol id="g0123456789ABCDEF0123456789ABCDEF"><path/></symbol></svg>"#;
        let html = format!("<body><input>{svg}{svg}</body>");
        let (page, figs) = transform(&html, false)?;
        assert_eq!(figs.total, 2);
        assert_eq!(figs.symbols.len(), 1);
        assert!(figs.bodies[0].contains("keep"));
        assert_eq!(page.matches("data-illustration").count(), 2);
        let (page, _) = transform(&html, true)?;
        assert_eq!(page.matches("<path/>").count(), 1);
        assert_eq!(page.matches("keep").count(), 2);
        assert!(transform(&html.replacen("<path/>", "<rect/>", 1), false).is_err());
        Ok(())
    }
}
