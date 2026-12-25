//! The capture thread: reads the window's pixels from the window system as fast as it can
//! while a freeze cycle runs, and keeps what each capture showed (src/frames.rs).

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Instant,
};

use s1_freeze::frames::{Capture, Layout, Seen, classify};

/// Reads the window's client area, physical pixels, BGRA.
pub trait Capturer: Send {
    fn capture(&mut self) -> Result<Capture, String>;
}

#[derive(Default)]
pub struct Log {
    pub samples: Vec<(Instant, Seen)>,
    /// Capture time, for the report.
    pub capture_us: Vec<f64>,
    /// The last live capture before the first frozen one, and that frozen one.
    pub live_before: Option<Capture>,
    pub first_frozen: Option<Capture>,
    /// The first capture that showed a flash, for the evidence folder.
    pub first_flash: Option<(Seen, Capture)>,
    /// The first capture with colours the classifier does not know.
    pub first_unknown: Option<Capture>,
    pub errors: u32,
    pub last_error: Option<String>,
}

pub struct Running {
    stop: Arc<AtomicBool>,
    handle: thread::JoinHandle<Log>,
}

impl Running {
    pub fn stop(self) -> Log {
        self.stop.store(true, Ordering::SeqCst);
        self.handle.join().unwrap_or_default()
    }
}

pub fn start(mut capturer: Box<dyn Capturer>, layout: Layout) -> Running {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let handle = thread::Builder::new()
        .name("freeze-capture".into())
        .spawn(move || {
            let mut log = Log::default();
            while !flag.load(Ordering::SeqCst) {
                let t0 = Instant::now();
                match capturer.capture() {
                    Ok(c) => {
                        let at = Instant::now();
                        log.capture_us.push((at - t0).as_secs_f64() * 1e6);
                        let seen = classify(&c, &layout);
                        if seen == Seen::Unknown && log.first_unknown.is_none() {
                            log.first_unknown = Some(c.clone());
                        }
                        if seen.is_flash() && log.first_flash.is_none() {
                            log.first_flash = Some((seen, c.clone()));
                        }
                        match seen {
                            Seen::Live if log.first_frozen.is_none() => log.live_before = Some(c),
                            Seen::Frozen if log.first_frozen.is_none() => {
                                log.first_frozen = Some(c)
                            }
                            _ => {}
                        }
                        log.samples.push((at, seen));
                    }
                    Err(e) => {
                        log.errors += 1;
                        log.last_error = Some(e);
                        thread::sleep(std::time::Duration::from_millis(5));
                    }
                }
            }
            log
        })
        .expect("spawn the capture thread");
    Running { stop, handle }
}
