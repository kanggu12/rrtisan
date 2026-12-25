//! The web app and the API for this machine.

use clap::Args;
use rrtisan_engine::api::call_bytes;
use rust_embed::RustEmbed;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tiny_http::{Header, Method, Request, Response, Server};

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
struct App;

#[derive(Args, Default)]
pub struct Serve {
    /// Port on this machine; 0 picks a free one
    #[arg(short, long)]
    port: Option<u16>,
    /// Do not open the browser
    #[arg(long)]
    no_open: bool,
}

/// Runs in progress by the name that the page gave them, with the word to end them.
static RUNS: Mutex<Option<HashMap<String, Arc<AtomicBool>>>> = Mutex::new(None);

const PORT: u16 = 8797;
/// The greatest request: a picture of 64 million pixels with room to spare.
const MOST: u64 = 80 << 20;

pub fn serve(a: &Serve) -> Result<bool, String> {
    // Only this machine: the API runs planners for whoever asks.
    let bind = |p: u16| Server::http(("127.0.0.1", p));
    let server = match a.port {
        Some(p) => bind(p).map_err(|e| format!("port {p}: {e}"))?,
        // The usual port may be taken by another rrtisan.
        None => bind(PORT).or_else(|_| bind(0)).map_err(|e| e.to_string())?,
    };
    let port = server.server_addr().to_ip().map_or(PORT, |a| a.port());
    let url = format!("http://localhost:{port}");
    println!("rrtisan {} at {url}", env!("CARGO_PKG_VERSION"));
    println!("Ctrl+C ends it");
    if !a.no_open {
        open(&url);
    }
    let server = Arc::new(server);
    let n = std::thread::available_parallelism().map_or(4, |n| n.get()).max(4);
    std::thread::scope(|s| {
        for _ in 0..n {
            let server = server.clone();
            s.spawn(move || {
                while let Ok(r) = server.recv() {
                    answer(r, port);
                }
            });
        }
    });
    Ok(true)
}

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k, v).expect("a plain header")
}

fn answer(mut r: Request, port: u16) {
    let get = |k: &'static str| r.headers().iter().find(|h| h.field.equiv(k)).map(|h| h.value.as_str().to_string());
    // A page from elsewhere must not use the server through the browser, neither by a name that it points to this
    // machine nor by a form.
    let here = |h: &str| ["localhost", "127.0.0.1"].iter().any(|n| h == format!("{n}:{port}"));
    let host = get("Host").is_some_and(|h| here(&h));
    let origin = get("Origin").is_none_or(|o| o.strip_prefix("http://").is_some_and(here));
    if !host || !origin {
        let _ = r.respond(Response::from_string("this address is not served").with_status_code(403));
        return;
    }
    let (path, query) = r.url().split_once('?').map_or((r.url().to_string(), String::new()), |(p, q)| (p.to_string(), q.to_string()));
    if path == "/api/stop" && *r.method() == Method::Post {
        if let Some(stop) = RUNS.lock().ok().as_mut().and_then(|m| m.get_or_insert_default().get(&query).cloned()) {
            stop.store(true, Ordering::Relaxed);
        }
        let _ = r.respond(Response::empty(204));
        return;
    }
    if path == "/api" {
        if *r.method() != Method::Post {
            let _ = r.respond(Response::from_string("the API takes POST").with_status_code(405));
            return;
        }
        let name = get("X-Run").filter(|n| n.len() < 64);
        let mut body = Vec::new();
        if r.as_reader().take(MOST + 1).read_to_end(&mut body).is_err() || body.len() as u64 > MOST {
            let _ = r.respond(Response::from_string("the request is too large").with_status_code(413));
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        if let (Some(n), Ok(mut m)) = (&name, RUNS.lock()) {
            m.get_or_insert_default().insert(n.clone(), stop.clone());
        }
        let t = Instant::now();
        // Plain JSON for people and scripts, the packed form for the app.
        let packed = get_type(&r) == "application/octet-stream";
        if !packed {
            let mut b = (body.len() as u32).to_le_bytes().to_vec();
            b.append(&mut body);
            body = b;
        }
        // A planner that breaks takes its request with it and not the server.
        let out = std::panic::catch_unwind(|| call_bytes(&body, &|| t.elapsed().as_secs_f64() * 1e3, &|_| !stop.load(Ordering::Relaxed)));
        if let (Some(n), Ok(mut m)) = (&name, RUNS.lock()) {
            m.get_or_insert_default().remove(n);
        }
        let Ok(mut out) = out else {
            let _ = r.respond(Response::from_string("{\"error\":\"the planner failed\"}").with_status_code(500));
            return;
        };
        if !packed {
            let n = u32::from_le_bytes([out[0], out[1], out[2], out[3]]) as usize;
            out = out[4..4 + n].to_vec();
        }
        let kind = if packed { "application/octet-stream" } else { "application/json" };
        let _ = r.respond(Response::from_data(out).with_header(header("Content-Type", kind)));
        return;
    }
    let name = path.trim_start_matches('/');
    let file = App::get(if name.is_empty() { "index.html" } else { name });
    let _ = match file {
        Some(f) => {
            let kind = f.metadata.mimetype().to_string();
            // Files with a hash in their name never change.
            let keep = if name.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
            let n = f.data.len();
            r.respond(Response::new(
                200.into(),
                vec![header("Content-Type", &kind), header("Cache-Control", keep)],
                Cursor::new(f.data.into_owned()),
                Some(n),
                None,
            ))
        }
        None => r.respond(Response::from_string("not found").with_status_code(404)),
    };
}

fn get_type(r: &Request) -> String {
    r.headers().iter().find(|h| h.field.equiv("Content-Type")).map_or(String::new(), |h| h.value.as_str().to_string())
}

/// Opens the browser; without one the address in the terminal is enough.
fn open(url: &str) {
    let wsl = std::fs::read_to_string("/proc/version").is_ok_and(|v| v.to_lowercase().contains("microsoft"));
    let (cmd, args): (&str, Vec<&str>) = if cfg!(target_os = "macos") {
        ("open", vec![url])
    } else if cfg!(windows) || wsl {
        ("explorer.exe", vec![url])
    } else {
        ("xdg-open", vec![url])
    };
    let _ = std::process::Command::new(cmd).args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
}
