//! The scenario driver: a GPUI window with a native top bar, the islands below it, and one
//! scripted run per scenario. Everything it learns goes to `<out>/report.json`; progress is
//! one JSON object per line on stdout.
//!
//! The window is plain: GPUI draws the top bar, the islands are child windows at fixed
//! places (`crate::layout`). Resizing and focus are other items' questions (S1, h5mf9j).

use std::{
    borrow::Cow,
    sync::{
        Arc, Mutex,
        atomic::{AtomicI32, Ordering},
    },
    time::{Duration, Instant},
};

use gpui::{
    App, AppContext as _, AsyncApp, BackgroundExecutor, Bounds, Context, IntoElement,
    ParentElement as _, Render, Styled as _, TitlebarOptions, Window, WindowBounds, WindowOptions,
    div, px, rgb, size,
};
#[cfg(any(target_os = "linux", windows))]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use s1_bridge::origin::Platform;
use serde_json::{Value, json};

#[cfg(target_os = "linux")]
use crate::host_linux::Hosts;
#[cfg(target_os = "macos")]
use crate::host_mac::Hosts;
#[cfg(windows)]
use crate::host_win::Hosts;
use crate::{
    Serve,
    args::{Args, OriginMode, Scenario},
    control::{Controller, Island, Kind},
    hub::Feed,
    layout::{CHATS, Layout, TOP_BAR},
    mem::{self, Sample},
    mutate::{self, Fault},
    pages::{Pages, Serving, has_probe_cookie_of},
    stats,
};

/// Island ids: chats 0 to 5, then the shell.
const SHELL: usize = CHATS;
const WINDOW: (f32, f32) = (1280.0, 760.0);
/// Items in an ordinary synthetic chat, and in the long one of the scroll scenario.
const CHAT_ITEMS: usize = 300;
const LONG_CHAT_ITEMS: usize = 5000;
/// What a browser console shows as an error, besides CSP reports (kind `csp`). `console.warn`
/// is kept in the report only.
/// A streaming page "kept up" when 95 of 100 updates were applied within this many ms.
const KEPT_UP_MS: f64 = 500.0;
const SCRIPT_ERRORS: [&str; 4] = ["error", "rejection", "resource", "console.error"];

static EXIT_CODE: AtomicI32 = AtomicI32::new(3);

fn emit(event: &str, mut fields: Value) {
    if let Some(map) = fields.as_object_mut() {
        map.insert("event".into(), event.into());
    }
    println!("{fields}");
}

/// The window's root view: the native top bar. On macOS it also paints the islands, which
/// are GPUI native views there (`crate::host_mac`); on Linux and Windows they are child
/// windows the engine places itself.
#[derive(Default)]
pub struct Bar {
    #[cfg(target_os = "macos")]
    pub(crate) panes: crate::host_mac::Panes,
}

impl Render for Bar {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(target_os = "macos")]
        let panes = self.panes.elements(window.scale_factor());
        #[cfg(not(target_os = "macos"))]
        let panes: Vec<gpui::AnyElement> = {
            let _ = window;
            Vec::new()
        };
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(0x1e1f24))
            .text_color(rgb(0xf2f2f2))
            .child(
                div()
                    .h(px(TOP_BAR))
                    .flex_none()
                    .flex()
                    .items_center()
                    .px_3()
                    .bg(rgb(0x2a2c33))
                    .child(
                        div()
                            .text_sm()
                            .child("S3 · kabuk ve altı sohbet, bölme başına bir web görünümü"),
                    ),
            )
            .children(panes)
    }
}

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 10_000.0).round() / 10.0
}

struct Driver {
    args: Args,
    hosts: Hosts,
    ctl: Arc<Mutex<Controller>>,
    pages: Arc<Pages>,
    layout: Layout,
    exec: BackgroundExecutor,
    checks: Vec<Value>,
}

impl Driver {
    fn check(&mut self, name: impl Into<String>, pass: bool, detail: Value) {
        let name = name.into();
        emit(
            "check",
            json!({ "name": name, "pass": pass, "detail": detail }),
        );
        self.checks
            .push(json!({ "name": name, "pass": pass, "detail": detail }));
    }

    /// Posts the streamed updates that are due. The lock is let go before the engine is called.
    fn tick(&self) {
        let due = self.ctl.lock().unwrap().tick(Instant::now());
        for (id, script) in due {
            self.hosts.post(id, script);
        }
        // A hidden macOS window gets no frames of its own.
        #[cfg(target_os = "macos")]
        self.hosts.pump();
        // macOS: a web view that never started is made anew (`Hosts::remake_dead`).
        #[cfg(target_os = "macos")]
        self.hosts.remake_dead();
    }

    async fn pause(&self, d: Duration) {
        let end = Instant::now() + d;
        while Instant::now() < end {
            self.tick();
            self.exec.timer(Duration::from_millis(4)).await;
        }
    }

    /// Waits until `done` holds, at most `limit`, keeping the streams going meanwhile.
    async fn until(&self, limit: Duration, done: impl Fn(&Controller) -> bool) -> bool {
        let end = Instant::now() + limit;
        loop {
            self.tick();
            if done(&self.ctl.lock().unwrap()) {
                return true;
            }
            if Instant::now() >= end {
                return false;
            }
            self.exec.timer(Duration::from_millis(4)).await;
        }
    }

    fn feed(&self, i: usize, items: usize, turns: usize) -> Feed {
        let prefix = format!("s{i}");
        let mut feed = Feed::new(self.pages.chat_meta(i), 1000 + i as u64, &prefix, items);
        if turns > 0 {
            feed = feed.with_stream(1000 + i as u64, &prefix, turns);
        }
        feed
    }

    /// Creates chat island `id` in its pane. The returned instant is the start of its clock.
    fn create_chat(&self, id: usize, feed: Feed) -> Result<Instant, String> {
        let now = Instant::now();
        let url = {
            let mut ctl = self.ctl.lock().unwrap();
            ctl.add(id, Kind::Chat, Some(feed), vec![], now);
            ctl.start_url(Kind::Chat, "/index.html")
        };
        self.hosts.create(id, url, self.layout.chat(id))?;
        Ok(now)
    }

