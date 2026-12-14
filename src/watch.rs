//! Live viewer: the universe runs here while a browser page (`watch.html`) pulls frames from a
//! tiny HTTP server on 127.0.0.1. Frames are rendered only when the page asks for one, so the
//! simulation runs at full speed between them. No dependencies; works over an SSH tunnel too.

use crate::{R, save_frame, save_snapshot};
use compute::Universe;
use compute::render::{self, View};
use compute::universe::LIFE_DEPTH;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const PAGE: &str = include_str!("watch.html");

struct Ctl {
    paused: bool,
    /// Epochs per second; 0 = as fast as possible.
    rate: u32,
    /// Epochs still to run while paused (the step button).
    steps: u64,
    view: View,
    /// A page is waiting for a newer frame.
    want: bool,
    save: bool,
}

#[derive(Default)]
struct Frame {
    version: u64,
    w: usize,
    h: usize,
    rgba: Arc<Vec<u8>>,
    info: String,
}

struct Shared {
    ctl: Mutex<Ctl>,
    frame: Mutex<Frame>,
    ready: Condvar,
}

pub fn serve(mut u: Universe, port: u16, threads: usize, target: u64, save_dir: &Path) -> R<()> {
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("port {port}: {e} (try --port)"))?;
    let shared = Arc::new(Shared {
        ctl: Mutex::new(Ctl { paused: false, rate: 0, steps: 0, view: View::Bytes, want: false, save: false }),
        frame: Mutex::new(Frame::default()),
        ready: Condvar::new(),
    });
    let sh = shared.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let sh = sh.clone();
            std::thread::spawn(move || {
                let _ = handle(stream, &sh); // a dropped connection is not our problem
            });
        }
    });
    eprintln!("watching at http://127.0.0.1:{port}  (Ctrl-C to stop)");

    let (mut life, mut note) = (None, String::new());
    let mut shown = (u64::MAX, View::Bytes, 0usize); // (epoch, view, saves) of the last frame sent
    let mut saves = 0;
    let (mut rate_t, mut rate_e, mut eps) = (Instant::now(), u.epoch(), 0.0);
    let mut due = Instant::now();
    loop {
        let (run, rate, view, want, save) = {
            let mut c = shared.ctl.lock().unwrap();
            let run = (!c.paused || c.steps > 0) && u.epoch() < target;
            if run && c.paused {
                c.steps -= 1;
            }
            (run, c.rate, c.view, c.want, std::mem::take(&mut c.save))
        };
        if save {
            note = save_state(&u, save_dir).unwrap_or_else(|e| format!("save failed: {e}"));
            saves += 1;
        }
        if want && shown != (u.epoch(), view, saves) {
            shown = (u.epoch(), view, saves);
            let (w, h, rgb) = render::frame(&u, view);
            let mut rgba = Vec::with_capacity(w * h * 4);
            for p in rgb.chunks_exact(3) {
                rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
            let state = if u.epoch() >= target { "end" } else if run { "running" } else { "paused" };
            let life_s = life.map_or("-".to_string(), |e: u64| e.to_string());
            let info = format!(
                "epoch {} | {eps:.0} ep/s | self-copies {} | deepest {} | life {life_s} | {state} {note}",
                u.epoch(),
                u.births(),
                u.deepest_birth()
            );
            shared.ctl.lock().unwrap().want = false;
            let mut f = shared.frame.lock().unwrap();
            *f = Frame { version: f.version + 1, w, h, rgba: Arc::new(rgba), info };
            shared.ready.notify_all();
        }
        if !run {
            std::thread::sleep(Duration::from_millis(15));
            continue;
        }
        u.step(threads);
        if life.is_none() && u.deepest_birth() >= LIFE_DEPTH {
            life = Some(u.epoch());
        }
        if rate_t.elapsed() >= Duration::from_millis(500) {
            eps = (u.epoch() - rate_e) as f64 / rate_t.elapsed().as_secs_f64();
            (rate_t, rate_e) = (Instant::now(), u.epoch());
        }
        if rate > 0 {
            due = due.max(Instant::now()) + Duration::from_secs_f64(1.0 / rate as f64);
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
        }
    }
}

fn save_state(u: &Universe, dir: &Path) -> R<String> {
    std::fs::create_dir_all(dir)?;
    let path = |ext: &str| -> PathBuf { dir.join(format!("epoch_{:07}.{ext}", u.epoch())) };
    save_snapshot(u, &path("bin"))?;
    save_frame(u, &path("png"), View::Bytes)?;
    eprintln!("saved {}", path("bin").display());
    Ok(format!("| saved {}", path("bin").display()))
}

/// One request per connection: GET /, GET /frame?after=GEN, GET /ctl?key=value&...
fn handle(mut s: TcpStream, sh: &Shared) -> std::io::Result<()> {
    let mut line = String::new();
    let mut r = BufReader::new(&s);
    r.read_line(&mut line)?;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? <= 2 {
            break; // blank line ends the headers
        }
    }
    let target = line.split_whitespace().nth(1).unwrap_or("/");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(k)?.strip_prefix('='));
    match path {
        "/" => reply(&mut s, "200 OK", "text/html; charset=utf-8", "", PAGE.as_bytes()),
        "/frame" => {
            let after: u64 = param("after").and_then(|v| v.parse().ok()).unwrap_or(0);
            sh.ctl.lock().unwrap().want = true;
            let f = sh.frame.lock().unwrap();
            let (f, _) = sh.ready.wait_timeout_while(f, Duration::from_secs(1), |f| f.version <= after).unwrap();
            if f.version <= after {
                return reply(&mut s, "204 No Content", "text/plain", "", b""); // nothing new yet
            }
            let head = format!("X-Gen: {}\r\nX-Width: {}\r\nX-Height: {}\r\nX-Info: {}\r\n", f.version, f.w, f.h, f.info);
            let rgba = f.rgba.clone();
            drop(f);
            reply(&mut s, "200 OK", "application/octet-stream", &head, &rgba)
        }
        "/ctl" => {
            let mut c = sh.ctl.lock().unwrap();
            if let Some(v) = param("pause") {
                c.paused = v == "1";
            }
            if let Some(n) = param("step").and_then(|v| v.parse::<u64>().ok()) {
                c.steps += n;
            }
            if let Some(n) = param("rate").and_then(|v| v.parse().ok()) {
                c.rate = n;
            }
            match param("view") {
                Some("bytes") => c.view = View::Bytes,
                Some("species") => c.view = View::Species,
                _ => {}
            }
            c.save |= param("save").is_some();
            drop(c);
            reply(&mut s, "204 No Content", "text/plain", "", b"")
        }
        _ => reply(&mut s, "404 Not Found", "text/plain", "", b"not found"),
    }
}

fn reply(s: &mut TcpStream, status: &str, kind: &str, extra: &str, body: &[u8]) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n{extra}\r\n",
        body.len()
    );
    s.write_all(head.as_bytes())?;
    s.write_all(body)
}
