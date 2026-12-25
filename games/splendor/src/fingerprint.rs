//! Decides which saved results are still valid.
use crate::strategy::*;

/// Raise this whenever a code change makes the same game play out differently. The golden test catches most cases.
pub const VERSION: u32 = 1;

pub fn hash(s: &str) -> String {
    format!("{:016x}", s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)))
}
fn base(cfg: &Config, set: &str) -> String {
    let mut s = format!("splendor v{VERSION} {set} {} {}{}", cfg.shared(), include_str!("../data/cards.csv"), include_str!("../data/nobles.csv"));
    if set.starts_with('R') { s.push_str(&cfg.used_by(ADAPTER)); } // opponents are assumed to play like Adapter
    s
}
pub fn pair(cfg: &Config, set: &str, a: usize, b: usize) -> String {
    hash(&format!("{} {} {}", base(cfg, set), cfg.used_by(a), cfg.used_by(b)))
}
/// Four-player totals mix all strategies, so they share one fingerprint.
pub fn four(cfg: &Config, set: &str) -> String {
    let all: Vec<String> = (0..NAMES.len()).map(|s| cfg.used_by(s)).collect();
    hash(&format!("4 players {} {}", base(cfg, set), all.join(" ")))
}
#[cfg(test)]
pub fn check_golden(now: &str) {
    let path = "golden/result.txt";
    let old = std::fs::read_to_string(path).unwrap_or_default();
    let mut f = old.split_whitespace();
    let (v, h) = (f.next().unwrap_or("0").parse::<u32>().unwrap(), f.next().unwrap_or(""));
    if h == now && v == VERSION { return; }
    assert!(v != VERSION, "the fixed games play out differently: raise VERSION in fingerprint.rs, or saved results will be mixed");
    assert!(std::env::var("UPDATE_GOLDEN").is_ok(), "VERSION has changed: run UPDATE_GOLDEN=1 cargo test --release golden");
    std::fs::write(path, format!("{VERSION} {now}\n")).unwrap();
}
