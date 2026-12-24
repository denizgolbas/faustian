//! Drives a real headless Chrome on a local page. Skipped (passes with a note) when no Chromium is
//! installed, so CI machines without one stay green.

use ajan_tarayici::browser::{Browser, find_chrome};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const FIRST: &str = "<title>S7</title><h1>Counter</h1><p id=out>clicked 0</p>\
<button onclick=\"n=(window.n||0)+1;out.textContent='clicked '+n\">Add one</button>\
<a href='/second'>Go on</a>";
const SECOND: &str = "<title>Second</title><h1>Second page</h1>";

/// Serves FIRST at / and SECOND at /second on a local port (Chrome blocks links to data: URLs).
fn serve() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let mut s = s;
            let mut buf = [0u8; 2048];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let body = if req.starts_with("GET /second") {
                SECOND
            } else {
                FIRST
            };
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    format!("http://{addr}/")
}

#[test]
fn read_click_read_and_stream() {
    let Some(chrome) = find_chrome() else {
        eprintln!("no Chromium found; skipping");
        return;
    };
    let t = std::time::Instant::now();
    let b = Browser::launch(&chrome).expect("launch");
    eprintln!("launch {:?}", t.elapsed());
    let p = b.new_page().expect("page");
    let frames = Arc::new(Mutex::new(0usize));
    let f2 = Arc::clone(&frames);
    let cast = p
        .screencast(640, 400, move |_| *f2.lock().unwrap() += 1)
        .expect("cast");
    p.navigate(&serve(), Duration::from_secs(10))
        .expect("navigate");

    let o = p.outline().expect("outline");
    assert!(o.text.contains("heading \"Counter\""), "{}", o.text);
    let line = o
        .text
        .lines()
        .find(|l| l.contains("button \"Add one\""))
        .expect("button");
    let r = line.split("[ref=").nth(1).unwrap().trim_end_matches(']');
    p.click(r).expect("click");
    p.click(r).expect("click again");
    std::thread::sleep(Duration::from_millis(200));
    assert!(p.outline().unwrap().text.contains("clicked 2"));

    // A link click navigates; the old refs are then stale.
    let o = p.outline().unwrap();
    let link = o
        .text
        .lines()
        .find(|l| l.contains("link \"Go on\""))
        .expect("link");
    let lr = link
        .split("[ref=")
        .nth(1)
        .unwrap()
        .trim_end_matches(']')
        .to_string();
    let load = p.events("Page.loadEventFired");
    p.click(&lr).expect("click link");
    load.recv_timeout(Duration::from_secs(10))
        .expect("second page loads");
    assert!(p.outline().unwrap().text.contains("Second page"));
    let err = p.click(r).unwrap_err().to_string();
    assert!(err.contains("no longer on the page"), "{err}");

    std::thread::sleep(Duration::from_millis(300));
    drop(cast);
    assert!(*frames.lock().unwrap() > 0, "the screencast sent frames");
    assert!(p.screenshot().unwrap().starts_with(&[0xFF, 0xD8]), "a JPEG");
}