    fn create_shell(&self) -> Result<Instant, String> {
        let now = Instant::now();
        let url = {
            let mut ctl = self.ctl.lock().unwrap();
            let origin = ctl.origin(Kind::Shell);
            let first = self
                .pages
                .shell_states(&origin, now_ms())
                .into_iter()
                .take(1)
                .collect();
            ctl.add(SHELL, Kind::Shell, None, first, now);
            ctl.start_url(Kind::Shell, "/index.html")
        };
        self.hosts.create(SHELL, url, self.layout.shell())?;
        Ok(now)
    }

    fn destroy(&self, id: usize) -> bool {
        let done = self.hosts.destroy(id);
        self.ctl.lock().unwrap().remove(id);
        done
    }

    /// A host → page request and its `ok` reply's body, with the instant it arrived.
    async fn request(
        &self,
        id: usize,
        t: &str,
        b: Value,
        limit: Duration,
    ) -> Result<(Instant, Value), String> {
        let (request, script) = self
            .ctl
            .lock()
            .unwrap()
            .request(id, t, b)
            .ok_or_else(|| format!("no island {id}"))?;
        self.hosts.post(id, script);
        let got = self
            .until(limit, |ctl| {
                ctl.islands
                    .get(&id)
                    .is_some_and(|i| i.replies.contains_key(&request))
            })
            .await;
        if !got {
            return Err(format!(
                "island {id}: no reply to {t} in {} ms",
                limit.as_millis()
            ));
        }
        let (at, env) = self
            .ctl
            .lock()
            .unwrap()
            .take_reply(id, request)
            .ok_or("reply vanished")?;
        if env.ok != Some(true) {
            return Err(format!("island {id}: {t} failed: {:?}", env.err));
        }
        Ok((at, env.b.unwrap_or(Value::Null)))
    }

    async fn rendered(&self, ids: &[usize], limit: Duration) -> bool {
        self.until(limit, |ctl| {
            ids.iter().all(|id| {
                ctl.islands
                    .get(id)
                    .is_some_and(|i| i.times.rendered.is_some())
            })
        })
        .await
    }

    fn times(&self, id: usize) -> Value {
        self.ctl
            .lock()
            .unwrap()
            .islands
            .get(&id)
            .map_or(Value::Null, times_json)
    }

    /// Creates the six chats (each `items` long, `turns` turns to stream later) and waits
    /// until every one has drawn its chat.
    async fn six_chats(&mut self, items: usize, turns: usize) -> Result<(), String> {
        for i in 0..CHATS {
            self.create_chat(i, self.feed(i, items, turns))?;
        }
        let ids: Vec<usize> = (0..CHATS).collect();
        let ok = self.rendered(&ids, Duration::from_secs(90)).await;
        let detail: Vec<Value> = ids.iter().map(|i| self.times(*i)).collect();
        self.check("six chat islands drew their chats", ok, json!(detail));
        if ok {
            Ok(())
        } else {
            Err("not every chat page drew its chat".into())
        }
    }

    // ---- UI-S3.1 ----

