use super::*;

/// Sends one raw request to `serve` and returns the status line and the body.
fn ask(sessions: &Sessions, head: &str, body: &str) -> (String, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui").canonicalize().unwrap();
    let mut c = TcpStream::connect(addr).unwrap();
    write!(c, "{head}\r\nX-Note no colon here\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let (stream, _) = listener.accept().unwrap();
    serve(stream, &root, sessions).unwrap();
    let mut out = String::new();
    c.read_to_string(&mut out).unwrap();
    let (h, b) = out.split_once("\r\n\r\n").unwrap();
    (h.lines().next().unwrap().to_string(), b.to_string())
}

#[test]
fn requests_it_cant_answer_get_the_right_status() {
    let s = Sessions::default();
    assert_eq!(ask(&s, "POST /dispatch?client=a HTTP/1.1", "{not json").0, "HTTP/1.1 400 Bad Request");
    assert_eq!(ask(&s, "GET /book?client=nobody HTTP/1.1", "").1, "no such client");
    assert_eq!(
        ask(&s, "POST /book?client=nobody HTTP/1.1", "{}"),
        ("HTTP/1.1 400 Bad Request".into(), "no such client".into())
    );
    assert_eq!(ask(&s, "POST /store?client=nobody HTTP/1.1", "x").0, "HTTP/1.1 404 Not Found");
    assert_eq!(ask(&s, "GET /../Cargo.toml HTTP/1.1", "").0, "HTTP/1.1 404 Not Found", "nothing outside ui/");
    assert_eq!(ask(&s, "DELETE /book HTTP/1.1", "").0, "HTTP/1.1 405 Method Not Allowed");
}

#[test]
fn a_client_boots_and_a_damaged_book_is_refused() {
    let s = Sessions::default();
    let (st, b) = ask(
        &s,
        "POST /dispatch?client=a HTTP/1.1",
        r#"{"intent":{"Boot":{"sample":true,"hash":""}},"today":"2026-12-10"}"#,
    );
    assert_eq!(st, "HTTP/1.1 200 OK", "{b}");
    assert!(ask(&s, "GET /book?client=a HTTP/1.1", "").1.contains("Acme Checking"));
    let (st, b) = ask(&s, "POST /book?client=a HTTP/1.1", r#"{"seq":1,"accounts":5}"#);
    assert_eq!(st, "HTTP/1.1 400 Bad Request");
    assert!(!b.is_empty());
    assert!(ask(&s, "GET /index.html HTTP/1.1", "").1.contains("<html"));
}
