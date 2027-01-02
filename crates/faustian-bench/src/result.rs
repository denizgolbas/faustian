//! The result file both drivers write (`faustian-bench --bench … --bench-out` and `bench/v2/bench.mjs`),
//! so v2 and v3 numbers sit side by side. Schema `faustian-bench/1`, documented in bench/README.md.

use serde::{Deserialize, Serialize};

pub const SCHEMA: &str = "faustian-bench/1";

/// One measured quantity with its samples and summary.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Metric {
    /// Stable id, e.g. `first_screen_ms`.
    pub id: String,
    /// Budget row in plan/09 §3, e.g. `B9`; empty when none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub budget: String,
    pub unit: String,
    pub n: usize,
    pub p50: f64,
    pub p95: f64,
    pub max: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub samples: Vec<f64>,
    /// The plan/09 gate value and whether this run met it (`p95` against the gate; lower is better).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass: Option<bool>,
}

impl Metric {
    pub fn new(id: &str, budget: &str, unit: &str, samples: Vec<f64>) -> Self {
        let s = crate::stats::Summary::of(&samples);
        let gate = crate::budgets::gate(budget, id);
        let keep = samples.len() <= 1000;
        Metric {
            id: id.into(),
            budget: budget.into(),
            unit: unit.into(),
            n: s.n,
            p50: s.p50,
            p95: s.p95,
            max: s.max,
            samples: if keep {
                samples.iter().map(|v| round3(*v)).collect()
            } else {
                Vec::new()
            },
            gate,
            pass: gate.filter(|_| s.n > 0).map(|g| s.p95 <= g),
        }
    }

    pub fn one(id: &str, budget: &str, unit: &str, value: f64) -> Self {
        Self::new(id, budget, unit, vec![value])
    }
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Machine {
    pub os: String,
    pub arch: String,
    pub cpu: String,
    pub mem_gb: f64,
    /// A free-form machine label from FAUSTIAN_REF_MACHINE (e.g. `owner-mac`), else empty.
    #[serde(default)]
    pub reference: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BenchResult {
    pub schema: String,
    pub scenario: String,
    /// `v3-headless` (this crate's stand-in target), later `v3`; `v2` from the CDP driver.
    pub target: String,
    pub version: String,
    pub machine: Machine,
    /// Unix time, seconds.
    pub started: u64,
    pub metrics: Vec<Metric>,
    #[serde(default)]
    pub notes: Vec<String>,
}

impl BenchResult {
    pub fn new(scenario: &str, target: &str) -> Self {
        BenchResult {
            schema: SCHEMA.into(),
            scenario: scenario.into(),
            target: target.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            machine: machine(),
            started: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            metrics: Vec::new(),
            notes: Vec::new(),
        }
    }

    /// False when any gated metric missed its gate.
    pub fn passed(&self) -> bool {
        self.metrics.iter().all(|m| m.pass != Some(false))
    }
}

pub fn machine() -> Machine {
    Machine {
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        cpu: cpu_name(),
        mem_gb: mem_bytes() as f64 / (1u64 << 30) as f64,
        reference: std::env::var("FAUSTIAN_REF_MACHINE").unwrap_or_default(),
    }
}

#[cfg(target_os = "macos")]
fn sysctl_str(name: &str) -> Option<String> {
    let out = std::process::Command::new("/usr/sbin/sysctl")
        .args(["-n", name])
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_owned()).filter(|s| !s.is_empty())
}

fn cpu_name() -> String {
    #[cfg(target_os = "macos")]
    {
        sysctl_str("machdep.cpu.brand_string").unwrap_or_default()
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/cpuinfo")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("model name"))?
                    .split(':')
                    .nth(1)
                    .map(|v| v.trim().to_owned())
            })
            .unwrap_or_default()
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_default()
    }
}

fn mem_bytes() -> u64 {
    #[cfg(target_os = "macos")]
    {
        sysctl_str("hw.memsize")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|s| {
                s.lines()
                    .next()?
                    .split_whitespace()
                    .nth(1)?
                    .parse::<u64>()
                    .ok()
            })
            .map(|kb| kb * 1024)
            .unwrap_or(0)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metric_checks_its_gate() {
        let m = Metric::new("first_screen_ms", "B9", "ms", vec![100.0, 120.0, 900.0]);
        assert_eq!(m.gate, Some(500.0));
        assert_eq!(m.pass, Some(false));
        let ok = Metric::new("first_screen_ms", "B9", "ms", vec![100.0, 120.0]);
        assert_eq!(ok.pass, Some(true));
        let none = Metric::new("x", "", "ms", vec![1.0]);
        assert_eq!(none.pass, None);
    }

    #[test]
    fn round_trips_as_json() {
        // Fixed, awkward values instead of the host's: 15.333549499511719 is the Linux runner's
        // memory that the default serde_json parser read back one ulp off.
        let awkward = [
            15.333549499511719,
            0.1 + 0.2,
            1.0 / 3.0,
            2.0f64.powi(-1074),
            1e300,
            123456.78901234568,
        ];
        let mut r = BenchResult::new("open-1gb", "v3-headless");
        r.machine = Machine {
            os: "linux".into(),
            arch: "x86_64".into(),
            cpu: "test".into(),
            mem_gb: 15.333549499511719,
            reference: String::new(),
        };
        r.started = 1_798_000_000;
        r.metrics
            .push(Metric::one("mem_added_mb", "B11", "MB", 12.5));
        for (i, v) in awkward.iter().enumerate() {
            let mut m = Metric::one(&format!("v{i}"), "", "x", *v);
            m.samples = vec![*v];
            r.metrics.push(m);
        }
        let s = serde_json::to_string(&r).unwrap();
        let back: BenchResult = serde_json::from_str(&s).unwrap();
        assert_eq!(back, r);
        assert_eq!(
            back.machine.mem_gb.to_bits(),
            15.333549499511719f64.to_bits()
        );
        for (m, v) in back.metrics[1..].iter().zip(awkward) {
            assert_eq!(m.p50.to_bits(), v.to_bits(), "{}", m.id);
        }
        assert!(back.passed());
    }
}