    async fn render(&mut self) -> Result<Value, String> {
        self.create_shell()?;
        for i in 0..CHATS {
            let mut feed = self.feed(i, CHAT_ITEMS, 0);
            if i == 0 {
                // One item of every kind the page can paint, at the end where it is drawn.
                feed.items.extend(self.pages.all_kinds());
            }
            self.create_chat(i, feed)?;
        }
        let chats: Vec<usize> = (0..CHATS).collect();
        let drew = self.rendered(&chats, Duration::from_secs(90)).await;
        let shell_loaded = self
            .until(Duration::from_secs(60), |ctl| {
                ctl.islands
                    .get(&SHELL)
                    .is_some_and(|i| i.times.loaded.is_some())
            })
            .await;
        self.check(
            "every chat page drew its chat",
            drew,
            json!(chats.iter().map(|i| self.times(*i)).collect::<Vec<_>>()),
        );
        self.check(
            "the shell page ran its scripts",
            shell_loaded,
            self.times(SHELL),
        );

        // The shell: every area, page and panel it draws from a state message, one by one.
        let mut shell_steps = Vec::new();
        if shell_loaded {
            let origin = {
                let ctl = self.ctl.lock().unwrap();
                ctl.origin(Kind::Shell)
            };
            let mut seen = 0usize;
            for (n, state) in self
                .pages
                .shell_states(&origin, now_ms())
                .into_iter()
                .enumerate()
            {
                let label = format!(
                    "{}{}{}",
                    state["area"].as_str().unwrap_or("?"),
                    state["page"]
                        .as_str()
                        .map(|p| format!(" page {p}"))
                        .unwrap_or_default(),
                    state["panel"]
                        .as_str()
                        .map(|p| format!(" panel {p}"))
                        .unwrap_or_default(),
                );
                if n > 0 {
                    let script = self.ctl.lock().unwrap().event("shell.state", state);
                    self.hosts.post(SHELL, script);
                }
                let painted = self
                    .request(
                        SHELL,
                        "probe.painted",
                        json!({ "mark": n }),
                        Duration::from_secs(10),
                    )
                    .await;
                let report = self
                    .request(SHELL, "probe.report", json!({}), Duration::from_secs(10))
                    .await;
                let (nodes, notes) = match &report {
                    // What the page drew for this state (a loading state has no text).
                    Ok((_, r)) => (
                        r["drawn_nodes"].as_u64().unwrap_or(0),
                        r["notes"].as_array().cloned().unwrap_or_default(),
                    ),
                    Err(_) => (0, vec![]),
                };
                let new: Vec<Value> = notes.iter().skip(seen).cloned().collect();
                seen = notes.len();
                shell_steps.push(json!({
                    "n": n, "state": label, "painted": painted.is_ok(), "nodes": nodes, "new_notes": new,
                }));
            }
            let drawn = shell_steps
                .iter()
                .filter(|s| s["painted"] == true && s["nodes"].as_u64() >= Some(5))
                .count();
            self.check(
                "the shell drew every state it was sent",
                drawn == shell_steps.len() && drawn > 0,
                json!({ "states": shell_steps.len(), "drawn": drawn }),
            );
        }

        let mut islands = Vec::new();
        let mut ids = chats.clone();
        ids.push(SHELL);
        for id in ids {
            let name = if id == SHELL {
                "shell".to_string()
            } else {
                format!("chat {id}")
            };
            let report = self
                .request(id, "probe.report", json!({}), Duration::from_secs(15))
                .await;
            let Ok((_, report)) = report else {
                self.check(
                    format!("{name}: the page answered"),
                    false,
                    json!(report.err()),
                );
                continue;
            };
            let notes = report["notes"].as_array().cloned().unwrap_or_default();
            let kind = |n: &Value| n["kind"].as_str().unwrap_or("").to_string();
            let broken: Vec<&Value> = notes
                .iter()
                .filter(|n| SCRIPT_ERRORS.contains(&kind(n).as_str()))
                .collect();
            let blocked: Vec<&Value> = notes.iter().filter(|n| kind(n) == "csp").collect();
            if self.args.style_attr {
                // With style attributes allowed, a console has nothing to show.
                self.check(
                    format!("{name}: nothing a console would show as an error"),
                    broken.is_empty() && blocked.is_empty(),
                    json!({ "script_errors": broken.len(), "csp_reports": blocked.len(),
                            "first": broken.iter().chain(&blocked).take(8).collect::<Vec<_>>() }),
                );
            } else {
                // With the plan's CSP as it is: no script may fail, and the only thing the
                // policy may have to stop is a style attribute (the report lists where).
                self.check(
                    format!("{name}: no script error, failed resource or unhandled rejection"),
                    broken.is_empty(),
                    json!({ "errors": broken.len(), "first": broken.iter().take(8).collect::<Vec<_>>() }),
                );
                let other: Vec<&&Value> = blocked
                    .iter()
                    .filter(|n| {
                        !n["msg"]
                            .as_str()
                            .unwrap_or("")
                            .starts_with("style-src-attr ")
                    })
                    .collect();
                self.check(
                    format!("{name}: the CSP stopped nothing but style attributes"),
                    other.is_empty(),
                    json!({ "style_attributes_blocked": blocked.len() - other.len(),
                            "other": other.iter().take(8).collect::<Vec<_>>() }),
                );
            }
            let sheets = report["sheets"].as_array().cloned().unwrap_or_default();
            let styled = !sheets.is_empty()
                && sheets.len() as u64 == report["links"].as_u64().unwrap_or(0)
                && sheets.iter().all(|n| n.as_i64() > Some(0));
            let on_origin = {
                let ctl = self.ctl.lock().unwrap();
                let kind = if id == SHELL { Kind::Shell } else { Kind::Chat };
                report["origin"].as_str() == Some(ctl.origin(kind).as_str())
            };
            self.check(
                format!("{name}: top document on its own origin, secure context, style sheets applied"),
                on_origin && report["top"] == true && report["secure"] == true && styled,
                json!({ "origin": report["origin"], "top": report["top"], "secure": report["secure"], "style_sheet_rules": report["sheets"] }),
            );
            // A condition of the `.localhost` origin (plan/13): islands set no cookies. An
            // engine that refuses the page its cookies altogether answers with an error.
            let cookies = report["cookies"].as_str();
            self.check(
                format!("{name}: the page has no cookie"),
                cookies.is_some_and(|c| c.is_empty() || c.starts_with("error:")),
                json!({ "document_cookie": report["cookies"] }),
            );
            if id != SHELL {
                let want = if id == 0 { 200 } else { 200.min(CHAT_ITEMS) };
                let drawn = report["log_items"].as_u64().unwrap_or(0) as usize;
                self.check(
                    format!("{name}: the last 200 items are in the page"),
                    drawn == want && report["composer"]["disabled"] == false,
                    json!({ "log_items": drawn, "composer": report["composer"], "nodes": report["nodes"] }),
                );
            }
            let (counts, refused, foreign, denied, from_page) = {
                let ctl = self.ctl.lock().unwrap();
                let island = &ctl.islands[&id];
                let c = &island.session.counts;
                let refused = c.too_large
                    + c.rate_limited
                    + c.bad_json
                    + c.bad_version
                    + c.bad_type
                    + c.bad_shape
                    + c.denied
                    + c.unknown_type
                    + c.bad_body
                    + c.stray_replies
                    + c.foreign_origin;
                (
                    json!(c),
                    refused,
                    island.foreign,
                    island.denied_navigations.clone(),
                    json!(island.from_page),
                )
            };
            self.check(
                format!("{name}: the bridge refused none of the page's messages"),
                refused == 0 && foreign == 0,
                json!({ "counts": counts }),
            );
            islands.push(json!({
                "island": name, "times": self.times(id), "report": report,
                "from_page": from_page, "denied_navigations": denied,
            }));
        }
        Ok(json!({ "islands": islands, "shell_states": shell_steps, "chat_items": CHAT_ITEMS }))
    }

    // ---- UI-S3.2 ----

