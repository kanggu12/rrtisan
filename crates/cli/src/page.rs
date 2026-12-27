//! The pages that are open in browsers, for whoever wants to see or change what is on them: agents through the tools of
//! `mcp/`, scripts through `POST /api/page`, and people through `rrtisan page`.
//!
//! Every page keeps a connection to its server and answers there. The one that was in front last is the one that is asked.

use crate::socket::{self, Writer};
use crate::{names, path, planner, put, read_map, say};
use clap::{Args, Subcommand};
use rrtisan_engine::planner::Settings;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::io::{BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// The longest answer of a page: a map with twenty thousand obstacles and a picture.
const MOST: usize = 80 << 20;
/// How long a page may take. A plan that goes on for longer is answered by a word that it does.
const PATIENCE: Duration = Duration::from_secs(40);

/// What the server says where agents are not let in.
pub const CLOSED: &str = "this server lets no agents and scripts in; it does so if it is started with --agents";

struct Page {
    /// Its place in the order in which pages came to the front.
    front: AtomicU64,
    to: Writer,
    /// Who waits for an answer, by the number of the question.
    open: Mutex<HashMap<u64, Sender<Result<Value, String>>>>,
}

static PAGES: Mutex<Vec<Arc<Page>>> = Mutex::new(Vec::new());
/// Counts questions, and pages that come to the front.
static COUNT: AtomicU64 = AtomicU64::new(1);

fn next() -> u64 {
    COUNT.fetch_add(1, Ordering::Relaxed)
}

fn pages() -> MutexGuard<'static, Vec<Arc<Page>>> {
    PAGES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Stays with a page until it is closed.
pub fn meet(from: BufReader<TcpStream>) {
    let Ok((mut from, to)) = socket::open(from) else { return };
    let me = Arc::new(Page { front: AtomicU64::new(0), to, open: Mutex::default() });
    pages().push(me.clone());
    while let Ok(Some(b)) = from.next(MOST) {
        let Ok(mut v) = serde_json::from_slice::<Value>(&b) else { continue };
        if v["front"] == true {
            me.front.store(next(), Ordering::Relaxed);
        }
        let to = v["id"].as_u64().and_then(|id| me.open.lock().ok()?.remove(&id));
        if let Some(to) = to {
            let out = match v["error"].take() {
                Value::String(why) => Err(why),
                _ => Ok(v["ok"].take()),
            };
            // Whoever asked may have given up meanwhile.
            let _ = to.send(out);
        }
    }
    pages().retain(|p| !Arc::ptr_eq(p, &me));
    // Those who still wait hear at once that nothing will come.
    if let Ok(mut open) = me.open.lock() {
        open.clear();
    }
}

/// Asks the page that was in front last.
pub fn ask(what: &Value) -> Result<Value, String> {
    let page = pages().iter().max_by_key(|p| p.front.load(Ordering::Relaxed)).cloned();
    let page = page.ok_or("no page of rrtisan is open in a browser")?;
    let (id, (tell, hear)) = (next(), channel());
    page.open.lock().map_err(|e| e.to_string())?.insert(id, tell);
    let gone = |_| "the page was closed".to_string();
    page.to.text(&json!({ "id": id, "ask": what }).to_string()).map_err(|e| gone(e.to_string()))?;
    hear.recv_timeout(PATIENCE).unwrap_or_else(|e| {
        if let Ok(mut open) = page.open.lock() {
            open.remove(&id);
        }
        Err(match e {
            std::sync::mpsc::RecvTimeoutError::Timeout => "the page does not answer; its window may be asleep".into(),
            std::sync::mpsc::RecvTimeoutError::Disconnected => gone(String::new()),
        })
    })
}

/// The same through the server at an address, for a program of its own.
pub fn ask_at(at: &str, what: &Value) -> Result<Value, String> {
    let host = at.trim_end_matches('/').strip_prefix("http://").filter(|h| !h.is_empty() && !h.contains('/'));
    let host = host.ok_or_else(|| format!("{at} is not the address of a server, such as http://localhost:8797"))?;
    let port = if host.rsplit_once(':').is_some_and(|(_, p)| p.bytes().all(|b| b.is_ascii_digit())) { "" } else { ":80" };
    let none = || format!("no rrtisan answers at {at}; `rrtisan serve` starts it and opens its page");
    // A name may stand for several addresses, and the server may listen at one of them.
    let to = format!("{host}{port}").to_socket_addrs().map_err(|e| format!("{at}: {e}"))?;
    let mut s = to.into_iter().find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(3)).ok()).ok_or_else(none)?;
    let body = what.to_string();
    let wait = PATIENCE + Duration::from_secs(5);
    s.set_read_timeout(Some(wait)).and_then(|()| s.set_write_timeout(Some(wait))).map_err(|e| e.to_string())?;
    let head =
        format!("POST /api/page HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let mut all = Vec::new();
    s.write_all(&[head.as_bytes(), body.as_bytes()].concat()).and_then(|()| s.take(MOST as u64).read_to_end(&mut all)).map_err(|e| format!("{at}: {e}"))?;
    let end = all.windows(4).position(|w| w == b"\r\n\r\n").ok_or_else(none)?;
    let status = String::from_utf8_lossy(&all[..end]).split(' ').nth(1).unwrap_or_default().to_string();
    match serde_json::from_slice::<Value>(&all[end + 4..]) {
        Ok(v) if v["error"].is_string() => Err(v["error"].as_str().unwrap_or_default().into()),
        Ok(v) if status == "200" => Ok(v),
        // Another program, or an rrtisan from before 0.8.
        _ => Err(format!("what answers at {at} knows nothing of its pages; is it an rrtisan of version 0.8 or later?")),
    }
}

