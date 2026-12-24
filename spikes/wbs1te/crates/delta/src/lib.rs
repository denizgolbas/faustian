//! REL-0.5 spike: per-file binary deltas (bsdiff-style + zstd) between two install trees.
//!
//! `build` compares two trees and writes one tar: `index.json` plus one blob per changed file.
//! `apply` rebuilds the new tree in a staging folder from the installed tree and that tar, then
//! checks every file against the new manifest. Any mismatch is an error (the caller falls back
//! to a full download).

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Files at or above this size get a binary patch; smaller ones are shipped whole (plan §3.9).
pub const PATCH_MIN_SIZE: u64 = 1024 * 1024;
const ZSTD_LEVEL: i32 = 19;
/// The largest window the decoder accepts (2 GiB). The encoder picks one that fits the input.
const ZSTD_WINDOW_LOG: u32 = 31;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    File,
    Symlink,
    Dir,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub kind: Kind,
    pub size: u64,
    /// sha256 of the content for files; empty for directories and symlinks.
    pub sha256: String,
    /// Unix permission bits (0 on Windows).
    pub mode: u32,
    /// Link target for symlinks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

/// Per-file manifest of a tree: relative `/`-separated path → entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Manifest {
    pub files: BTreeMap<String, Entry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Algo {
    /// `bidiff` control stream, zstd-compressed.
    Bidiff,
    /// `qbsdiff` (bsdiff 4.x format, bzip2 inside).
    Qbsdiff,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub enum Op {
    /// Unchanged: link or clone from the installed tree.
    Keep,
    /// Patch the installed file with `blob`.
    Patch {
        algo: Algo,
        blob: String,
        from_sha256: String,
    },
    /// Whole file, zstd-compressed, in `blob`.
    Full { blob: String },
    /// Directory or symlink: recreated from the manifest.
    Meta,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Index {
    pub format: u32,
    pub to: Manifest,
    pub ops: BTreeMap<String, Op>,
}

#[derive(Debug, Default, Serialize)]
pub struct BuildStats {
    pub files: usize,
    pub kept: usize,
    pub patched: usize,
    pub full: usize,
    pub delta_bytes: u64,
    pub build_secs: f64,
    pub per_file: Vec<FileStat>,
}

#[derive(Debug, Serialize)]
pub struct FileStat {
    pub path: String,
    pub op: &'static str,
    pub new_size: u64,
    pub blob_size: u64,
    pub secs: f64,
}

#[derive(Debug, Default, Serialize)]
pub struct ApplyStats {
    pub files: usize,
    pub linked: usize,
    pub patched: usize,
    pub full: usize,
    pub verified: usize,
    pub apply_secs: f64,
    pub verify_secs: f64,
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut f = BufReader::with_capacity(
        1 << 20,
        File::open(path).with_context(|| format!("open {}", path.display()))?,
    );
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

fn sha256_bytes(b: &[u8]) -> String {
    hex::encode(Sha256::digest(b))
}

#[cfg(unix)]
fn mode_of(md: &fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    md.permissions().mode() & 0o7777
}
#[cfg(not(unix))]
fn mode_of(_md: &fs::Metadata) -> u32 {
    0
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}
#[cfg(not(unix))]
fn set_mode(_path: &Path, _mode: u32) -> io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn make_symlink(target: &str, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}
#[cfg(not(unix))]
fn make_symlink(_target: &str, _link: &Path) -> io::Result<()> {
    Err(io::Error::other(
        "symlinks are not handled on this platform in the spike",
    ))
}

fn rel_key(root: &Path, path: &Path) -> Result<String> {
    let rel = path.strip_prefix(root)?;
    let parts: Vec<_> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    Ok(parts.join("/"))
}

/// A manifest key must stay inside the tree: no absolute paths, no `..`.
fn safe_join(root: &Path, key: &str) -> Result<PathBuf> {
    ensure!(!key.is_empty(), "empty path in manifest");
    let mut out = root.to_path_buf();
    for part in key.split('/') {
        ensure!(
            !part.is_empty() && part != "." && part != ".." && !part.contains('\\') && !part.contains(':'),
            "unsafe path in manifest: {key}"
        );
        out.push(part);
    }
    Ok(out)
}

pub fn manifest_of(root: &Path) -> Result<Manifest> {
    let mut files = BTreeMap::new();
    for e in walkdir::WalkDir::new(root)
        .min_depth(1)
        .follow_links(false)
        .sort_by_file_name()
    {
        let e = e?;
        let md = fs::symlink_metadata(e.path())?;
        let key = rel_key(root, e.path())?;
        let ft = md.file_type();
        let entry = if ft.is_symlink() {
            let target = fs::read_link(e.path())?.to_string_lossy().into_owned();
            Entry {
                kind: Kind::Symlink,
                size: 0,
                sha256: String::new(),
                mode: 0,
                target: Some(target),
            }
        } else if ft.is_dir() {
            Entry {
                kind: Kind::Dir,
                size: 0,
                sha256: String::new(),
                mode: mode_of(&md),
                target: None,
            }
        } else if ft.is_file() {
            Entry {
                kind: Kind::File,
                size: md.len(),
                sha256: sha256_file(e.path())?,
                mode: mode_of(&md),
                target: None,
            }
        } else {
            bail!("unsupported file type: {}", e.path().display());
        };
        files.insert(key, entry);
    }
    Ok(Manifest { files })
}

/// The window for a long-distance-matching stream over `len` bytes: big enough to span the whole
/// input, and no bigger, because zstd sizes its tables by the window (2 GiB costs several GB).
fn window_log_for(len: usize) -> u32 {
    (usize::BITS - len.max(1).leading_zeros()).clamp(20, ZSTD_WINDOW_LOG)
}

fn zstd_compress(data: &[u8], long: bool) -> Result<Vec<u8>> {
    let mut enc = zstd::stream::Encoder::new(Vec::new(), ZSTD_LEVEL)?;
    enc.set_pledged_src_size(Some(data.len() as u64))?;
    if long {
        enc.long_distance_matching(true)?;
        enc.window_log(window_log_for(data.len()))?;
    }
    enc.write_all(data)?;
    Ok(enc.finish()?)
}

fn zstd_decoder<'a, R: Read + 'a>(r: R) -> Result<zstd::stream::Decoder<'a, BufReader<R>>> {
    let mut dec = zstd::stream::Decoder::new(r)?;
    dec.window_log_max(ZSTD_WINDOW_LOG)?;
    Ok(dec)
}

/// Tuning for `bidiff`: more partitions and smaller scan chunks are faster and slightly larger.
#[derive(Debug, Clone, Copy)]
pub struct BidiffTuning {
    pub sort_partitions: usize,
    pub scan_chunk_size: Option<usize>,
}

impl Default for BidiffTuning {
    fn default() -> Self {
        Self {
            sort_partitions: 1,
            scan_chunk_size: None,
        }
    }
}

/// Make one patch blob from `old` to `new`.
pub fn diff_bytes(algo: Algo, old: &[u8], new: &[u8], tuning: BidiffTuning) -> Result<Vec<u8>> {
    match algo {
        Algo::Bidiff => {
            let params = bidiff::DiffParams::new(tuning.sort_partitions, tuning.scan_chunk_size)
                .map_err(|e| anyhow::anyhow!("bidiff params: {e}"))?;
            let mut raw = Vec::new();
            bidiff::simple_diff_with_params(old, new, &mut raw, &params)?;
            zstd_compress(&raw, true)
        }
        Algo::Qbsdiff => {
            let mut out = Vec::new();
            qbsdiff::Bsdiff::new(old, new)
                .compression_level(9)
                .compare(Cursor::new(&mut out))?;
            Ok(out)
        }
    }
}

/// Apply one patch blob to `old`, writing the new content to `out`.
pub fn patch_bytes(algo: Algo, old: &[u8], blob: &[u8], out: &mut dyn Write) -> Result<u64> {
    match algo {
        Algo::Bidiff => {
            let dec = zstd_decoder(blob)?;
            let mut r = bipatch::Reader::new(dec, Cursor::new(old)).map_err(|e| anyhow::anyhow!("bipatch: {e:?}"))?;
            Ok(io::copy(&mut r, out)?)
        }
        Algo::Qbsdiff => Ok(qbsdiff::Bspatch::new(blob)?.apply(old, out)?),
    }
}

fn append_blob<W: Write>(tar: &mut tar::Builder<W>, name: &str, data: &[u8]) -> Result<()> {
    let mut h = tar::Header::new_gnu();
    h.set_size(data.len() as u64);
    h.set_mode(0o644);
    h.set_mtime(0);
    h.set_cksum();
    tar.append_data(&mut h, name, data)?;
    Ok(())
}

/// Build the delta tar that turns the tree `old_root` into `new_root`.
pub fn build(old_root: &Path, new_root: &Path, out_tar: &Path, algo: Algo, tuning: BidiffTuning) -> Result<BuildStats> {
    let t0 = Instant::now();
    let old = manifest_of(old_root)?;
    let new = manifest_of(new_root)?;
    let mut stats = BuildStats {
        files: new.files.len(),
        ..Default::default()
    };
    let mut ops = BTreeMap::new();
    let mut blobs: Vec<(String, Vec<u8>)> = Vec::new();

    for (key, ne) in &new.files {
        let t = Instant::now();
        let op = match ne.kind {
            Kind::Dir | Kind::Symlink => Op::Meta,
            Kind::File => match old.files.get(key) {
                Some(oe) if oe.kind == Kind::File && oe.sha256 == ne.sha256 => {
                    stats.kept += 1;
                    Op::Keep
                }
                Some(oe) if oe.kind == Kind::File && ne.size >= PATCH_MIN_SIZE => {
                    let o = fs::read(safe_join(old_root, key)?)?;
                    let n = fs::read(safe_join(new_root, key)?)?;
                    let blob = diff_bytes(algo, &o, &n, tuning)?;
                    let name = format!("blobs/{}", blobs.len());
                    stats.patched += 1;
                    stats.per_file.push(FileStat {
                        path: key.clone(),
                        op: "patch",
                        new_size: ne.size,
                        blob_size: blob.len() as u64,
                        secs: t.elapsed().as_secs_f64(),
                    });
                    blobs.push((name.clone(), blob));
                    Op::Patch {
                        algo,
                        blob: name,
                        from_sha256: oe.sha256.clone(),
                    }
                }
                _ => {
                    let n = fs::read(safe_join(new_root, key)?)?;
                    let blob = zstd_compress(&n, false)?;
                    let name = format!("blobs/{}", blobs.len());
                    stats.full += 1;
                    stats.per_file.push(FileStat {
                        path: key.clone(),
                        op: "full",
                        new_size: ne.size,
                        blob_size: blob.len() as u64,
                        secs: t.elapsed().as_secs_f64(),
                    });
                    blobs.push((name.clone(), blob));
                    Op::Full { blob: name }
                }
            },
        };
        ops.insert(key.clone(), op);
    }

    let index = Index {
        format: 1,
        to: new,
        ops,
    };
    let mut tar = tar::Builder::new(BufWriter::new(File::create(out_tar)?));
    append_blob(&mut tar, "index.json", &serde_json::to_vec(&index)?)?;
    for (name, data) in &blobs {
        append_blob(&mut tar, name, data)?;
    }
    tar.into_inner()?.flush()?;
    stats.delta_bytes = fs::metadata(out_tar)?.len();
    stats.build_secs = t0.elapsed().as_secs_f64();
    Ok(stats)
}

/// Link or clone an unchanged file from the installed tree into staging.
fn link_or_copy(src: &Path, dst: &Path) -> io::Result<()> {
    // macOS: `fs::copy` clones on APFS, so the staged bundle shares no inode with the installed
    // one. Elsewhere a hard link is free; fall back to a copy across devices.
    if cfg!(target_os = "macos") {
        return fs::copy(src, dst).map(|_| ());
    }
    fs::hard_link(src, dst).or_else(|_| fs::copy(src, dst).map(|_| ()))
}

/// Rebuild the new tree in `staging` from `old_root` and the delta tar, then verify every file.
pub fn apply(old_root: &Path, delta_tar: &Path, staging: &Path) -> Result<ApplyStats> {
    let t0 = Instant::now();
    ensure!(
        !staging.exists(),
        "staging folder already exists: {}",
        staging.display()
    );
    let mut ar = tar::Archive::new(BufReader::new(File::open(delta_tar)?));
    let mut index: Option<Index> = None;
    let mut blobs: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for e in ar.entries()? {
        let mut e = e?;
        let name = e.path()?.to_string_lossy().into_owned();
        let mut data = Vec::new();
        e.read_to_end(&mut data)?;
        if name == "index.json" {
            index = Some(serde_json::from_slice(&data)?);
        } else {
            blobs.insert(name, data);
        }
    }
    let index = index.context("delta has no index.json")?;
    ensure!(index.format == 1, "unknown delta format {}", index.format);
    fs::create_dir_all(staging)?;
    let mut stats = ApplyStats {
        files: index.to.files.len(),
        ..Default::default()
    };

    // BTreeMap order puts a directory before its children.
    for (key, entry) in &index.to.files {
        let dst = safe_join(staging, key)?;
        let op = index.ops.get(key).with_context(|| format!("no op for {key}"))?;
        match (entry.kind, op) {
            (Kind::Dir, _) => fs::create_dir_all(&dst)?,
            (Kind::Symlink, _) => {
                make_symlink(entry.target.as_deref().context("symlink without target")?, &dst)?;
            }
            (Kind::File, Op::Keep) => {
                link_or_copy(&safe_join(old_root, key)?, &dst).with_context(|| format!("keep {key}"))?;
                stats.linked += 1;
            }
            (
                Kind::File,
                Op::Patch {
                    algo,
                    blob,
                    from_sha256,
                },
            ) => {
                let old = fs::read(safe_join(old_root, key)?).with_context(|| format!("read installed {key}"))?;
                ensure!(
                    &sha256_bytes(&old) == from_sha256,
                    "installed file does not match the delta base: {key}"
                );
                let blob = blobs.get(blob).with_context(|| format!("missing blob for {key}"))?;
                let mut w = BufWriter::with_capacity(1 << 20, File::create(&dst)?);
                patch_bytes(*algo, &old, blob, &mut w)?;
                w.flush()?;
                stats.patched += 1;
            }
            (Kind::File, Op::Full { blob }) => {
                let blob = blobs.get(blob).with_context(|| format!("missing blob for {key}"))?;
                let mut w = BufWriter::new(File::create(&dst)?);
                io::copy(&mut zstd_decoder(&blob[..])?, &mut w)?;
                w.flush()?;
                stats.full += 1;
            }
            (Kind::File, Op::Meta) => bail!("file with a meta op: {key}"),
        }
    }
    // Modes last, deepest first, so a read-only directory does not block its own children.
    for (key, entry) in index.to.files.iter().rev() {
        if entry.kind != Kind::Symlink {
            set_mode(&safe_join(staging, key)?, entry.mode)?;
        }
    }
    stats.apply_secs = t0.elapsed().as_secs_f64();

    let t1 = Instant::now();
    let got = manifest_of(staging)?;
    for (key, want) in &index.to.files {
        let have = got
            .files
            .get(key)
            .with_context(|| format!("missing after apply: {key}"))?;
        ensure!(have == want, "mismatch after apply: {key}: {have:?} != {want:?}");
        stats.verified += 1;
    }
    ensure!(got.files.len() == index.to.files.len(), "staging has extra files");
    stats.verify_secs = t1.elapsed().as_secs_f64();
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wbs-delta-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Deterministic pseudo-random bytes (no personal data, no rand dependency).
    fn noise(len: usize, seed: u64) -> Vec<u8> {
        let mut s = seed;
        (0..len)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                (s >> 24) as u8
            })
            .collect()
    }

    fn make_trees(root: &Path) -> (PathBuf, PathBuf) {
        let (old, new) = (root.join("old"), root.join("new"));
        for d in [&old, &new] {
            fs::create_dir_all(d.join("bin")).unwrap();
            fs::create_dir_all(d.join("share/empty")).unwrap();
            fs::write(d.join("share/same.txt"), b"unchanged").unwrap();
        }
        let big = noise(3 << 20, 7);
        let mut big2 = big.clone();
        big2.splice(1000..1000, noise(4096, 9)); // shifts everything after it
        big2[2 << 20] ^= 0xff;
        fs::write(old.join("bin/app"), &big).unwrap();
        fs::write(new.join("bin/app"), &big2).unwrap();
        fs::write(old.join("share/small.txt"), b"v1").unwrap();
        fs::write(new.join("share/small.txt"), b"v2").unwrap();
        fs::write(old.join("share/gone.txt"), b"removed in new").unwrap();
        fs::write(new.join("share/added.txt"), b"new file").unwrap();
        #[cfg(unix)]
        {
            set_mode(&old.join("bin/app"), 0o755).unwrap();
            set_mode(&new.join("bin/app"), 0o755).unwrap();
            make_symlink("bin/app", &old.join("app-link")).unwrap();
            make_symlink("bin/app", &new.join("app-link")).unwrap();
        }
        (old, new)
    }

    fn round_trip(algo: Algo) {
        let root = tmp(&format!("{algo:?}"));
        let (old, new) = make_trees(&root);
        let delta = root.join("delta.tar");
        let b = build(&old, &new, &delta, algo, BidiffTuning::default()).unwrap();
        assert_eq!((b.patched, b.full, b.kept), (1, 2, 1));
        // The shifted 3 MiB file must come out far smaller than shipping it whole.
        assert!(b.delta_bytes < 200 * 1024, "delta too big: {}", b.delta_bytes);
        let staging = root.join("staging");
        let a = apply(&old, &delta, &staging).unwrap();
        assert_eq!(a.verified, a.files);
        assert_eq!(manifest_of(&staging).unwrap(), manifest_of(&new).unwrap());
        assert!(!staging.join("share/gone.txt").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn bidiff_round_trip() {
        round_trip(Algo::Bidiff);
    }

    #[test]
    fn qbsdiff_round_trip() {
        round_trip(Algo::Qbsdiff);
    }

    #[test]
    fn modified_install_is_refused() {
        let root = tmp("tamper");
        let (old, new) = make_trees(&root);
        let delta = root.join("delta.tar");
        build(&old, &new, &delta, Algo::Bidiff, BidiffTuning::default()).unwrap();
        let mut b = fs::read(old.join("bin/app")).unwrap();
        b[5] ^= 1;
        fs::write(old.join("bin/app"), b).unwrap();
        let err = apply(&old, &delta, &root.join("staging")).unwrap_err();
        assert!(err.to_string().contains("does not match the delta base"), "{err}");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn window_fits_the_input() {
        assert_eq!(window_log_for(0), 20);
        assert_eq!(window_log_for(5 << 20), 23);
        assert_eq!(window_log_for(250 << 20), 28);
        assert_eq!(window_log_for(usize::MAX), 31);
    }

    #[test]
    fn unsafe_paths_are_refused() {
        let root = Path::new("/x");
        for bad in ["../a", "a/../b", "/abs", "a//b", "", "c:\\x"] {
            assert!(safe_join(root, bad).is_err(), "{bad}");
        }
        assert!(safe_join(root, "a/b").is_ok());
    }
}
