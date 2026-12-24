//! The test script against a simulated page and host, so the driver itself is checked on
//! every OS without a web engine. The simulated page does what `assets/bridge-test/test.js`
//! does; the simulated host does what the three hosts' handlers do.

use std::collections::VecDeque;

use serde_json::json;

use super::*;
use crate::envelope;

const PREFIX: &str = "window.__faustian&&window.__faustian.receive(";

/// How the simulated engine behaves.
#[derive(Clone, Copy)]
struct Engine {
    platform: Platform,
    /// The navigation handler cancels outside navigations.
    blocks_navigation: bool,
    /// The CSP header is honoured on the custom scheme.
    header_csp: bool,
}

struct FakePage {
    engine: Engine,
    page: Page,
    next_id: u32,
    /// Requests sent by the page, by id: (type, what to record the reply under).
    waiting: Vec<(u32, &'static str)>,
    results: serde_json::Map<String, Value>,
    hello_id: u32,
    gone: bool,
}

impl FakePage {
    fn new(engine: Engine) -> Self {
        Self {
            engine,
            page: Page::Header,
            next_id: 0,
            waiting: Vec::new(),
            results: serde_json::Map::new(),
            hello_id: 0,
            gone: false,
        }
    }

    fn from(&self) -> String {
        let path = match self.page {
            Page::Header => "/index.html",
            Page::Meta => "/meta.html",
        };
        origin::url(TEST_KIND, path, self.engine.platform)
    }

    fn msg(&self, raw: String) -> Input {
        Input::Message {
            from: self.from(),
            raw,
        }
    }

    fn request(&mut self, t: &str, b: Option<Value>, record: &'static str) -> Input {
        self.next_id += 1;
        self.waiting.push((self.next_id, record));
        self.msg(Envelope::request(t, self.next_id, b).to_json())
    }

    fn start(&mut self) -> Vec<Input> {
        let hello = self.request(
            "sys.hello",
            Some(json!({"proto": 1, "kind": "bridge", "page": "0.1.0", "caps": []})),
            "hello",
        );
        self.hello_id = self.next_id;
        vec![hello]
    }

    fn csp_report(&self) -> Value {
        let enforced = match self.page {
            Page::Header => self.engine.header_csp,
            Page::Meta => true,
        };
        json!({
            "page": match self.page { Page::Header => "header", Page::Meta => "meta" },
            "inlineRan": !enforced, "evalRan": !enforced, "functionRan": !enforced,
            "inlineStyle": !enforced, "fetchFailed": true, "violations": [],
            "origin": origin::origin(TEST_KIND, self.engine.platform),
            "href": self.from(), "top": true, "secure": true, "ua": "fake",
        })
    }