/// `rrtisan page`: what is open in the browser.
#[derive(Args)]
pub struct PageArgs {
    #[command(subcommand)]
    what: PageWhat,
    /// Address of the server whose page it is
    #[arg(long, value_name = "URL", global = true)]
    at: Option<String>,
}

#[derive(Subcommand)]
enum PageWhat {
    /// Tell which map, settings and run are on the page that is open, as JSON
    See {
        /// Also save the map as it is seen there, as a new PNG file
        #[arg(long, value_name = "FILE")]
        picture: Option<PathBuf>,
        /// Print nothing but the map, as the text of its file
        #[arg(long)]
        map: bool,
    },
    /// Show something on the page that is open; a map in place of another one can be undone there
    Show {
        /// Map file, or the name of an example such as city
        #[arg(long, value_name = "MAP")]
        map: Option<PathBuf>,
        /// File with a path or a run, on the map that is given or that is there
        #[arg(long, value_name = "FILE")]
        path: Option<PathBuf>,
        /// plan, map, compare, flight or study
        #[arg(long)]
        page: Option<String>,
        /// Name from `rrtisan planners`
        #[arg(short, long)]
        planner: Option<String>,
        /// A setting, as in `--set samples=20000`
        #[arg(long = "set", value_name = "NAME=VALUE")]
        set: Vec<String>,
        /// Press Plan there
        #[arg(long)]
        plan: bool,
        /// Moment of the flight in seconds
        #[arg(long)]
        time: Option<f64>,
        /// 2D for a look from above, 3D for one in perspective, whole for all of the map
        #[arg(long)]
        view: Option<String>,
    },
}

/// The address where the server is if nothing else is said.
pub fn usual() -> String {
    format!("http://localhost:{}", crate::serve::PORT)
}

pub fn page(a: &PageArgs) -> Result<bool, String> {
    let at = a.at.clone().unwrap_or_else(usual);
    match &a.what {
        PageWhat::See { picture, map } => {
            let mut v = ask_at(&at, &json!({ "do": "see", "picture": picture.is_some() }))?;
            if let Some(to) = picture {
                let b = v.as_object_mut().and_then(|o| o.remove("picture")).and_then(|p| crate::base64::read(p.as_str()?)).ok_or("the page sent no picture")?;
                fresh(to, &b)?;
            }
            if *map {
                let s = rrtisan_engine::map::scene::Scene::read(&v["map"].to_string())?;
                say(&s.write());
                return Ok(true);
            }
            say(&format!("{}\n", serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?));
        }
        PageWhat::Show { map, path: file, page, planner: by, set, plan, time, view } => {
            let mut ask = json!({ "do": "show" });
            if let Some(m) = map {
                ask["map"] = serde_json::to_value(read_map(m)?).map_err(|e| e.to_string())?;
            }
            if let Some(p) = file {
                ask["run"] = run_in(p)?;
            }
            if let Some(p) = by {
                ask["planner"] = planner(p)?.into();
            }
            if !set.is_empty() {
                ask["settings"] = chosen(set)?.into();
            }
            let more = [
                ("page", page.clone().map(Value::from)),
                ("view", view.clone().map(Value::from)),
                ("time", time.map(Value::from)),
                ("plan", plan.then_some(true.into())),
            ];
            for (k, x) in more {
                if let Some(x) = x {
                    ask[k] = x;
                }
            }
            if ask.as_object().is_some_and(|o| o.len() < 2) {
                return Err("say what to show; `rrtisan page show --help` lists it".into());
            }
            ask_at(&at, &ask)?;
        }
    }
    Ok(true)
}

/// Writes a new file. One that is there already stays.
pub fn fresh(to: &Path, b: &[u8]) -> Result<(), String> {
    let f = std::fs::OpenOptions::new().write(true).create_new(true).open(to);
    f.and_then(|mut f| f.write_all(b)).map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => format!("{} is there already; choose another name", to.display()),
        _ => format!("{}: {e}", to.display()),
    })
}

/// The settings that were named, and no others, each as the kind that it is.
fn chosen(set: &[String]) -> Result<Map<String, Value>, String> {
    let all = serde_json::to_value(put(Settings::default(), set)?).map_err(|e| e.to_string())?;
    Ok(names(set).map(|(k, _)| (k.to_string(), all[k].clone())).collect())
}

/// The path of a file as the page takes it.
fn run_in(p: &Path) -> Result<Value, String> {
    let way = path::from_file(p)?;
    Ok(json!({ "path": way.points, "by": way.name, "ms": way.ms, "turn": way.turn }))
}