    async fn stream(&mut self) -> Result<Value, String> {
        self.six_chats(CHAT_ITEMS, 2).await?;
        self.pause(Duration::from_millis(500)).await;
        let planned: Vec<(usize, Duration)> = {
            let ctl = self.ctl.lock().unwrap();
            (0..CHATS)
                .map(|i| {
                    let feed = ctl.islands[&i].feed.as_ref().unwrap();
                    (feed.planned_updates(), feed.planned())
                })
                .collect()
        };
        let longest = planned.iter().map(|p| p.1).max().unwrap_or_default();
        // The pages count their own animation frames while the chats stream.
        let mut frame_requests = Vec::new();
        for i in 0..CHATS {
            let asked = self.ctl.lock().unwrap().request(
                i,
                "probe.frames",
                json!({ "ms": longest.as_millis() as u64 }),
            );
            if let Some((request, script)) = asked {
                self.hosts.post(i, script);
                frame_requests.push((i, request));
            }
        }
        let started = Instant::now();
        for i in 0..CHATS {
            // Six agents do not start in the same frame.
            self.pause(Duration::from_millis(150)).await;
            if let Some(feed) = self
                .ctl
                .lock()
                .unwrap()
                .islands
                .get_mut(&i)
                .and_then(|x| x.feed.as_mut())
            {
                feed.start(Instant::now());
            }
        }
        let finished = self
            .until(longest + Duration::from_secs(30), |ctl| {
                (0..CHATS).all(|i| ctl.islands[&i].feed.as_ref().is_some_and(Feed::finished))
            })
            .await;
        let took = started.elapsed();
        // The last answers are still on their way; a page that fell behind gets a minute to
        // work through what it was sent (how far behind it was is in the lag numbers).
        let settle = Instant::now();
        self.until(Duration::from_secs(60), |ctl| {
            (0..CHATS).all(|i| {
                let island = &ctl.islands[&i];
                island.acks.len() > island.feed.as_ref().map_or(0, |f| f.sent.len())
            })
        })
        .await;
        let settled = settle.elapsed();
        self.check(
            "six chats streamed to the end",
            finished,
            json!({ "ms": ms(took), "planned_ms": ms(longest), "answers_after_ms": ms(settled) }),
        );
        let mut frames = std::collections::HashMap::new();
        for (i, request) in frame_requests {
            self.until(Duration::from_secs(5), |ctl| {
                ctl.islands[&i].replies.contains_key(&request)
            })
            .await;
            if let Some((_, env)) = self.ctl.lock().unwrap().take_reply(i, request) {
                frames.insert(i, env.b.unwrap_or(Value::Null));
            }
        }
        let mut chats = Vec::new();
        for i in 0..CHATS {
            let (sent, dropped, acked, lags, page_ms, in_order, chars) = {
                let ctl = self.ctl.lock().unwrap();
                let island = &ctl.islands[&i];
                let feed = island.feed.as_ref().unwrap();
                // The first ack answers the whole chat; the rest answer streamed updates.
                let stream: Vec<_> = island.acks.iter().skip(1).collect();
                let lags: Vec<f64> = stream.iter().map(|a| ms(a.lag)).collect();
                let page: Vec<f64> = stream.iter().map(|a| a.page_ms).collect();
                let in_order = stream.windows(2).all(|w| w[1].seq > w[0].seq);
                let chars: usize = feed
                    .items
                    .iter()
                    .filter(|x| x["id"].as_str().is_some_and(|id| id.contains("-live-")))
                    .filter_map(|x| x["text"].as_str())
                    .map(|t| t.chars().count())
                    .sum();
                (
                    feed.sent.len(),
                    feed.dropped,
                    stream.len(),
                    lags,
                    page,
                    in_order,
                    chars,
                )
            };
            let (planned_updates, planned_time) = planned[i];
            // A late tick merges two slots into one update (v2's own timer does the same under
            // load), so a busy runner sends fewer, larger updates; far fewer is not v2's rate.
            let on_rate = sent * 10 >= planned_updates * 7;
            self.check(
                format!("chat {i}: every streamed update reached the page, in order"),
                acked == sent + dropped as usize && dropped == 0 && in_order && sent > 0,
                json!({ "sent": sent, "applied": acked, "left_out": dropped }),
            );
            chats.push(json!({
                "chat": i, "updates_sent": sent, "updates_planned": planned_updates,
                "planned_ms": ms(planned_time), "streamed_chars": chars,
                "chars_per_second": (chars as f64 / planned_time.as_secs_f64()).round(),
                "apply_lag_ms": stats::spread(&lags), "page_handler_ms": stats::spread(&page_ms),
                // The host itself sent at v2's rate (a late tick merges slots; see above).
                "hub_on_rate": on_rate,
                // Kept up: the host sent at v2's rate and 95 of 100 updates were on the page
                // within half a second. A result, not a check: it depends on the machine.
                "kept_up": on_rate && !lags.is_empty() && stats::spread(&lags).p95 <= KEPT_UP_MS,
                "frames": frames.get(&i).cloned().unwrap_or(Value::Null),
            }));
        }
        let kept_up = chats.iter().filter(|c| c["kept_up"] == true).count();
        Ok(json!({
            "chats": chats, "stream_ms": ms(took), "answers_after_ms": ms(settled),
            "chats_that_kept_up": kept_up, "kept_up_means_p95_lag_ms_at_most": KEPT_UP_MS,
        }))
    }

    // ---- UI-S3.4 ----

    async fn switch(&mut self) -> Result<Value, String> {
        // First island of the process: the engine starts with it.
        let mut first_paints = Vec::new();
        for i in 0..CHATS {
            self.create_chat(i, self.feed(i, CHAT_ITEMS, 0))?;
            let ok = self.rendered(&[i], Duration::from_secs(90)).await;
            let painted = self
                .request(i, "probe.painted", json!({}), Duration::from_secs(10))
                .await;
            let created = self.ctl.lock().unwrap().islands[&i].created;
            let mut t = self.times(i);
            t["painted_ms"] = painted.as_ref().map_or(Value::Null, |(at, _)| {
                json!(ms(at.saturating_duration_since(created)))
            });
            t["island"] = i.into();
            t["first_in_process"] = (i == 0).into();
            first_paints.push(t);
            if !ok {
                self.check(format!("chat {i} drew its chat"), false, self.times(i));
                return Err(format!("chat {i} did not draw"));
            }
        }
        self.check(
            "six chat islands drew their chats, one after the other",
            true,
            json!(first_paints.len()),
        );

        // Frozen → live: the pane's web view is gone; it is made again and must draw the chat
        // and take input. Five other chat islands stay live meanwhile.
        const PANE: usize = 3;
        let mut cycles = Vec::new();
        let mut all_ok = true;
        for n in 0..5 {
            self.destroy(PANE);
            self.pause(Duration::from_millis(400)).await;
            let t0 = self.create_chat(PANE, self.feed(PANE, CHAT_ITEMS, 0))?;
            let create_ms = ms(t0.elapsed());
            let drew = self.rendered(&[PANE], Duration::from_secs(60)).await;
            let painted = self
                .request(PANE, "probe.painted", json!({}), Duration::from_secs(10))
                .await;
            let typed = self
                .request(
                    PANE,
                    "probe.type",
                    json!({ "text": "merhaba" }),
                    Duration::from_secs(10),
                )
                .await;
            let ok = drew && painted.is_ok() && typed.as_ref().is_ok_and(|(_, b)| b["ok"] == true);
            all_ok &= ok;
            let mut t = self.times(PANE);
            t["cycle"] = n.into();
            t["create_call_ms"] = create_ms.into();
            t["painted_ms"] = painted.as_ref().map_or(Value::Null, |(at, _)| {
                json!(ms(at.saturating_duration_since(t0)))
            });
            t["input_ms"] = typed.as_ref().map_or(Value::Null, |(at, _)| {
                json!(ms(at.saturating_duration_since(t0)))
            });
            t["ok"] = ok.into();
            cycles.push(t);
        }
        self.check(
            "frozen to live five times: the chat was drawn and the composer took text",
            all_ok,
            json!(cycles.len()),
        );
        let live: Vec<f64> = cycles
            .iter()
            .filter_map(|c| c["input_ms"].as_f64())
            .collect();

        // Hidden → shown: the web view is kept (the warm state) and only shown again.
        let mut shows = Vec::new();
        for _ in 0..5 {
            self.hosts.set_visible(PANE, false);
            self.pause(Duration::from_millis(500)).await;
            let t0 = Instant::now();
            self.hosts.set_visible(PANE, true);
            if let Ok((at, _)) = self
                .request(PANE, "probe.painted", json!({}), Duration::from_secs(10))
                .await
            {
                shows.push(ms(at.saturating_duration_since(t0)));
            }
        }
        self.check(
            "hidden to shown five times: the page drew frames again",
            shows.len() == 5,
            json!(shows),
        );
        Ok(json!({
            "first_paint": first_paints, "frozen_to_live": cycles,
            "frozen_to_live_ms": stats::spread(&live), "hidden_to_shown_ms": stats::spread(&shows),
            "budget_b2_ms": 500, "chat_items": CHAT_ITEMS,
        }))
    }