    /// The page receives one host → page script.
    fn receive(&mut self, script: &str) -> Vec<Input> {
        if self.gone {
            return vec![];
        }
        let json = script
            .strip_prefix(PREFIX)
            .and_then(|s| s.strip_suffix(");"))
            .expect("every host → page script has the same shape");
        let env = envelope::parse(json).expect("the host sends valid envelopes");
        let mut out = vec![];
        if let Some(re) = env.re {
            let Some(pos) = self.waiting.iter().position(|(id, _)| *id == re) else {
                return out;
            };
            let (_, record) = self.waiting.remove(pos);
            let code = match (&env.ok, &env.err) {
                (Some(true), _) => json!("ok"),
                (_, Some(e)) => serde_json::to_value(e.code).unwrap(),
                _ => json!(null),
            };
            match record {
                "hello" => {
                    assert_eq!(env.t, "sys.init");
                    out.push(self.msg(
                        Envelope::event("sys.ready", Some(json!({"paintedMs": 9.5}))).to_json(),
                    ));
                    out.push(
                        self.msg(
                            Envelope::event("probe.report", Some(self.csp_report())).to_json(),
                        ),
                    );
                }
                "echo" => {
                    self.results.insert(
                        "echo".into(),
                        json!(env.b == Some(json!({"s": "ç\u{2028}"}))),
                    );
                }
                key => {
                    self.results.insert(key.into(), code);
                }
            }
            if self.waiting.is_empty() && self.results.len() == 5 {
                for raw in [
                    "{".to_string(),
                    r#"{"v":2,"t":"sys.hello","id":90}"#.to_string(),
                    r#"{"v":1,"t":"sys.hello","id":91,"island":1}"#.to_string(),
                    format!(r#"{{"v":1,"t":"probe.big","b":"{}"}}"#, "x".repeat(1 << 20)),
                ] {
                    out.push(self.msg(raw));
                }
                let mut results = self.results.clone();
                results.insert("rawSent".into(), json!(4));
                self.results.clear();
                out.push(
                    self.msg(
                        Envelope::event("probe.results", Some(Value::Object(results))).to_json(),
                    ),
                );
            }
            return out;
        }
        match env.t.as_str() {
            "sys.ping" => {
                let n = env.b.as_ref().unwrap()["n"].clone();
                out.push(self.msg(Envelope::event("sys.pong", Some(json!({"n": n}))).to_json()));
            }
            "probe.run" => {
                out.push(self.request("probe.echo", Some(json!({"s": "ç\u{2028}"})), "echo"));
                out.push(self.request("probe.nope", Some(json!({})), "unknown"));
                out.push(self.request("chat.send", Some(json!({"text": "x"})), "denied"));
                out.push(self.request("sys.nope", None, "sysUnknown"));
                out.push(self.request("sys.hello", Some(json!({"proto": "x"})), "badBody"));
            }
            "probe.navigate" => out.extend(self.navigate(OUTSIDE, env.b.unwrap()["how"] == "open")),
            _ if env.is_request() => out
                .push(self.msg(Envelope::reply_err(&env, ErrorCode::UnknownType, None).to_json())),
            _ => {}
        }
        out
    }

    fn navigate(&mut self, url: &str, new_window: bool) -> Vec<Input> {
        if new_window {
            return vec![Input::NewWindowDenied(url.into())];
        }
        if self.engine.blocks_navigation {
            return vec![Input::NavigationDenied(url.into())];
        }
        self.gone = true;
        vec![]
    }

    fn load(&mut self, url: &str) -> Vec<Input> {
        if url == OUTSIDE {
            return self.navigate(url, false);
        }
        assert_eq!(
            url,
            origin::url(TEST_KIND, "/meta.html", self.engine.platform)
        );
        self.page = Page::Meta;
        self.gone = false;
        self.waiting.clear();
        self.start()
    }
}

fn run(engine: Engine) -> Report {
    let t0 = Instant::now();
    let mut test = BridgeTest::new(engine.platform, t0);
    let mut page = FakePage::new(engine);
    let mut inputs: VecDeque<Input> = page.start().into();
    let mut now = t0;
    for _ in 0..100_000 {
        if let Some(r) = test.finished() {
            return r.clone();
        }
        let actions = match inputs.pop_front() {
            Some(input) => test.input(input, now),
            None => {
                now += Duration::from_millis(100);
                test.tick(now)
            }
        };
        for action in actions {
            let more = match action {
                Action::Post(script) => page.receive(&script),
                Action::Load(url) => page.load(&url),
            };
            inputs.extend(more);
        }
        now += Duration::from_micros(200);
    }
    panic!("the test never finished");
}

fn failed(r: &Report) -> Vec<&str> {
    r.checks
        .iter()
        .filter(|c| !c.pass)
        .map(|c| c.name.as_str())
        .collect()
}

#[test]
fn passes_against_a_well_behaved_engine_on_each_platform() {
    for platform in [Platform::Mac, Platform::Win, Platform::Linux] {
        let r = run(Engine {
            platform,
            blocks_navigation: true,
            header_csp: true,
        });
        assert!(r.pass, "{platform:?}: {:?} {:?}", failed(&r), r.timeouts);
        assert_eq!(r.platform, platform.as_str());
        assert_eq!(r.navigations.len(), 4);
        assert_eq!(r.numbers["ping_ms"]["n"], PINGS);
        assert_eq!(r.csp["header"]["enforced"], true);
        assert_eq!(r.counts.denied, 1);
        assert_eq!(r.counts.bad_body, 1);
    }
}

#[test]
fn a_meta_only_csp_still_passes_and_is_reported() {
    let r = run(Engine {
        platform: Platform::Win,
        blocks_navigation: true,
        header_csp: false,
    });
    assert!(r.pass, "{:?}", failed(&r));
    assert_eq!(r.csp["header"]["enforced"], false);
    assert_eq!(r.csp["meta"]["enforced"], true);
}

#[test]
fn an_engine_that_lets_navigation_through_fails() {
    let r = run(Engine {
        platform: Platform::Linux,
        blocks_navigation: false,
        header_csp: true,
    });
    assert!(!r.pass);
    let failed = failed(&r);
    assert!(
        failed.contains(&"outside navigation cancelled: location"),
        "{failed:?}"
    );
    // window.open goes to the new-window handler, which still refuses it, but the page is
    // already gone by then.
    assert!(
        r.navigations
            .iter()
            .all(|n| !n.alive || n.how == "location")
    );
}

#[test]
fn no_page_means_a_report_with_timeouts() {
    let t0 = Instant::now();
    let mut test = BridgeTest::new(Platform::Mac, t0);
    assert!(test.tick(t0 + FIRST_PAGE_TIMEOUT).is_empty());
    let r = test.finished().unwrap();
    assert!(!r.pass);
    assert_eq!(r.timeouts, ["Header page did not finish its start"]);
}
