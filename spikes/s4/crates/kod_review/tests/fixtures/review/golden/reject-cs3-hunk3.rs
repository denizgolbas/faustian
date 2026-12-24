//! Reads the service configuration.

use std::collections::HashMap;

pub struct Config {
    pub name: String,
    pub retries: u32,
    pub timeout_ms: u64,
}

pub fn load(path: &str) -> Config {
    let text = std::fs::read_to_string(path).expect("config file is readable");
    parse(&text)
}

fn parse(text: &str) -> Config {
    let mut values = HashMap::new();
    for line in text.lines() {
        let (key, value) = line.split_once('=').unwrap();
        values.insert(key, value);
    }
    Config {
        name: values["name"].to_string(),
        retries: values["retries"].parse().unwrap(),
        timeout_ms: values.get("timeout_ms").map_or(30_000, |v| v.parse().unwrap()),
    }
}

pub fn describe(config: &Config) -> String {
    format!("{} ({} retries)", config.name, config.retries)
}

pub fn default_config() -> Config {
    parse("name=default\nretries=3\ntimeout_ms=30000")
}