    // ---- UI-S3.5 ----

    async fn scroll(&mut self) -> Result<Value, String> {
        let items = if mutate::on(Fault::ShortChat) {
            150
        } else {
            LONG_CHAT_ITEMS
        };
        // Five ordinary chats stay live next to the long one.
        for i in 1..CHATS {
            self.create_chat(i, self.feed(i, CHAT_ITEMS, 0))?;
        }
        let t0 = self.create_chat(0, self.feed(0, items, 0))?;
        let ids: Vec<usize> = (0..CHATS).collect();
        let drew = self.rendered(&ids, Duration::from_secs(120)).await;
        // Every island's times, not only the long chat's: the one that did not draw may be
        // any of the six, and an island that never started has only its life to show.
        let detail: Vec<Value> = ids.iter().map(|i| self.times(*i)).collect();
        self.check("the long chat and five others drew", drew, json!(detail));
        if !drew {
            let missing = self.ctl.lock().unwrap().not_drawn(&ids);
            return Err(format!("these chats did not draw: {missing:?}"));
        }
        let update_bytes = {
            let mut ctl = self.ctl.lock().unwrap();
            let feed = ctl
                .islands
                .get_mut(&0)
                .and_then(|i| i.feed.as_mut())
                .unwrap();
            feed.full().map_or(0, |u| u.to_string().len())
        };
        let first_draw = self.times(0);
        let painted = self
            .request(0, "probe.painted", json!({}), Duration::from_secs(10))
            .await;
        let idle = self
            .request(
                0,
                "probe.frames",
                json!({ "ms": 2000 }),
                Duration::from_secs(10),
            )
            .await
            .map(|r| r.1);
        let result = self
            .request(
                0,
                "probe.scroll",
                json!({ "pxPerSecond": 3000, "passMs": 20_000, "loadMs": 150_000 }),
                Duration::from_secs(240),
            )
            .await
            .map(|r| r.1)?;
        let moved = |pass: &Value| {
            pass["travelled_px"].as_u64() > Some(10_000) && pass["frames"].as_u64() >= Some(10)
        };
        self.check(
            "scrolled the chat for 20 s with its last items drawn, and for 20 s with all of it drawn",
            moved(&result["tail"]) && moved(&result["whole"]),
            json!({ "tail_px": result["tail"]["travelled_px"], "whole_px": result["whole"]["travelled_px"],
                    "tail_frames": result["tail"]["frames"], "whole_frames": result["whole"]["frames"] }),
        );
        self.check(
            "going to the top of the 5,000-item chat drew it all: every item was drawn",
            result["load_all"]["settled"] == true
                && result["drawn_after"].as_u64() == Some(LONG_CHAT_ITEMS as u64),
            json!({ "load_all": result["load_all"], "drawn_after": result["drawn_after"] }),
        );
        let report = self
            .request(0, "probe.report", json!({}), Duration::from_secs(15))
            .await
            .map(|r| r.1);
        Ok(json!({
            "items": items, "full_update_bytes": update_bytes, "first_draw": first_draw,
            "painted_ms": painted.as_ref().map_or(Value::Null, |(at, _)| json!(ms(at.saturating_duration_since(t0)))),
            "idle_frames": idle.unwrap_or(Value::Null), "scroll": result,
            "after": report.unwrap_or(Value::Null),
            "budget_b8": "0 dropped frames at 120 Hz on R-mac",
        }))
    }

    // ---- UI-S3.3 and chats-5 ----

    fn sample(&self) -> Sample {
        let mut sample = mem::sample();
        if mutate::on(Fault::BlindSampler) {
            sample.procs.retain(|p| p.role == mem::Role::App);
        }
        sample
    }

