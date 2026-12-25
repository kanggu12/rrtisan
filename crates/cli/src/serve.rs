//! The web app and the API for this machine.

use crate::http::{Reply, Request, listen};
use crate::say;
use clap::Args;
use rrtisan_engine::api::call_bytes;
use rust_embed::RustEmbed;
use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr, TcpListener};
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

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

/// A run in progress: the word to end it, and how far it is.
#[derive(Default)]
struct Live {
    stop: AtomicBool,
    samples: AtomicU64,
    /// The bits of the best cost so far.
    best: AtomicU64,
}

/// By the name that the page gave them.
static RUNS: Mutex<Option<HashMap<String, Arc<Live>>>> = Mutex::new(None);

fn live(name: &str) -> Option<Arc<Live>> {
    RUNS.lock().ok()?.as_ref()?.get(name).cloned()
}

const PORT: u16 = 8797;
/// The greatest request: a picture of 64 million pixels with room to spare.
const MOST: u64 = 80 << 20;

pub fn serve(a: &Serve) -> Result<bool, String> {
    // Only this machine: the API runs planners for whoever asks.
    let bind = |p: u16| TcpListener::bind((Ipv4Addr::LOCALHOST, p));
    let one = match a.port {
        Some(p) => bind(p).map_err(|e| format!("port {p}: {e}"))?,
        // The usual port may be taken by another rrtisan.
        None => bind(PORT).or_else(|_| bind(0)).map_err(|e| e.to_string())?,
    };
    let port = one.local_addr().map_err(|e| e.to_string())?.port();
    // The name localhost may stand for either address, and some systems wait for a while before they try the second one.
    let two = TcpListener::bind((Ipv6Addr::LOCALHOST, port));
    // If another program has the second one, the name could lead there.
    let taken = two.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::AddrInUse);
    let url = format!("http://{}:{port}", if taken { "127.0.0.1" } else { "localhost" });
    say(&format!("rrtisan {} at {url}\nCtrl+C ends it\n", env!("CARGO_PKG_VERSION")));
    if !a.no_open {
        open(&url);
    }
    std::thread::scope(|s| {
        if let Ok(two) = two {
            s.spawn(move || listen(two, move |r| answer(r, port)));
        }
        listen(one, move |r| answer(r, port));
    });
    Ok(true)
}

fn answer(r: &mut Request, port: u16) -> Reply {
    // A page from elsewhere must not use the server through the browser, neither by a name that it points to this
    // machine nor by a form.
    // Browsers leave the port of the web away.
    let here = |h: &str| ["localhost", "127.0.0.1", "[::1]"].iter().any(|n| h == format!("{n}:{port}") || (port == 80 && h == *n));
    let host = r.header("Host").is_some_and(here);
    let origin = r.header("Origin").is_none_or(|o| o.strip_prefix("http://").is_some_and(here));
    if !host || !origin {
        return Reply::text(403, "this address is not served");
    }
    let post = r.method == "POST";
    match r.path.as_str() {
        "/api/stop" if post => {
            if let Some(run) = live(&r.query) {
                run.stop.store(true, Ordering::Relaxed);
            }
            Reply::text(204, "")
        }
        "/api/progress" if r.method == "GET" => match live(&r.query) {
            Some(run) => {
                let best = f64::from_bits(run.best.load(Ordering::Relaxed));
                // Zero stands for a run that has said nothing yet, and there is no number for a cost that is not there.
                let best = if best > 0.0 && best.is_finite() { best.to_string() } else { "null".into() };
                Reply::new(200, "application/json", format!("{{\"samples\":{},\"best\":{best}}}", run.samples.load(Ordering::Relaxed)).into_bytes())
            }
            // Not begun yet, or over: that is no fault, and a browser would write one into its console.
            None => Reply::text(204, ""),
        },
        "/api" if post => api(r),
        "/api" | "/api/stop" => Reply::text(405, "the API takes POST"),
        "/api/progress" => Reply::text(405, "progress is read with GET"),
        _ if r.method != "GET" && r.method != "HEAD" => Reply::text(405, "pages are read with GET"),
        path => page(path.trim_start_matches('/')),
    }
}

/// A name for a run is there while it runs, also if that ends in a crash.
struct Named(Option<String>, Arc<Live>);

impl Drop for Named {
    fn drop(&mut self) {
        if let (Some(n), Ok(mut m)) = (&self.0, RUNS.lock()) {
            let m = m.get_or_insert_default();
            // Another run may have taken the name in the meantime.
            if m.get(n).is_some_and(|s| Arc::ptr_eq(s, &self.1)) {
                m.remove(n);
            }
        }
    }
}

fn api(r: &mut Request) -> Reply {
    let name = r.header("X-Run").filter(|n| n.len() < 64).map(str::to_string);
    // Plain JSON for people and scripts, the packed form for the app.
    let packed = r.header("Content-Type") == Some("application/octet-stream");
    // Known before the body has come, so that no stop is lost.
    let run = Arc::new(Live::default());
    if let (Some(n), Ok(mut m)) = (&name, RUNS.lock()) {
        m.get_or_insert_default().insert(n.clone(), run.clone());
    }
    let _named = Named(name, run.clone());
    let mut body = match r.body(MOST) {
        Ok(b) => b,
        Err(why) => return why,
    };
    let t = Instant::now();
    // A closed page or an interrupted script does not wait for its answer. One thread looks for that now and then.
    let (watch, seen) = (r.watch(), AtomicU64::new(0));
    let go = |samples: usize, best: f64| {
        run.samples.fetch_max(samples as u64, Ordering::Relaxed);
        run.best.store(best.to_bits(), Ordering::Relaxed);
        let (now, last) = (t.elapsed().as_millis() as u64, seen.load(Ordering::Relaxed));
        if now >= last + 200 && seen.compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed).is_ok() && watch.gone() {
            run.stop.store(true, Ordering::Relaxed);
        }
        !run.stop.load(Ordering::Relaxed)
    };
    if !packed {
        let mut b = (body.len() as u32).to_le_bytes().to_vec();
        b.append(&mut body);
        body = b;
    }
    // A planner that breaks takes its request with it and not the server.
    let out = std::panic::catch_unwind(AssertUnwindSafe(|| call_bytes(&body, &|| t.elapsed().as_secs_f64() * 1e3, &go)));
    match out {
        Err(_) => Reply::new(500, "application/json", &b"{\"error\":\"the planner failed\"}"[..]),
        Ok(out) if packed => Reply::new(200, "application/octet-stream", out),
        Ok(out) => {
            let n = u32::from_le_bytes([out[0], out[1], out[2], out[3]]) as usize;
            Reply::new(200, "application/json", out[4..4 + n].to_vec())
        }
    }
}

fn page(name: &str) -> Reply {
    let name = if name.is_empty() { "index.html" } else { name };
    match App::get(name) {
        // Files with a hash in their name never change.
        Some(f) => {
            let keep = if name.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
            let kind = f.metadata.mimetype();
            let kind = if kind.starts_with("text/") { format!("{kind}; charset=utf-8") } else { kind.into() };
            Reply { keep, ..Reply::new(200, kind, f.data) }
        }
        None => Reply::text(404, "not found"),
    }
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
