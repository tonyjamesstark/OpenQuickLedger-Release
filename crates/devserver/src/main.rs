//! Serves ui/ and the controller over HTTP, so a browser (and the walkthroughs in ui/checks/) can drive the app
//! without Tauri. One session per client id (the page keeps it in localStorage); each keeps its book in memory.
//!
//! cargo run -p oql_devserver -- [port]      then open http://127.0.0.1:<port>/index.html?sample

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use oql_core::{Opened, Refused, Request, Secret, Session, Store};

struct Mem(Arc<Mutex<Option<String>>>);

impl Store for Mem {
    fn open(&mut self) -> Result<Opened, String> {
        Ok(self.0.lock().unwrap_or_else(PoisonError::into_inner).clone().map_or(Opened::Fresh, Opened::Book))
    }
    fn save(&mut self, json: &str) -> Result<(), String> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(json.into());
        Ok(())
    }
    // The dev server keeps the book in memory and never locks it, so password and key changes have nothing to do.
    fn unlock(&mut self, _: Secret) -> Result<String, Refused> {
        Err(Refused::Failed("the dev server never locks the book".into()))
    }
    fn set_recovery(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn set_password(&mut self, _: Option<&str>) -> Result<(), String> {
        Ok(())
    }
    fn remember(&mut self) -> Result<(), String> {
        Ok(())
    }
}

/// Each client's session and the saved text its store holds.
type Sessions = Arc<Mutex<HashMap<String, (Session, Arc<Mutex<Option<String>>>)>>>;

fn main() {
    let port = std::env::args().nth(1).unwrap_or_else(|| "8765".into());
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui").canonicalize().expect("ui/ exists");
    // Port 0 takes any free port; the line printed names the one taken.
    let listener = TcpListener::bind(format!("127.0.0.1:{port}")).expect("port is free");
    let port = listener.local_addr().expect("bound").port();
    println!("http://127.0.0.1:{port}/index.html");
    let sessions: Sessions = Arc::default();
    for stream in listener.incoming().flatten() {
        let (root, sessions) = (root.clone(), sessions.clone());
        std::thread::spawn(move || {
            let _ = serve(stream, &root, &sessions);
        });
    }
}

fn serve(stream: TcpStream, root: &Path, sessions: &Sessions) -> std::io::Result<()> {
    let mut r = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/").to_string());
    let mut len = 0;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body)?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let client = query.split('&').find_map(|p| p.strip_prefix("client=")).unwrap_or("").to_string();
    let mut out = stream;
    match (method, path) {
        ("POST", "/dispatch") => {
            let req: Request = match serde_json::from_slice(&body) {
                Ok(r) => r,
                Err(e) => return reply(&mut out, "400 Bad Request", "text/plain", e.to_string().as_bytes()),
            };
            let mut all = sessions.lock().unwrap_or_else(PoisonError::into_inner);
            let (s, _) = all.entry(client).or_insert_with(|| {
                let saved = Arc::default();
                (Session::new(Box::new(Mem(Arc::clone(&saved)))), saved)
            });
            // A panic answers this request with a 500 and leaves the other clients' sessions working.
            match catch_unwind(AssertUnwindSafe(|| s.dispatch(req))) {
                Ok(r) => reply(&mut out, "200 OK", "application/json", &serde_json::to_vec(&r).unwrap()),
                Err(_) => reply(&mut out, "500 Internal Server Error", "text/plain", b"the controller panicked"),
            }
        }
        ("GET", "/book") => {
            let all = sessions.lock().unwrap_or_else(PoisonError::into_inner);
            match all.get(&client) {
                Some((s, _)) => reply(&mut out, "200 OK", "application/json", s.book_json().as_bytes()),
                None => reply(&mut out, "404 Not Found", "text/plain", b"no such client"),
            }
        }
        ("POST", "/book") => {
            let mut all = sessions.lock().unwrap_or_else(PoisonError::into_inner);
            let done = match all.get_mut(&client) {
                Some((s, _)) => s.replace_book(&String::from_utf8_lossy(&body)),
                None => Err("no such client".into()),
            };
            match done {
                Ok(()) => reply(&mut out, "204 No Content", "text/plain", b""),
                Err(e) => reply(&mut out, "400 Bad Request", "text/plain", e.as_bytes()),
            }
        }
        // The saved text itself, as the app would find it on disk: walkthroughs damage it and check it is kept.
        ("GET", "/store") => {
            let all = sessions.lock().unwrap_or_else(PoisonError::into_inner);
            let text = all
                .get(&client)
                .and_then(|(_, saved)| saved.lock().unwrap_or_else(PoisonError::into_inner).clone())
                .unwrap_or_default();
            reply(&mut out, "200 OK", "text/plain; charset=utf-8", text.as_bytes())
        }
        ("POST", "/store") => {
            let all = sessions.lock().unwrap_or_else(PoisonError::into_inner);
            match all.get(&client) {
                Some((_, saved)) => {
                    *saved.lock().unwrap_or_else(PoisonError::into_inner) = Some(String::from_utf8_lossy(&body).into());
                    reply(&mut out, "204 No Content", "text/plain", b"")
                }
                None => reply(&mut out, "404 Not Found", "text/plain", b"no such client"),
            }
        }
        // Ends the server cleanly, so a coverage build writes its counts (a killed process writes nothing).
        ("POST", "/quit") => {
            reply(&mut out, "204 No Content", "text/plain", b"")?;
            std::process::exit(0)
        }
        ("GET", _) => {
            let rel = path.trim_start_matches('/');
            let file: PathBuf = root.join(if rel.is_empty() { "index.html" } else { rel });
            match file.canonicalize() {
                Ok(f) if f.starts_with(root) && f.is_file() => {
                    let kind = match f.extension().and_then(|e| e.to_str()) {
                        Some("html") => "text/html; charset=utf-8",
                        Some("js") => "text/javascript; charset=utf-8",
                        Some("css") => "text/css; charset=utf-8",
                        Some("svg") => "image/svg+xml",
                        Some("png") => "image/png",
                        _ => "application/octet-stream",
                    };
                    reply(&mut out, "200 OK", kind, &std::fs::read(f)?)
                }
                _ => reply(&mut out, "404 Not Found", "text/plain", b"not found"),
            }
        }
        _ => reply(&mut out, "405 Method Not Allowed", "text/plain", b""),
    }
}

fn reply(out: &mut TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    write!(out, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len())?;
    out.write_all(body)
}

#[cfg(test)]
mod tests;