    async fn memory(&mut self) -> Result<Value, String> {
        let mut steps: Vec<Value> = Vec::new();
        self.pause(Duration::from_secs(2)).await;
        let mut last = self.sample();
        let base = last.clone();
        steps.push(
            json!({ "step": "window only", "memory": last.summary(), "processes": last.procs }),
        );
        let mut own: Vec<Value> = Vec::new();
        let mut chats5 = Value::Null;
        let mut six = Value::Null;
        for i in 0..CHATS {
            self.create_chat(i, self.feed(i, self.args.chat_items, 1))?;
            if !self.rendered(&[i], Duration::from_secs(90)).await {
                self.check(format!("chat {i} drew its chat"), false, self.times(i));
                return Err(format!("chat {i} did not draw"));
            }
            self.pause(self.args.settle).await;
            let now = self.sample();
            let new = mem::new_since(&last, &now);
            let new_kb: u64 = now
                .procs
                .iter()
                .filter(|p| new.contains(&p.pid))
                .map(|p| p.kb)
                .sum();
            own.push(json!({ "chat": i, "new_web_processes": new, "their_mb": mb(new_kb),
                             "total_grew_mb": mb_signed(now.total_kb() as i64 - last.total_kb() as i64) }));
            steps.push(
                json!({ "step": format!("{} chat island(s)", i + 1), "memory": now.summary(),
                               "new_web_processes": new, "processes": now.procs }),
            );
            if i == CHATS - 1 {
                six = now.summary();
            }
            last = now;
            if i == 4 {
                // chats-5 (plan/09): five awake chats, each takes one streamed turn, then the
                // state is held and sampled.
                for c in 0..5 {
                    if let Some(feed) = self
                        .ctl
                        .lock()
                        .unwrap()
                        .islands
                        .get_mut(&c)
                        .and_then(|x| x.feed.as_mut())
                    {
                        feed.start(Instant::now());
                    }
                }
                let done = self
                    .until(Duration::from_secs(120), |ctl| {
                        (0..5).all(|c| ctl.islands[&c].feed.as_ref().is_some_and(Feed::finished))
                    })
                    .await;
                let streamed = self.sample();
                self.pause(self.args.steady).await;
                let steady = self.sample();
                chats5 = json!({
                    "streams_finished": done, "right_after_streaming": streamed.summary(),
                    "steady": steady.summary(), "steady_ms": self.args.steady.as_millis() as u64,
                    "processes": steady.procs,
                    "budget": { "b14_total_mb": 400, "app_mb": 110, "islands_mb": 195, "hub_mb": 70, "mcp_mb": 25 },
                    "not_in_this_process_tree": ["hub", "faustian-mcp", "agent CLIs"],
                });
                steps.push(json!({ "step": "chats-5 steady", "memory": steady.summary() }));
                last = steady;
            }
        }
        self.create_shell()?;
        let shell_loaded = self
            .until(Duration::from_secs(60), |ctl| {
                ctl.islands
                    .get(&SHELL)
                    .is_some_and(|i| i.times.loaded.is_some())
            })
            .await;
        self.pause(self.args.settle).await;
        let with_shell = self.sample();
        steps.push(json!({ "step": "six chats and the shell", "memory": with_shell.summary(),
                           "new_web_processes": mem::new_since(&last, &with_shell), "shell_loaded": shell_loaded,
                           "processes": with_shell.procs }));
        // Warm: three panes hidden, with the engine's low memory level where it has one
        // (WebView2). What comes back while the web views are kept?
        let mut low = 0;
        for id in [3, 4, 5] {
            self.hosts.set_visible(id, false);
            low += usize::from(self.hosts.set_memory_low(id, true));
        }
        self.pause(self.args.settle * 2).await;
        let warm = self.sample();
        steps.push(
            json!({ "step": "three chats warm (hidden)", "memory": warm.summary(),
                           "low_memory_level_set": low, "processes": warm.procs }),
        );
        // Frozen: the same three panes' web views destroyed.
        for id in [3, 4, 5] {
            self.destroy(id);
        }
        self.pause(self.args.settle).await;
        let frozen = self.sample();
        steps.push(
            json!({ "step": "three chats frozen (web views destroyed)", "memory": frozen.summary(),
                           "processes": frozen.procs }),
        );

        let web_seen = with_shell.count(mem::Role::Web);
        self.check(
            "the sampler sees the engine's processes",
            web_seen >= 1 && with_shell.engine_kb() > 0 && base.role_kb(mem::Role::App) > 0,
            json!({ "web_processes": web_seen, "engine_mb": mb(with_shell.engine_kb()) }),
        );
        self.check(
            format!("every process was measured as {}, none with a fallback", mem::METRIC),
            [&base, &with_shell, &warm, &frozen]
                .iter()
                .all(|s| s.in_the_platforms_metric()),
            json!({ "window_only": base.summary()["metrics"], "six_and_shell": with_shell.summary()["metrics"],
                    "warm": warm.summary()["metrics"], "frozen": frozen.summary()["metrics"] }),
        );
        self.check(
            // Whether it falls again when web views are destroyed is a result, not a check: a
            // shared web process may keep what it took.
            "memory grew when islands were added",
            with_shell.engine_kb() > 0 && with_shell.total_kb() > base.total_kb(),
            json!({ "window_only_mb": mb(base.total_kb()), "six_and_shell_mb": mb(with_shell.total_kb()),
                    "after_freeze_mb": mb(frozen.total_kb()) }),
        );
        let attributed = own
            .iter()
            .filter(|o| {
                o["new_web_processes"]
                    .as_array()
                    .is_some_and(|a| a.len() == 1)
            })
            .count();
        Ok(json!({
            "sharing": if self.args.shared { "shared" } else { "separate" },
            "settle_ms": self.args.settle.as_millis() as u64, "steps": steps, "per_chat": own,
            "chats_with_exactly_one_new_web_process": attributed, "chats5": chats5, "six_chats": six,
            "chat_items": self.args.chat_items,
        }))
    }

    // ---- the origin experiment ----

