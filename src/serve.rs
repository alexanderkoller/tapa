use anyhow::Result;
use std::{fs, path::Path};
use tiny_http::{Header, Response, Server};

use crate::watch::Live;

pub fn bind(port: u16) -> Result<Server> {
    let server = Server::http(("127.0.0.1", port)).map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(server)
}

fn inject(html: String, revision: u64) -> Response<std::io::Cursor<Vec<u8>>> {
    let script = include_str!("reload.js").replace("REVISION", &revision.to_string());
    let html = html.replacen("</body>", &format!("<script>{script}</script></body>"), 1);
    Response::from_string(html)
        .with_header(Header::from_bytes("Content-Type", "text/html; charset=utf-8").unwrap())
        .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap())
}

pub fn listen(server: &Server, root: &Path, live: Option<Live>) -> Result<()> {
    for req in server.incoming_requests() {
        let path = req.url().split('?').next().unwrap().trim_start_matches('/');
        let revision = if let Some(live) = &live {
            let state = live.read().unwrap();
            if path == "__typdoc_status" {
                let data = serde_json::json!({"revision":state.revision,"error":state.error});
                let _ =
                    req.respond(Response::from_string(data.to_string()).with_header(
                        Header::from_bytes("Content-Type", "application/json").unwrap(),
                    ));
                continue;
            }
            if state.revision == 0 {
                let _ = req.respond(inject(
                    "<!doctype html><body>Building documentation…</body>".into(),
                    0,
                ));
                continue;
            }
            Some(state.revision)
        } else {
            None
        };
        let Ok(root) = root.canonicalize() else {
            let _ = req.respond(Response::empty(503));
            continue;
        };
        // The URL contains escaped UTF-8. Decode once, before the existing
        // canonical root check, and leave literal plus signs alone.
        let Ok(decoded) = percent_encoding::percent_decode_str(path).decode_utf8() else {
            let _ = req.respond(Response::empty(400));
            continue;
        };
        let mut file = root.join(decoded.as_ref());
        if file.is_dir() {
            file.push("index.html");
        }
        let Some(file) = file
            .canonicalize()
            .ok()
            .filter(|p| p.starts_with(&root) && p.is_file())
        else {
            let _ = req.respond(Response::empty(404));
            continue;
        };
        if let Some(revision) = revision
            && file.extension().is_some_and(|x| x == "html")
            && let Ok(html) = fs::read_to_string(&file)
        {
            let _ = req.respond(inject(html, revision));
            continue;
        }
        let kind = match file.extension().and_then(|s| s.to_str()) {
            Some("html") => "text/html; charset=utf-8",
            Some("js" | "mjs") => "text/javascript",
            Some("json") => "application/json",
            Some("wasm") => "application/wasm",
            Some("css") => "text/css",
            Some("pdf") => "application/pdf",
            Some("svg") => "image/svg+xml",
            Some("otf") => "font/otf",
            Some("png") => "image/png",
            _ => "application/octet-stream",
        };
        if let Ok(data) = fs::File::open(file) {
            let _ = req.respond(
                Response::from_file(data)
                    .with_header(Header::from_bytes("Content-Type", kind).unwrap()),
            );
        } else {
            let _ = req.respond(Response::empty(404));
        }
    }
    Ok(())
}