    async fn origin(&mut self) -> Result<Value, String> {
        // Three islands, kept alive together so that they could see each other's cookies if
        // the engine let them: a chat island, a shell island, then a second chat island.
        // Each page says where it is, reports the cookies it finds, and sets its own: for
        // its host and for every parent domain of it (`<kind>.localhost`, `localhost`).
        let plan = [(0, Kind::Chat), (1, Kind::Shell), (2, Kind::Chat)];
        let mode = self.args.origin_mode;
        let platform = platform();
        let mut rows = Vec::new();
        for (id, kind) in plan {
            let now = Instant::now();
            let (url, expected) = {
                let mut ctl = self.ctl.lock().unwrap();
                ctl.add(id, kind, None, vec![], now);
                (ctl.start_url(kind, mode.page()), ctl.origin(kind))
            };
            self.hosts.create(id, url.clone(), self.layout.chat(id))?;
            let answered = self
                .until(Duration::from_secs(40), |ctl| {
                    ctl.islands[&id].last.contains_key("probe.origin")
                })
                .await;
            let (hello, result, foreign) = {
                let ctl = self.ctl.lock().unwrap();
                let island = &ctl.islands[&id];
                (
                    island.times.hello.map(ms),
                    island.last.get("probe.origin").cloned(),
                    island.foreign,
                )
            };
            let result = result.unwrap_or(Value::Null);
            // With the island CSP the page may not fetch at all (`connect-src 'none'`); the
            // page itself and its scripts still came from the scheme handler.
            let file_ok =
                mode == OriginMode::Strict || result["own_file"]["outcome"] == "status 200";
            let good = answered
                && result["origin"].as_str() == Some(expected.as_str())
                && result["secure"] == true
                && foreign == 0
                && file_ok;
            if id < 2 {
                self.check(
                    format!("origin {expected}: the page loads from the scheme handler in a secure context"),
                    good,
                    json!({ "hello_ms": hello, "result": result }),
                );
            }
            // Only WebView2 has a host name the page could open a socket to.
            if id < 2 && mode == OriginMode::Strict && platform == Platform::Win {
                let stopped = result["csp"].as_array().is_some_and(|notes| {
                    notes
                        .iter()
                        .any(|n| n.as_str().is_some_and(|n| n.starts_with("connect-src ")))
                });
                self.check(
                    format!("origin {expected}: the island CSP stops a WebSocket to the island's own host"),
                    stopped && result["own_socket"]["outcome"] != "open",
                    json!({ "own_socket": result["own_socket"], "csp_reports": result["csp"] }),
                );
            }
            rows.push(json!({
                "island": id, "kind": kind.name(), "start_url": url, "expected_origin": expected,
                "works": good, "hello_ms": hello, "messages_from_another_origin": foreign,
                "page": result,
            }));
        }
        // Cookies. A probe cookie's value is the kind that set it.
        let found = |n: usize| {
            rows[n]["page"]["cookies_before"]
                .as_str()
                .map(str::to_string)
        };
        let (shell_found, second_chat_found) = (found(1), found(2));
        let leaked = shell_found
            .as_deref()
            .is_none_or(|c| has_probe_cookie_of(c, "chat"))
            || second_chat_found
                .as_deref()
                .is_none_or(|c| has_probe_cookie_of(c, "shell"));
        self.check(
            "a cookie set by one island kind is not readable by another kind",
            !leaked,
            json!({ "shell_island_found": shell_found, "second_chat_island_found": second_chat_found }),
        );
        // Whether that check could have seen a leak at all: a second island of the SAME kind
        // must find the first one's cookie. Without it "not readable" would only mean that
        // nothing is kept.
        let same_kind = second_chat_found
            .as_deref()
            .is_some_and(|c| has_probe_cookie_of(c, "chat"));
        if platform == Platform::Win {
            self.check(
                "the cookie test can see cookies: a second chat island reads the first one's",
                same_kind,
                json!({ "second_chat_island_found": second_chat_found }),
            );
        }
        let kept = rows[0]["page"]["cookies_after"].as_str().unwrap_or("");
        let cookies = json!({
            "first_chat_island_tried": rows[0]["page"]["cookies_tried"],
            // What the engine kept of them (read back right after setting).
            "first_chat_island_kept": kept,
            "kept_for_parent_domain_localhost": kept.contains("s3probe_dom_localhost="),
            "shell_island_found": shell_found,
            "second_chat_island_found": second_chat_found,
            "same_kind_shares_cookies": same_kind,
        });
        for (id, _) in plan {
            self.destroy(id);
        }
        Ok(json!({
            "mode": mode.name(), "control_host": crate::pages::CONTROL_HOST,
            "planted_host": (mode == OriginMode::Planted).then_some(crate::pages::PLANTED_HOST),
            "islands": rows, "cookies": cookies,
        }))
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn mb(kb: u64) -> f64 {
    (kb as f64 / 102.4).round() / 10.0
}

fn mb_signed(kb: i64) -> f64 {
    (kb as f64 / 102.4).round() / 10.0
}

fn times_json(island: &Island) -> Value {
    let t = &island.times;
    json!({
        "hello_ms": t.hello.map(ms),
        "sys_ready_ms": t.ready.map(|r| ms(r.0)),
        "page_first_paint_ms": t.ready.map(|r| (r.1 * 10.0).round() / 10.0),
        "scripts_ran_ms": t.loaded.map(ms),
        "chat_asked_ms": t.asked.map(ms),
        "chat_drawn_ms": t.rendered.as_ref().map(|r| ms(r.0)),
        "page_draw_ms": t.rendered.as_ref().map(|r| r.1["ms"].clone()),
        "items": t.rendered.as_ref().map(|r| r.1["items"].clone()),
        "items_drawn": t.rendered.as_ref().map(|r| r.1["drawn"].clone()),
        // What the engine did for the island, in order: an island that never said hello
        // still shows whether its page was asked for, loaded, or lost its process.
        "life": island.life.iter().map(|(at, what)| json!([ms(*at), what])).collect::<Vec<_>>(),
        "life_dropped": island.life_dropped,
        // How often the host loaded the page again (a page that did not start in time, or
        // whose web content process ended). Never silent: each time is in `life` too.
        "restarts": island.restarts,
        // How often the host made the web view anew because loading again did not help.
        "remade": island.remade,
    })
}

fn platform() -> Platform {
    Platform::current()
}

#[cfg(target_os = "linux")]
fn application(_hidden: bool) -> gpui::Application {
    // Islands are X11 child windows: on a Wayland session the app runs through XWayland
    // (plan/03 §5.4, as the S1 Linux host does).
    gpui_platform::linux(gpui::WindowingModes::X11)
}

#[cfg(windows)]
fn application(_hidden: bool) -> gpui::Application {
    gpui_platform::application()
}

#[cfg(target_os = "macos")]
fn application(hidden: bool) -> gpui::Application {
    let app = gpui_platform::application();
    if hidden {
        // A desk machine (RULES.md UPDATE 2): no Dock icon, no activation, no shown window.
        app.with_windowing(gpui::WindowingRequest::Headless)
    } else {
        app
    }
}

#[cfg(target_os = "linux")]
fn hosts(
    window: &Window,
    ctl: Arc<Mutex<Controller>>,
    serve: Serve,
    shared: bool,
) -> Result<Hosts, String> {
    match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Xcb(h)) => Ok(Hosts::new(h.window.get(), ctl, serve, shared)),
        other => Err(format!("not an X11 window: {other:?}")),
    }
}

#[cfg(windows)]
fn hosts(
    window: &Window,
    ctl: Arc<Mutex<Controller>>,
    serve: Serve,
    shared: bool,
) -> Result<Hosts, String> {
    match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => Ok(Hosts::new(h.hwnd, ctl, serve, shared)),
        other => Err(format!("not a Win32 window: {other:?}")),
    }
}

/// The island host of this OS for `window`.
#[cfg(any(target_os = "linux", windows))]
fn make_hosts(
    window: gpui::WindowHandle<Bar>,
    cx: &mut AsyncApp,
    ctl: Arc<Mutex<Controller>>,
    serve: Serve,
    args: &Args,
) -> Result<Hosts, String> {
    window
        .update(cx, |_, window, _| hosts(window, ctl, serve, args.shared))
        .map_err(|e| e.to_string())?
}

/// The island host of this OS for `window`. On macOS the islands are GPUI native views of
/// the window's root view, so the host keeps the window's handle instead of a raw one.
#[cfg(target_os = "macos")]
fn make_hosts(
    window: gpui::WindowHandle<Bar>,
    cx: &mut AsyncApp,
    ctl: Arc<Mutex<Controller>>,
    serve: Serve,
    args: &Args,
) -> Result<Hosts, String> {
    Hosts::new(window, cx, ctl, serve, args.hidden)
}

/// Runs one scenario and returns the process exit code: 0 every check passed, 1 a check
/// failed, 3 it could not run.
pub fn run(args: Args) -> i32 {
    #[cfg(feature = "test-hooks")]
    if let Some(fault) = args.mutate {
        mutate::set(fault);
        eprintln!("s3-chats: fault on purpose: {}", fault.name());
    }
    let pages = match Pages::load(&args.pages, args.strings.as_deref()) {
        Ok(pages) => Arc::new(pages),
        Err(e) => {
            eprintln!("s3-chats: {e}");
            return 3;
        }
    };
    if let Err(e) = std::fs::create_dir_all(&args.out) {
        eprintln!("s3-chats: cannot create {}: {e}", args.out.display());
        return 3;
    }
    let mut controller = Controller::new(platform());
    controller.verbose = args.verbose;
    let ctl = Arc::new(Mutex::new(controller));
    let serve: Serve = {
        let pages = pages.clone();
        let serving = if args.scenario == Scenario::Origin {
            Serving::Experiment
        } else if args.style_attr {
            Serving::StyleAttr
        } else {
            Serving::Plan
        };
        let platform = platform();
        Arc::new(move |url: &str| -> http::Response<Cow<'static, [u8]>> {
            pages.respond(url, platform, serving)
        })
    };
    let started = Instant::now();
    // macOS: other apps' WebKit processes exist already; they are not this app's.
    mem::baseline();
    application(args.hidden).run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(WINDOW.0), px(WINDOW.1)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Faustian S3 denemesi".into()),
                ..Default::default()
            }),
            show: !args.hidden,
            // Never in front on a desk machine, whatever was asked (see `Args::front`).
            focus: args.front
                && !args.hidden
                && std::env::var("GITHUB_ACTIONS").is_ok_and(|v| v == "true"),
            ..Default::default()
        };
        let opened = cx.open_window(options, |_window: &mut Window, cx: &mut App| {
            cx.new(|_| Bar::default())
        });
        let exit_after = args.exit_after;
        cx.spawn(async move |cx: &mut AsyncApp| {
            cx.background_executor().timer(exit_after).await;
            emit(
                "timeout_quit",
                json!({ "ms": exit_after.as_millis() as u64 }),
            );
            // The report was not written: the run did not finish.
            std::process::exit(3);
        })
        .detach();
        cx.spawn(async move |cx: &mut AsyncApp| {
            let made = match opened.await {
                Ok(window) => window
                    .update(cx, |_, window, _| {
                        let viewport = window.viewport_size();
                        Layout {
                            width: viewport.width.into(),
                            height: viewport.height.into(),
                            scale: window.scale_factor(),
                        }
                    })
                    .map_err(|e| e.to_string())
                    .and_then(|layout| {
                        make_hosts(window, cx, ctl.clone(), serve.clone(), &args).map(|h| (h, layout))
                    }),
                Err(e) => Err(format!("window did not open: {e}")),
            };
            let (hosts, layout) = match made {
                Ok(made) => made,
                Err(e) => {
                    emit("error", json!({ "msg": e }));
                    cx.update(|cx| cx.quit());
                    return;
                }
            };
            emit(
                "window",
                json!({ "width": layout.width, "height": layout.height, "scale": layout.scale }),
            );
            let mut driver = Driver {
                args: args.clone(),
                hosts,
                ctl,
                pages: pages.clone(),
                layout,
                exec: cx.background_executor().clone(),
                checks: Vec::new(),
            };
            let result = match args.scenario {
                Scenario::Origin => driver.origin().await,
                Scenario::Render => driver.render().await,
                Scenario::Stream => driver.stream().await,
                Scenario::Switch => driver.switch().await,
                Scenario::Scroll => driver.scroll().await,
                Scenario::Memory => driver.memory().await,
            };
            let (data, error) = match result {
                Ok(data) => (data, None),
                Err(e) => (Value::Null, Some(e)),
            };
            if let Some(e) = &error {
                driver.check("the scenario ran to its end", false, json!(e));
            }
            let pass = !driver.checks.is_empty() && driver.checks.iter().all(|c| c["pass"] == true);
            let closed = driver.hosts.close_all();
            let report = json!({
                "scenario": args.scenario.name(),
                "pass": pass,
                "target": format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS),
                "platform": platform().as_str(),
                "sharing": if args.shared { "shared" } else { "separate" },
                "origins": { "chat": s1_bridge::origin::origin("chat", platform()),
                             "shell": s1_bridge::origin::origin("shell", platform()) },
                // Set by the run script for the "-nocomp" runs (WebKitGTK without accelerated
                // compositing); recorded because it changes every memory and frame number.
                "webkit_compositing_disabled": std::env::var("WEBKIT_DISABLE_COMPOSITING_MODE").is_ok_and(|v| v == "1"),
                "csp": if args.style_attr { crate::pages::style_attr_csp() } else { s1_bridge::origin::CSP.to_string() },
                "mutation": args.mutate.map(Fault::name),
                // macOS on a desk machine only: the window was never shown, so the page may
                // have had no animation frames. Such a run measures nothing.
                "hidden_window": args.hidden,
                "window": { "width": layout.width, "height": layout.height, "scale": layout.scale,
                            "chat_pane": layout.chat(0), "shell_pane": layout.shell() },
                "v2_files": pages.summary(),
                "ran_ms": started.elapsed().as_millis() as u64,
                "islands_closed": closed,
                "checks": driver.checks,
                "data": data,
            });
            let path = args.out.join("report.json");
            if let Err(e) = std::fs::write(&path, format!("{report:#}\n")) {
                eprintln!("s3-chats: cannot write {}: {e}", path.display());
            }
            emit(
                "report",
                json!({ "scenario": args.scenario.name(), "pass": pass, "path": path }),
            );
            EXIT_CODE.store(if pass { 0 } else { 1 }, Ordering::SeqCst);
            // GPUI ends a macOS app with `NSApplication terminate:`, which exits 0 whatever
            // happened (S1); the verdict has to be the exit code.
            #[cfg(target_os = "macos")]
            std::process::exit(if pass { 0 } else { 1 });
            #[cfg(not(target_os = "macos"))]
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    EXIT_CODE.load(Ordering::SeqCst)
}
