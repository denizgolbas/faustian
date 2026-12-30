# 08 (deep) · Migration, release pipeline, updater, crash reports and CLI distribution

*Round 2 of [08-platforms-release.md](08-platforms-release.md). Planning only: nothing here is built. Today's v2 was read at `origin/main` (`d9f6bc7`, 2026-12-23) for `.github/` and `build/`, and at `08c8b84` for `extension/` (the release-relevant files do not differ, except `updates.js`, two new settings and the shell default, which are noted where they matter). No real `~/.faustian` was read; every path below comes from the code that writes it.*

## Summary (5 lines)

1. **Migration is a per-file spec with one rule that makes rollback cheap: until v2's sunset (P5), v3 changes the files v2 also reads only by adding to them.** v3-only data goes into new files (`sessions/`, `settings.json`, `*.v3.json` sidecars). Preview (P1–P3) copies into `~/.faustian-preview` and **references the agents' account folders in place**, so sign-ins, keychain items and links are never moved. At P4 v3 adopts `~/.faustian` after a full snapshot. Rollback is "reinstall v2", plus `faustian migrate rollback` for the few files v3 rewrote (§2).
2. **The release never waits for one runner pool again.** Each platform is published to the update feed on its own. macOS builds run on **three pools at once**: hosted arm64, hosted Intel (until it retires in 2027) and one self-hosted Apple-silicon Mac. Each pool builds both Mac arches, and the first to finish uploads. Signing and notarizing can move to Linux with `rcodesign` if Macs are scarce. Today's history shows why: beta.17 to beta.20 took 6, 4, 6 and 4 attempts, the last one cancelled (§3.4).
3. **The updater resumes, shows progress and uses deltas.** It downloads in 8 MB chunks with HTTP `Range`. GitHub's asset host answers `206` with an ETag (measured), so a cut link loses at most one chunk. It reports bytes, rate and ETA every 250 ms to the app and to `faustian update --json`. A stall is a 30 s no-progress timeout, not v2's single 15-minute fetch held in memory. **Per-file binary deltas** (bsdiff-style) against the installed version are built in CI. On Zed's real Rust/GPUI releases they cut a download to **12% of a full one for a hotfix and 40% for a week's changes**. `zstd --patch-from` saved only 10%, and moving from gzip to zstd alone saves ~20% (§3.9).
4. **MSIX keeps today's working package as the fallback and tries the breakaway route first.** The S9 spike decides between three manifests, written out in full (§3.6). Two corrections to round 1: `BREAKAWAY_OVERRIDE` keeps a process *inside* the package; `ENABLE_PROCESS_TREE` is the flag that lets its children run outside. Crash reports use out-of-process minidumps for the Rust binaries and Node reports for `faustiand`, are opt-in, and are scrubbed (§3.10).
5. **The CLI ships everywhere the app does, and also without it** (`faustian-server`: CLI + `faustiand` + Node). It covers migration (`faustian migrate …`), updates (`faustian update …` with JSONL progress) and crash reports (`faustian crash …`), all scriptable with `--json` and 11's exit codes (§4). **Recommendation:** start P0 with REL-0.1 (the six-target pipeline with the Mac fallback), REL-0.4 (the resumable updater) and S9. Ship the v2 guard release (V2G-1..4), including a progress bar for v2's own updater, before any v3 build is public. The tasks are in "## New project tasks".

---

## 0. Decisions in this round

| # | Decision | Changes round 1? |
|---|---|---|
| D1 | **Additive-only rule** for every file v2 reads, until P5. New v3 data lives in new files or `*.v3.json` sidecars. | Replaces round 1's "migrate formats lazily per file, keep the old as `*.v2`". That made rollback a restore. Now rollback is mostly free. |
| D2 | **Account folders are referenced, never copied, in Preview too.** Preview's `accounts.json` points at v2's `~/.faustian/accounts/<id>`. | Round 1 already said "reference in place"; this adds the reason found in the code: Claude's macOS keychain item name is a hash of the absolute folder path (`usage.js:86-142`), so a copy would sign every Claude card out. |
| D3 | **Per-platform publish.** The feed lists assets per target. A Mac client is offered a version once its Mac asset exists. Stable needs all six; Preview does not. | New. |
| D4 | **Three Mac pools, first finisher wins.** Each pool builds both arches. | New. v2 moved darwin-x64 to `macos-15-intel` on 2026-12-23 (PR #94), but darwin-arm64 still waits on `macos-latest`. |
| D5 | **Resumable chunked updater with progress, plus per-file bsdiff-style deltas** from the last two versions of the same channel. Artifacts move from gzip to zstd. | Round 1 said "no deltas in 3.0". The bench (§3.9) shows a 60–88% saving, which matters on the slow links where the owner waited 11 minutes. |
| D6 | **Two-level update keys:** an offline root key signs `keys.json`, and online release keys (rotated yearly) sign the feeds. | New (round 1 had one key). |
| D7 | **The browser folder correction.** `~/.faustian/browser/<id>/` holds per-account **sign-in** browser profiles for the user's own Chrome/Edge (`browser.js:10-62`), and they *can* be adopted. What cannot migrate is the **preview's** cookies, which live in VS Code's Electron partition under the editor's user-data folder. | Corrects round 1 §6.1 "Preview browser profile". |
| D8 | **MSIX flag semantics** corrected from Microsoft's page (§3.6). | Corrects round 1 §4.2. |

---

## 1. What v2 does today: the parts this round builds on

| Fact | Where |
|---|---|
| **Each module builds `~/.faustian/…` itself.** There is no shared constant or environment override; tests only change `HOME`. There are about 25 call sites. | `extension.js:47`, `core/agents.js:13`, `projects.js:8`, `chats.js:8`, `tokenlog.js:8`, `usage.js:33`, `mcp.js:12`, `browser.js:10`, `macupdate.js:99`, `platform.js:24`, `docker/service.js:33`, `devices/service.js:20`, `jobs/store.js:27`, `workitems/service.js:54`, … |
| **macOS self-update** downloads the whole zip into memory with one `fetch` and a 15-minute total timeout. There is no progress, no resume and no stall detection. The notice shows only a title (`withProgress` without `increment`). | `macupdate.js:44-48`, `updates.js` `installItself` |
| **Windows self-update** works the same way: `Buffer.from(await response.arrayBuffer())`, then robocopy `/MIR` or a silent Inno setup after quit. | `winupdate.js:26-30, 37-52` |
| **The update check** reads GitHub's REST release list without authentication every 6 h, picks the newest release by date on the channel, and stands down in the snap and the Store. | `updates.js:17-55, 69-100` |
| **The release workflow**: one tag builds six targets in a matrix, then the `release` job publishes only after **every** build. darwin-x64 has been on `macos-15-intel` since PR #94; darwin-arm64 is on `macos-latest`. | `.github/workflows/release.yml` (origin/main) |
| **Runner hiccups are retried**, at most twice, only for "was not acquired by Runner". | `.github/workflows/retry.yml` |
| **Attempts per release run** (from `gh run list`): beta.17 took 6, beta.18 4, beta.19 6, beta.20 4 and was cancelled, then passed on the first try after PR #94. | GitHub Actions history, 2026-12-22/23 |
| **Asset downloads support resume.** `github.com/…/releases/download/…` redirects to `release-assets.githubusercontent.com`, which answers `Range: bytes=1000-1999` with `206`, `content-range: bytes 1000-1999/209043592`, `accept-ranges: bytes` and an `etag`. | measured with `curl -r` on the beta.19 darwin-arm64 zip, 2026-12-24 |
| **Link speed on this machine** during the bench: about 0.24 MB/s for four parallel downloads (≈2 Mbit/s). At that rate a 209 MB v2 zip takes 11–15 minutes, the silent wait the owner saw. | `/tmp/v3-bench/08-platforms-deep/NOTES.md` |
| **The MSIX package** keeps write virtualization on, with four excluded folders and one excluded key (`unvirtualizedResources`). Plan B is `MSIX_VIRTUALIZATION=full`. The `faustian` alias goes to a C# console launcher. | `build/windows/msix/AppxManifest.xml`, `launcher.cs`, `STORE.md` |
| **STORE.md states** that breakaway "is not documented as a way out of virtualization". | `build/windows/STORE.md` "plan B" |
| **The backup format** (`format: 1`) holds only `usage/*.jsonl`, `accounts.json`, `hidden.json` and `logos/`. Restore **merges** and never overwrites. | `backup.js:9-33`, `extension.js:1412-1440` |
| **Job files are strict.** `jobs/validate.js` rejects unknown fields (`additionalProperties: false` → "unknown field"). | `jobs/validate.js:46` |
| **Work item front matter is strict too**: an unknown status throws. | `workitems/service.js:146` |

---

## 2. Migration spec

### 2.1 Rules

1. **R1. Never write v2's files before cutover (P1–P3).** Preview copies data into its own root `P = ~/.faustian-preview` (05-deep §2.2). The importer opens v2 files read-only. G1 checks this with a hash test.
2. **R2. Additive-only until P5.** From P4, v3 runs on `~/.faustian` (`R`). For every file v2 also reads, v3:
   - may add fields to objects (all v2 readers use `JSON.parse` and ignore unknown keys), except in the files marked **strict** below;
   - never changes a top-level shape (array stays array), renames a field or changes a field's type;
   - puts new data in new files (`R/sessions/`, `R/settings.json`, `R/run/`, `R/runtime/`, `R/cache/`, `R/logs/`, `R/crashes/`) or in `<name>.v3.json` sidecars.

   So v2, if reinstalled, reads v3's data as it is.
3. **R3. Agent account folders never move.** They hold OAuth tokens, symlinks or junctions to `~/.claude` and `~/.codex`, and the path that names a keychain item. v3 accepts a list of account roots: `R/accounts`, `P/accounts`, and any absolute `directory` already in a card. It deletes a folder only if the folder is under its own root and the card was created by v3 (`createdBy: "v3"`).
4. **R4. One writer per file at a time.** During P1–P3 the two apps have separate roots, so this holds by construction. The only shared things are the agents' folders (which the agents themselves arbitrate, as they already do between a terminal and Faustian) and the jobs ownership file (§2.6).
5. **R5. Imports are idempotent and resumable.** The importer works into `P/.import/<run>/`, renames each finished file into place, and records progress in `P/import.json`. Running it again merges and never overwrites, as `backup.js` does today.
6. **R6. Everything is scriptable.** Each step has a `faustian migrate …` command with `--json` and `--dry-run` (§4.4).

### 2.2 New files and their formats

```rust
// crate faustian-migrate (P1). All files are written as temp + rename, mode 0600, dirs 0700.

/// R/schema.json, the version of the data root's layout. Written once at adoption, then on each layout change.
#[derive(Serialize, Deserialize)]
pub struct RootSchema {
    pub v: u32,                 // 3 at P4; v2 roots have no file, which means 2
    pub created_by: String,     // "faustian 3.0.0"
    pub adopted_at: Option<String>, // RFC 3339; present when v3 took over a v2 root
    pub migrations: Vec<MigrationRecord>,
}
#[derive(Serialize, Deserialize)]
pub struct MigrationRecord { pub id: String /* "2to3.sessions" */, pub at: String, pub files: Vec<String>, pub reversible: bool }

/// R/owner.json, which app owns the root's global slots (hub, jobs alarm, MCP launcher, CLI link, URL scheme).
/// The v2 guard release reads it (V2G-2). Unknown fields are ignored by both.
#[derive(Serialize, Deserialize)]
pub struct Owner {
    pub v: u32,                 // 1
    pub app: String,            // "faustian3" | "faustian2"
    pub version: String,        // "3.0.0"
    pub since: String,
    pub slots: Vec<Slot>,       // which slots v3 rewrote, so rollback can hand back exactly those
    pub rollback_snapshot: Option<String>, // "backups/pre-v3-2028-03-01T10-00-00Z/"
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Slot { Hub, JobsAlarm, McpLauncher, CliLink, UrlScheme, WindowsPath }

/// P/import.json (Preview) or R/import.json (P4): what came from where.
#[derive(Serialize, Deserialize)]
pub struct ImportLog {
    pub v: u32,                 // 1
    pub source: PathBuf,        // ~/.faustian
    pub source_version: Option<String>, // read from the v2 export hook, or from the newest faustian.log line
    pub runs: Vec<ImportRun>,
}
#[derive(Serialize, Deserialize)]
pub struct ImportRun {
    pub id: String, pub started: String, pub finished: Option<String>,
    pub items: Vec<ImportItem>,
}
#[derive(Serialize, Deserialize)]
pub struct ImportItem {
    pub source: String,         // relative to the source root
    pub action: ImportAction,
    pub sha256: Option<String>, // of the source as read (G1 hash check compares it with the source after)
    pub bytes: u64,
    pub note: Option<String>,   // "3 cards skipped: folder missing"
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImportAction { Copied, Merged, Converted, Referenced, Rebuilt, Skipped, Failed }
```

### 2.3 Every file under `~/.faustian`

Notation: **v2** = the v2 path relative to `~/.faustian`. **Preview** = where Preview (P1–P3) keeps its own copy, relative to `P`. **v3 (P4)** = where v3 stable keeps it, relative to `R` = `~/.faustian`. **Proc** = the v2 process that writes it: W window, H hub, R job runner, T alarm tick, S update script. **Strict** = v2 rejects unknown fields, so v3 must use a sidecar.

**Side by side** describes v2 and Preview running at the same time (P1–P3). Unless a row says otherwise, after P4 a v2 window on the same root stands down (V2G-2). **Rollback** is what happens when a user goes back to v2 after P4.

#### Identity, accounts and usage

| v2 (writer) | Preview | v3 (P4) | Conversion | Side by side | Rollback |
|---|---|---|---|---|---|
| `/` root, `.owner-only` (Windows ACL marker) (`platform.js:77-88`, W/H) | `P/`, own marker | `R/` as is | `protectDir` runs on `P` at first start. | Separate roots. | Nothing. |
| `accounts.json` (`extension.js:172`, W): array of `{id, tool, label, directory (absolute), isDefault, color, group?, sharedFrom?}` | `P/accounts.json` | same file | **Copy** the array. Keep `directory` absolute, pointing into `~/.faustian/accounts/<id>` (R3). Add `createdBy: "v2"` on import and `"v3"` on new cards (an additive field). | Both apps use the same agent folder. Agents allow this. If v2 removes a card, its folder goes to the trash (`extension.js:1552`), and Preview's card then shows "folder gone, sign in again". Preview never deletes a v2 folder (R3). | v2 reads the array. It ignores `createdBy`. Cards made in v3 whose folder is under `R/accounts` work in v2. |
| `hidden.json` (W): hidden default tools | copy | same file | Copy. | Diverges; "Import again" merges (union). | Unchanged format. |
| `defaults.json` (W): `{tool: {identity, email}}` | copy | same file | Copy. | Diverges; the merge keeps v2 values for unknown tools. | Same. |
| `accounts/<id>/` (W + the agent CLIs) | **referenced** (not copied) | same | Nothing to convert. New Preview accounts go in `P/accounts/<id>/`, made with v2's link rules (`extension.js:101-118`; Windows junction). | Shared live. See R3. | v2 sees v3-made folders under `R/accounts`. Folders under `P/accounts` keep working, because cards hold absolute paths, but v2's sign-in and remove check (`directory.startsWith(~/.faustian/accounts/)`, `extension.js:1552, 1578`) refuses them. V2G-3 widens that check. |
| `usage/YYYY-MM.jsonl` (`tokenlog.js:74-83`, W and R): append-only, never pruned | `P/usage/…` | same files | **Copy by stream** (files can be large). Later imports append only lines whose `(at, chat, account)` is not already there. | v2 and Preview each append their own turns, so totals split between them. Preview's History shows "v2 turns imported up to <date>". "Import again" catches up. | Same format. v3 appends optional fields (`v3: {…}`) only. |
| `usage/chats.jsonl` (W) | copy | same | Same as above, deduplicated on `(chat, at)`. | Same as above. | Same. |
| `usage/usage.db` (+ `-wal`, `-shm`) (`usagedb.js:37-50`, W and R) | **rebuilt** in `P/cache/usage.db` | `R/cache/usage.db` | Never copied: it is derived, and copying a live WAL database is unsafe. Rebuilt from the JSONL (as `tokenlog.js:250-252` does). | Independent. | v2 rebuilds its own `usage/usage.db` from the JSONL if it is missing or stale. v3 never touches it. |
| `usage-cache.json` (`usage.js:44`, W) | rebuilt `P/cache/usage-readings.json` | `R/cache/…` | Not copied: limit readings go stale in minutes. | Independent. | Untouched. |
| `chats.json` (`chats.js:24`, W): cache of the agents' `session/list` | rebuilt `P/cache/chats.json` | `R/cache/chats.json` | Not copied. History comes from the agents. | Independent. | Untouched. |
| `open-chats.json` (`extension.js:2042`, W, tmp+rename): `{accountId, sessionId, cwd, nickname, queued, links, autoApprove, draft?}` | `P/sessions/index.json` | `R/sessions/index.json` (05-deep §2.2) | **Convert**: each entry becomes a session record with a new `chatId` and `state: "sleeping"`. `queued` → `queue`, `draft` kept, `links` mapped to `chatId`s. **Preview imports them as "Recent, not open"**: the user opens each one. | If v2 has the same `sessionId` open, Preview shows "This chat is open in Faustian 2" and opens it read-only until the user confirms. Two ACP processes on one agent session would interleave turns. | `open-chats.json` is left untouched at P4, so v2 reopens the tabs it had before cutover. Chats started in v3 appear in v2's History (from the agents), not as open tabs. |
| `projects.json` (`projects.js:15`, W): recent folders `{path, lastUsed}` | copy | same | Merge by `path`, keeping the larger `lastUsed`. | Diverges; merge on re-import. | Same format. |
| `mcp.json` (`mcp.js:45`, W, tmp+rename, 0600, may hold keys) | copy | same | Copy, keeping mode 0600. | Diverges. A server added in one app is missing in the other until "Import again". | Same format. v3-only options go in `mcp.v3.json`. |
| `logos/<tool>.*` (user) | copy | same | Copy. | Diverges (rarely changes). | Same. |

#### Hub, phones, computers and outside clients

| v2 (writer) | Preview | v3 (P4) | Conversion | Side by side | Rollback |
|---|---|---|---|---|---|
| `remote/hub.sock` / pipe `faustian-hub-<user>-<hash8>` (`platform.js:23-28`, H) | `P/remote/hub.sock`, pipe `faustian-preview-hub-…` | same name as v2 | Nothing to convert. | Different sockets, so the hubs never meet (05-deep §2.6). | v2 starts its own hub after v3's has exited. V2G-2 makes a v2 window refuse to start one while `owner.json` says v3 and `R/run/faustiand.lock` is held. |
| `remote/key.json` (`hub.js:105`, H, 0600): x25519 `{priv, pub}` | **new key** | **same file, adopted** | Preview makes its own key, so phones pair again (00 Q33). At P4 v3 reads the file unchanged, so phones and computers keep their pairing. | Two identities: the phone lists "Faustian" and "Faustian Preview" separately. | Unchanged, so v2 keeps the pairings. |
| `remote/devices.json` (H): paired phones `{id, name, pub, created, lastSeen, client?}` | new, empty | same file | Not copied to Preview (its key differs). At P4, read as is. New phone fields are additive. | Separate. | Same format. |
| `remote/machines.json` (`peers.js:71`, H): linked computers | new, empty | same file | As above. | The other computer sees two peers. | Same. |
| `remote/clients.json` (`remote/agents.js:52`, H): outside MCP clients `{id, name, hash, grants, …}` | new, empty | same file | Tokens are hashed, so Preview cannot reuse them. Outside clients get new tokens from `faustian-preview mcp clients add`. | Outside clients keep talking to v2. | Same. |
| `remote/hub.log` (H, R; never rotated) | `P/remote/hub.log` | same, rotated at 10 MB × 3 | Not copied. | Separate. | v2 appends to it again. Rotation leaves `hub.log.1` etc., which v2 ignores. |
| `bin/cloudflared[.exe]` (`cloudflare.js:59-100`, H; sha and signature checked) | own download into `P/bin/` | same | Not copied. Re-downloaded with the same checks. | Separate. | Same. |
| `bin/faustian-mcp[.cmd]` (`mcp-server/clients.js:42-67`, W; rewritten at every activation; outside clients use the **absolute** path) | `P/bin/faustian-preview-mcp` | **same path, rewritten** to `exec <v3>/faustian mcp stdio "$@"` | At P4 v3 rewrites the script at the same path, so outside clients' pasted configs keep working. It records `Slot::McpLauncher` in `owner.json`. | v2 rewrites its own script on every window activation, so Preview must use another name. | `migrate rollback` writes v2's script back from the snapshot. v2 also rewrites it at activation anyway. |

#### Jobs

| v2 (writer) | Preview | v3 (P4) | Conversion | Side by side | Rollback |
|---|---|---|---|---|---|
| `jobs/<id>.json` (`jobs/store.js:73`, H, tmp+rename; **strict**) | `P/jobs/<id>.json` only for **moved** jobs (§2.6) | same file | Copied unchanged. v3-only job fields go in `jobs/<id>.v3.json`. | Shown read-only in Preview until moved. A moved job is owned by exactly one app (§2.6). | v2 validates the unchanged file. v2 ignores the sidecar, because it reads only `<id>.json` and `jobs/store.js:16` reserves names. **V2G-4 adds `*.v3.json` to the reserved list**, so v2 does not read a sidecar as a job. |
| `jobs/state.json` (H): `{jobs:{id:{paused,lastOccurrence}}, confirmed, pausedAll}` | `P/jobs/state.json` for moved jobs | same | Copy the moved jobs' entries. `lastOccurrence` must come along, or the job fires again for a slot it already ran. | Each app keeps its own state for the jobs it owns. | Same format. |
| `jobs/settings.json` (H): copy of the `faustian.jobs.*` settings | from `R/settings.json` | same file, kept in step | v3's settings store is the source. v3 also writes this file, for v2's sake, until P5. | Separate. | v2 reads it. |
| `jobs/quota.json` (H) | rebuilt | same | Not copied (readings go stale). | Separate. | Same. |
| `jobs/runs.jsonl` (H, R; append-only) | `P/jobs/runs.jsonl` | same | Copy the moved jobs' lines, so history shows. | Each app appends its own runs. | Same format. |
| `jobs/runs/<job>/<ts>.json` (`v: 1`), `transcript-<run>.jsonl` (H, R) | copy for moved jobs | same | Copy. Transcripts are kept for `keepTranscriptsDays`. | Separate. | Same format (v3 adds fields only). |
| `jobs/alarm-task.xml` (Windows, H) | `P/jobs/alarm-task.xml` (task "Faustian Preview Jobs") | rewritten | Generated, not copied. | Two tasks, each ticking only its own jobs. | `migrate rollback` restores v2's XML, and v2 re-registers it at hub start anyway (`jobs/alarm.js:374`). |
| `jobs/tick.log` (T) | `P/jobs/tick.log` | same | Not copied. | Separate. | Same. |
| `bin/faustian-jobs[.cmd/.vbs]` (`jobs/alarm.js:100-160`, H) | `P/bin/faustian-preview-jobs` | rewritten: `faustian hub tick` | Generated. | Separate. | Restored from the snapshot, and rewritten by v2's hub at start. |

#### Projects and work items

| v2 (writer) | Preview | v3 (P4) | Conversion | Side by side | Rollback |
|---|---|---|---|---|---|
| `projects/<id>/project.json` (`v: 1`), `items/<id>.md` (front matter; **strict statuses**), `items/<id>.log.jsonl`, `.gitattributes` (personal projects, H) | copy | same | Copy. v3 writes the same `v: 1` format with the same statuses until P5. New statuses or fields go in `items/<id>.v3.json`. | Diverges. "Import again" merges per item by `updated` time. On a conflict both versions are kept as `<id>.conflict-<app>.md` and the user is told. | Same format. |
| `projects/<id>/runtime.json` (H): `{folder (absolute), items:{id:{account, chat, worktree, question}}}` | copy, `chat` mapped to the new `chatId` | same | Convert the chat references. | Preview does not resume v2's running items. They are shown as "running in Faustian 2". | Same format; v3 adds `chatId` alongside `chat`. |
| `projects/<id>/plans/<itemId>.json` (H): ≤ 30 drafts | copy | same | Copy. | Diverges. | Same. |
| `worktrees/` (git) and `<repo>/.faustian/worktrees/<id>` (`workitems/git.js:39-71`) | referenced | same | Never copied. Git owns them. | Shared. Both apps see the same worktrees. Starting the same item in both is refused, because `runtime.json` shows the owner. | Same. |
| `<repo>/.faustian/project/…` (in the repo, shared with teammates) | in place | in place | **No conversion. Teammates on v2 read these files** (round 1 risk 5). Format frozen at `v: 1` until P5. | Both apps edit the same files, through git like any two people. | Same. |

#### Devices, Docker, browser and adapters

| v2 (writer) | Preview | v3 (P4) | Conversion | Side by side | Rollback |
|---|---|---|---|---|---|
| `docker/state.json` (W): `{global, folders}` engine choice | copy | same | Copy. | Diverges (rare). | Same. |
| `devices/state.json` (H): `{booted, made, lastUsed, lastDevice}` | copy `made` and `lastDevice` only | same | `booted` describes live simulators that belong to v2's hub, so Preview does not adopt them. | Both apps may drive the same simulator. Preview shows "booted by Faustian 2" and does not shut it down on exit. | Same. |
| `devices/shims/*`, `.off` (W): PATH shims for agents and terminals | `P/devices/shims/` | rewritten | Generated. The VS Code `environmentVariableCollection` keeps v2's absolute shim path in v2's terminals only (§2.5). | Separate shims. | v2 regenerates its own. |
| `devices/runs/<hex>.log`, `devices/derived/…`, `devices/expo-go/<ver>/` (H; caches) | `P/devices/…` (new) | same | Not copied: caches. Optional "Reuse v2's Expo Go download", which copies by `clonefile` on APFS. | Separate. | Same. |
| `devices/screenshots/*.jpg`, `recordings/*.mp4` (H) | not copied | same | Left where they are. | — | — |
| `<repo>/.faustian/runs.json` (`v: 1`, `devices/projects.js:129`) | in place | in place | Format frozen until P5. | Shared through the repo. | Same. |
| `browser/<id>/` sign-in browser profiles for the user's Chrome/Edge (`browser.js:29-62`) | **new** `P/browser/<id>/` | **adopted** | A Chromium profile can be open in only one browser process at a time (profile lock), so Preview cannot share it. Preview makes its own, and OAuth sign-ins open a fresh profile. At P4 v3 adopts v2's folder (same engine). | Separate. | Same folder. |
| `browser/open-<id>.sh/.cmd`, `<id>.opened` (W; absolute paths) | generated in `P/browser/` | regenerated | Generated. | Separate. | v2 regenerates. |
| `adapters/` (npm `--prefix`, run on the user's `node`) | **not copied**: `P/runtime/adapters/` on the bundled Node | `R/runtime/adapters/` | Reinstalled on demand at versions pinned by v3. v2's `adapters/` folder is never touched. | Separate. | v2's `adapters/` is intact. |

#### Logs, backups and updates

| v2 (writer) | Preview | v3 (P4) | Conversion | Side by side | Rollback |
|---|---|---|---|---|---|
| `faustian.log`, `.old` (W) | `P/logs/app.log` | `R/logs/app.log` | Not copied. | — | v2 keeps its own. |
| `selftest`, `selftest-files/*` (W) | — | — | Dropped (v2 developer aid). | — | — |
| `backups/before-restore-*.zip` (`format: 1`) | readable | readable | v3's restore reads format 1 and merges. v3's own backups are `format: 2` (adds sessions, settings, jobs, projects). v3 can still write format 1 for v2 ("Export for Faustian 2"). | — | v2 restores format 1 only. |
| `update.log` (S, macOS) | `P/logs/update.log` | `R/logs/update.log` | Not copied. | — | — |
| *(new)* `R/backups/pre-v3-<ts>/` | — | written at P4 | Full tree copy of Faustian-owned files (§2.7). Agent account folders, `devices/derived`, `expo-go`, `browser/` and `usage/usage.db` are excluded. | — | Source for `migrate rollback`. |

**Count:** about 40 v2 paths and path families, plus 6 inside repos. Every one is in a row above, or in §2.4 or §2.5. A CI test (MIG-1.9) builds a "v2-shaped home" from v2's own test fixtures and fails if any file it creates has no row in `migrate/v2-files.toml`, the machine-readable form of these tables.

### 2.4 Global slots outside `~/.faustian`

| Slot (v2 writer) | Preview | v3 (P4) | Side by side | Rollback |
|---|---|---|---|---|
| launchd `~/Library/LaunchAgents/dev.faustian.jobs.plist` (`jobs/alarm.js:209-237`) | `dev.faustian.preview.jobs` | same label, rewritten to `…/faustian hub tick` | Two agents, each ticking its own jobs (§2.6). | Snapshot restores the plist, then `launchctl bootout` + `bootstrap`. v2 rewrites it at hub start. |
| systemd `~/.config/systemd/user/faustian-jobs.{service,timer}` (`jobs/alarm.js:259-287`) | `faustian-preview-jobs.*` | rewritten | Same as above. | Restore, then `systemctl --user daemon-reload`. |
| Task Scheduler "Faustian Jobs" (`jobs/alarm.js:327-345`) | "Faustian Preview Jobs" | rewritten. The Store build calls the alias `%LOCALAPPDATA%\Microsoft\WindowsApps\faustian.exe hub tick` (as `msstore.js:13`). | Same as above. | `schtasks /Create /XML` from the snapshot. |
| `~/.local/bin/faustian` link (`cli/install.js:17, 59-84`); Linux `install.sh` (`~/.local/share/faustian`, `.desktop`, icon) | `~/.local/bin/faustian-preview` | relinked to v3 | Two names. | `migrate rollback` relinks to the v2 app if it is still installed. Otherwise it removes the link and says so. |
| Windows user PATH `HKCU\Environment\Path` + Inno `[Registry]` (`cli/install.js:44-49`, `faustian.iss:77-78`) | Preview's `bin\` added | v2's entry replaced by v3's | Both on PATH, different names. | Swap back (as `windowsPath`, never `setx`). |
| Store alias `faustian.exe` (`AppxManifest.xml`) | Preview product alias `faustian-preview.exe` | same product → same alias, now the Rust CLI | Separate products. | Store users cannot downgrade through the Store. Rollback means installing v2's zip, and both then share `~/.faustian`. |
| URL scheme `faustian://` (`patch-product.js:14`) | `faustian-preview://` | `faustian://` | Separate. | v2 re-registers itself at launch (Electron `setAsDefaultProtocolClient`). |
| macOS bundle id `dev.faustian.editor`, Windows AppUserModelId, Inno AppIds (`patch-product.js:13-25`) | `dev.faustian.preview`, new ids | taken over | — | Reinstalling v2 replaces the bundle. |
| **Claude macOS keychain item** `Claude Code-credentials-<sha256(NFC(dir))[:8]>` (`usage.js:86-142`) | unchanged (folders referenced) | unchanged | Shared, as R3 requires. | Unchanged. |
| VS Code's secret storage item (Electron safeStorage key in the keychain) | read once by the importer if V2G-1 exported it (§2.5) | — | — | — |
| Outside clients' MCP configs (pasted by the user; v2 never writes them) pointing at `~/.faustian/bin/faustian-mcp` | not touched | the path keeps working (rewritten script) | — | — |
| `<repo>/.faustian/attachments/` (`extension.js:862-893`) | in place | in place | Shared. | Same. |
| `<repo>/CLAUDE.md` → `AGENTS.md` symlink (`notes.js:179-181`) | in place | in place | Shared. | Same. |
| `~/Desktop` screenshots, `~/Downloads` save defaults | same | same | — | — |
| Temp: `faustian-update-*`, `faustian-report-*`, `faustian-pdf-*`, `faustian-devices/`; macOS `.Faustian.app.update-*` / `.old-*` beside the app | v3 uses `faustian-preview-*` prefixes | v3 prefixes | — | — |

### 2.5 VS Code state and settings

**Where VS Code keeps it.** VS Code names the user-data folder after `nameShort` = "Faustian" (`patch-product.js:7-34`): `~/Library/Application Support/Faustian`, `%APPDATA%\Faustian` (virtualized in the Store build: `%LOCALAPPDATA%\Packages\<PFN>\LocalCache\Roaming\Faustian`, per the `AppxManifest.xml:28-29` comment) and `~/.config/Faustian`. Extensions and `argv.json` live in `~/.faustian-editor` (`dataFolderName`). For extension `faustian.faustian`, `globalState` is one JSON value under that key in `User/globalStorage/state.vscdb` (SQLite, table `ItemTable(key, value)`). The importer **copies the file to a temp folder and opens the copy read-only**, so a running v2 can keep its lock.

| v2 state (where) | v3 home | Conversion | Side by side / rollback |
|---|---|---|---|
| `globalState faustian.updateOffered` (`updates.js:19`) | `R/run/update-state.json` `{offered}` | Dropped: the last offer belongs to the v2 feed. | — |
| `globalState faustian.previewBrowsers` (`previewbrowser.js:12`): `{sessionId: [{id,url,title}]}` | `R/sessions/<chatId>/preview.json` | Converted for imported chats: URLs and titles only. Cookies cannot come (D7). | v2 keeps its own. |
| `globalState faustian.shell.bellSeen`, `bellMuted`, `bellQuiet` (`shell/panels/bell.js:14-39`) | `settings.json`: `notifications.mutedUntil`, `notifications.quiet{chats,projects,noDone,errorsOnly}` | `bellSeen` is dropped; the others are copied. | Diverges. |
| `globalState faustian.shell.giveAccount` (`shell/panels/command.js:16`): `{folder: accountId}` | `R/state/folder-accounts.json` | Copied. | Diverges. |
| `globalState faustian.groups.rules` (`shell/groups.js:9`) | `settings.json` `groups.{order, switchOnFull, oneGroup}` | Copied. | Diverges. |
| `globalState faustian.shell.welcomed`, `vscodeImported` (`shell/welcome.js:18-19`) | — | Dropped. v3 runs its own first-run flow, and the import replaces "welcomed". | — |
| `globalState faustian.shell.notifyTypes` (`shell/panels/notifytypes.js:4`) | `settings.json` `notifications.types{kind:{desktop,phone,sound}}` | Copied. | Diverges. |
| `workspaceState faustian.kod.filter` (`shell/kod.js:180`; per workspace) | `R/state/workspaces/<hash(folder)>.json` `{kodFilter}` | Read from `User/workspaceStorage/*/state.vscdb`, matched to a folder through `workspace.json`. Best effort. | — |
| **`secrets faustian.remote.namedTunnelToken`** (`remote/client.js:22, 161`; encrypted with Electron safeStorage) | OS keychain: service `dev.faustian` (Preview `dev.faustian.preview`), account `remote.namedTunnelToken` | v3 cannot read Electron's encrypted value safely. **V2G-1's export command** writes it, only with the user's consent, into `export/secrets.json` (0600). The importer moves it into the keychain and deletes the file. Without the export, the user pastes it again. The setting page says so. | v2 keeps its own copy. |
| `globalStorageUri/faustian.faustian/{tab-icons,kod-avatars,project-icons}/` (generated SVG caches) | `R/cache/icons/` | Not copied; regenerated. | — |
| VS Code user `settings.json` and `keybindings.json`, which v2 also writes (`shell/vscode-import.js:98-104`, backups as `*.yedek`) | `R/settings.json`, `R/keymap.json` | `faustian.*` keys go through the table below. `editor.*`/`workbench.*`/`terminal.*` go through 06's import table (the same code as `settings import --from faustian2`). Keybindings are imported only where a command maps. A report lists everything skipped. | v2 keeps its own. |
| `environmentVariableCollection`: PATH += `~/.faustian/devices/shims`, `FAUSTIAN_TERMINAL=1` (`devicesui.js:77-83`) | v3 terminals get `P|R/devices/shims` from `faustian-term` | — | VS Code persists the old entry in v2's terminals only. Harmless. |
| Webview states: chat `{accountId, sessionId, cwd, nickname, draft}` (`media/chat.js:283`), shell `{archived}`, history view `{view, rp}` | — | **Dropped.** The chat state duplicates `open-chats.json` (which also holds `draft`). `archived` and the history view filters are UI ephemera. | — |
| Phone page `localStorage` (`media/remote/app.js`), on the phone | — | Not on the computer, so nothing to migrate. The phone pairs again with Preview. | — |
| `product.json` paths (`dataFolderName .faustian-editor`, user-data folder "Faustian") | — | The importer reads them once and never writes them. `~/.faustian-editor/extensions` is listed for 06's "your VS Code extensions" report only. | v2 keeps them. Uninstalling v2 leaves them, as today. |
| `configurationDefaults` (theme "Faustian Dark", editor fonts and so on; `package.json`) | v3 built-in defaults | Not imported. Only *user-changed* values are imported. | — |

**`faustian.*` settings** (`package.json` contributes.configuration, plus `origin/main`'s `mcp.sameWorkFree` and `projects.closeFinishedChats`):
- They map to `R/settings.json` with the `faustian.` prefix dropped, because the file belongs to Faustian.
- Values are copied unless the table says otherwise. Defaults are not written.
- `faustiand` validates them against `schema/settings.json` (11-deep §10).

| v2 key(s) | v3 key | Note |
|---|---|---|
| `checkForUpdates`, `updateChannel` (`build`/`stable`/`beta`) | `update.check`, `update.channel` (`auto`/`stable`/`preview`) | `build`→`auto`, `beta`→`preview` |
| `shell.enabled` | — | Dropped: v3 is the shell (00 §1) |
| `autoPreview`, `agentNames`, `agentNamesCustom`, `chats.sleepAfterMinutes`, `browser.agents`, `cli.unattendedAutoApprove` | same names | `browser.agents` and `cli.unattendedAutoApprove` are safety-weakening keys (11 §10): they are imported, but listed on the report page |
| `devices.*` (7 keys) | `devices.*` | `androidSdk` is checked to exist |
| `remote.methods`, `lanPort`, `expiryHours`, `whenExpired`, `keepAwake`, `namedTunnelHostname`, `pageUrl` | `phone.*` | **Preview forces `phone.lanPort = 47322`** when the v2 value is 47321 (05-deep §2.6). `pageUrl` is imported only if it is not the v2 default. |
| `mcp.agents`, `agentReach`, `agentsMayStart`, `sameWorkFree` | `mcp.*` | — |
| `machines.*` (7 keys) | `computers.*` | `name` gets a " (Preview)" suffix in Preview |
| `projects.agentsMayClaim`, `agentsMayCreate`, `contextChars`, `closeFinishedChats` | `projects.*` | — |
| `docker.enabled`, `engine`, `terminalLocation` | `docker.*` | `terminalLocation` `editor`/`panel` → `tab`/`panel` |
| `resources.gauge` | `resources.gauge` | — |
| `jobs.*` (12 keys) | `jobs.*` | Mirrored into `jobs/settings.json` for v2 (§2.3) |
| `window.zoomLevel`, `workbench.colorTheme`, `preferredDark/LightColorTheme`, `window.autoDetectColorScheme` (written by v2's settings page) | `ui.zoom`, `ui.theme.{dark,light,followSystem}` | Theme names are mapped by 06's theme importer |
| `workbench.colorCustomizations` `tab.activeForeground`/`tab.activeBorderTop` (**v2 rewrites these on every tab focus**, `extension.js:1969-1986`) | — | **Dropped.** These are v2 runtime artefacts, not the user's choice. Other keys in that object go through 06's table. |

### 2.6 Jobs: moving ownership without running twice

The v2 guard release (V2G-4) adds `~/.faustian/jobs/owners.json`, written with a lock file `jobs/owners.lock` (O_EXCL create, stale after 30 s):

```json
{ "v": 1, "jobs": { "morning": { "owner": "faustian-preview", "since": "2027-05-01T09:00:00Z", "root": "~/.faustian-preview" } } }
```

- v2's scheduler (`jobs/service.js`) skips any job whose owner is not `faustian2` (or that has no entry). Preview runs only jobs it owns.
- **Without the guard release**, Preview treats every v2 job as read-only and offers no "Move" button. The run-once guarantee then holds by construction.

```mermaid
sequenceDiagram
  participant U as User (Preview UI or `faustian-preview job move morning`)
  participant P as Preview hub
  participant FS as ~/.faustian/jobs
  participant V as v2 hub (guard release)
  U->>P: job.move {id: morning, to: preview}
  P->>FS: create owners.lock (O_EXCL) or retry 3x 200 ms
  P->>FS: read morning.json, state.json[morning] (lastOccurrence), runs.jsonl lines
  P->>P: write P/jobs/morning.json, P/jobs/state.json entry (same lastOccurrence)
  P->>FS: owners.json.jobs.morning = {owner: faustian-preview}  (temp + rename)
  P->>FS: remove owners.lock
  V->>FS: next tick reads owners.json → skips morning
  P->>P: next tick: morning due? lastOccurrence prevents re-firing the slot v2 already ran
  Note over P,V: "Move back" is the same with roles swapped; a run in progress blocks the move (exit 11 conflict)
```

**Test (MIG-1.7):** both hubs tick on the same fake-clock minute for 7 simulated days, with one job moved in the middle. Every occurrence must run exactly once (`runs.jsonl` of both, merged).

### 2.7 Flows

**A. Preview's first start (P1–P3)**

```mermaid
sequenceDiagram
  participant App as Preview app (or `faustian-preview migrate import`)
  participant Imp as faustian-migrate
  participant V2 as v2 (if running; guard release)
  participant Src as ~/.faustian (read-only)
  participant Dst as ~/.faustian-preview
  App->>Imp: plan(source=~/.faustian)
  Imp->>Src: stat every file listed in v2-files.toml
  Imp-->>App: plan {items, bytes, warnings: ["v2 is running", "3 open chats"]}
  App->>App: "Bring over from Faustian 2?" shows counts (accounts, chats, usage months, jobs)
  opt v2 is running and has the guard release
    App->>V2: `faustian export-for-v3` over v2's hub socket (V2G-1) → flush + snapshot into ~/.faustian/export/<ts>/
    Imp->>Src: read from export/<ts>/ instead of live files
  end
  loop each item (resumable)
    Imp->>Src: read (stream), sha256
    Imp->>Dst: write .import/<run>/<file>, fsync, rename into place
    Imp->>Dst: import.json append item {action, sha256}
  end
  Imp->>Src: re-hash every read file; if any changed during the run, re-import that file (≤ 3 rounds), then warn
  Imp-->>App: report (copied, referenced, rebuilt, skipped with reasons)
```

**B. Cutover (P4): v3 adopts `~/.faustian`**

1. **Preconditions.** No v2 window is running. A v2 hub with no windows gets `quit` (05-deep §2.6). If v2 windows are open, the app asks "Close Faustian 2 to finish". The free disk space must be ≥ 2 × the size of the snapshot set.
2. **Snapshot.** Copy every Faustian-owned file (the §2.3 rows marked "same file" or "rewritten", plus the slot files of §2.4) to `R/backups/pre-v3-<ts>/`, keeping relative paths, modes and links. Write `snapshot.json` with sha256 per file. Verify, then fsync.
3. **Write `schema.json`** (`v: 3`, `adopted_at`) and **`owner.json`** (`app: faustian3`, empty slots).
4. **Additive work:**
   - build `R/sessions/index.json` from `open-chats.json`;
   - build `R/settings.json` from VS Code settings;
   - rebuild `R/cache/*`;
   - install adapters into `R/runtime/`.
5. **Take the slots, one at a time.** Each is recorded in `owner.json.slots` right after it succeeds: hub, jobs alarm, MCP launcher, CLI link, URL scheme, Windows PATH.
6. **Preview data.** If `P/import.json` is newer than v2's last write, offer "Use my Preview data instead". This merges P's sessions, usage lines, jobs it owns, and accounts made in P (referenced by absolute path) into R.
7. **Report.** Show a one-page "What moved" report. `faustian migrate status --json` gives the same.

**C. Rollback (P4 → v2)**, `faustian migrate rollback [--yes] [--json]`, also offered by the v2 guard release when it finds `owner.json`:

1. Stop `faustiand`: drain, then exit (05-deep §2.4).
2. For each slot in `owner.json.slots`, in reverse order, restore the v2 file from the snapshot and re-register it (launchctl, systemctl, schtasks, PATH, link).
3. Restore the snapshot's copies of v2-shaped files that v3 *rewrote*. By R2 there are only three: `bin/faustian-mcp`, `bin/faustian-jobs` and `jobs/alarm-task.xml`. Other v2 files are left as they are, because v3 only added to them. **The user's new work (usage lines, new accounts, moved jobs) survives.**
4. Rename `owner.json` → `owner.v3-rolled-back.json`. Keep `schema.json`, which v2 ignores.
5. Print the next step: "install Faustian 2 from <release URL>". Exit 0.

### 2.8 Edge cases

| Case | Behaviour |
|---|---|
| v2 writes while the importer reads (no guard release) | Copy, then re-hash. A changed file is re-imported up to 3 times. JSONL files are read up to the byte length seen at the start, so a half-written last line is dropped and picked up on "Import again". |
| Huge usage log (hundreds of MB) | Streamed in 1 MB blocks. Progress is shown per file. The UI thread never reads (09 B17). |
| Disk full during import or snapshot | The temp file fails, nothing is renamed, `import.json` says `failed` with `ENOSPC`, and the next run resumes. The snapshot needs the free-space precondition; without it, cutover does not start. |
| Account folder missing (deleted outside) | The card is imported with `missing: true`, and the UI offers "Sign in again". |
| Paths with non-NFC names (macOS), long paths (Windows > 260) | Paths are compared after NFC normalisation. Windows uses `\\?\` long paths. The keychain hash uses the stored string as is (R3: never renormalise `directory`). |
| Socket path too long (`hub.sock` ~104-byte limit) with a long home path | The same rule as v2 (`platform.js:23-28`). Preview's extra 8 characters are checked at start. Above the limit, v3 uses `$TMPDIR/faustian-preview-<uid>/hub.sock`, recorded in `run/hub.json`. |
| Windows Store v2 → Preview: VS Code settings are inside another package's `LocalCache` | Read `%LOCALAPPDATA%\Packages\<v2 PFN>\LocalCache\Roaming\Faustian\User\…` directly. If the ACL refuses, skip settings and say so (MIG-1.5 checks this on CI). |
| The user deletes `~/.faustian-preview` | The next start offers the import again. Nothing in v2 is affected. |
| The user runs two v3 stable instances (two OS users) | Each has its own home, so nothing is shared. |
| Downgrade v3 → older v3 (P5) | `schema.json.v` higher than the binary knows → open read-only with "This data was written by a newer Faustian", and offer `update apply`. |
| A teammate on v2 in a shared repo | `.faustian/project/` and `.faustian/runs.json` stay at `v: 1` until P5. A CI test round-trips v3-written items through v2's parser (MIG-1.8). |

### 2.9 The v2 guard release (2.x, before any public v3 build)

| Change | v2 file | Detail |
|---|---|---|
| **Never cross a major version** | `updates.js` `newerRelease` | Skip releases whose major differs from the running major, unless the release body carries `<!-- faustian-cutover -->` (P4). v3 Preview is also published from the separate v3 repo (00 Q24). |
| **Progress, resume and stall timeout in v2's own updater** | `macupdate.js` / `winupdate.js` `download` | Stream to a `.part` file. Report `withProgress` increments from `content-length`. Resume with `Range` after a cut (up to 5 retries). Stall timeout 30 s. This fixes today's 11 silent minutes **before v3 exists** (V2G-5). |
| **Honour `owner.json`** | `remote/client.js:169-178`, `remote/hub.js` start | If `owner.json.app == "faustian3"` and `R/run/faustiand.lock` is held, do not start or replace a hub. Show "This data is now managed by Faustian 3. [Open Faustian 3] [Roll back…]". `quit`/`off` is never sent to a protocol-4 hub. |
| **Export hook** | new command `faustian.exportForV3` and Link op `v2.export` | Flush `open-chats.json`, then copy the Faustian-owned files into `export/<ts>/`. With consent, also write the tunnel token into `export/<ts>/secrets.json`. |
| **Job ownership** | `jobs/store.js:16` (reserve `owners.json`, `owners.lock`, `*.v3.json`), `jobs/service.js` tick | Skip jobs not owned by v2 (§2.6). |
| **Wider account roots** | `extension.js:1552, 1578` | Accept `~/.faustian-preview/accounts/` for sign-in and removal checks (R3, rollback row). |

---

## 3. The v3 release pipeline

### 3.1 Repositories, versions and channels

- **Repo:** the separate v3 repo (00 Q24): private in P0–P1, public from P2. The update feed and install scripts live on that repo's GitHub Pages: `https://<pages>/v3/feed/…` and `/install.sh`.
- **Versions:** semver. v3 Preview tags are `v3.0.0-beta.N`; RCs are `v3.0.0-rc.N`; stable is `v3.x.y`.
  - Nightly builds are `3.0.0-nightly.<YYYYMMDD>.<run>`. They go to the feed's `nightly` channel only, never to stores.
  - The MSIX version map stays v2's (`build/windows/msix-version.js`): `3.0.(patch×1000+stage).0`, so 3.x > 2.x for the Store update at P4. Nightly is not mapped.
- **Channels:**

| Channel | Who | Built from | Stores |
|---|---|---|---|
| `nightly` | owner and team (P1) | every green `main`, once a day if changed | none |
| `preview` | P1 internal → P2 closed → P3 open beta; stays after GA as the Insiders channel | `v*-beta.N` / `v*-rc.N` tags | Store "Faustian Preview" (separate product); snap `faustian-preview` only if the owner wants it (Q6) |
| `stable` | everyone, from P4 | `v3.x.y` tags | Store "Faustian", snap `faustian` stable, apt `stable`, Homebrew |

### 3.2 Pipeline overview

```
 tag v3.0.0-beta.7 ─┬─► release.yml ── plan ─┬─ build-linux  (x64: ubuntu-22.04, arm64: ubuntu-22.04-arm)  ─┐
                    │                       ├─ build-windows (x64: windows-2025, arm64: windows-11-arm)    ─┤
                    │                       └─ draft release + per-target upload as each job ends ─────────┤
                    ├─► mac.yml (pool=arm64)   ─┐ each builds darwin-arm64 AND darwin-x64, signs, notarizes  │
                    ├─► mac.yml (pool=intel)   ─┤ first to finish claims "mac" and uploads; others exit 0    │
                    └─► mac.yml (pool=self)    ─┘                                                            │
                                                                                                             ▼
 finalize.yml (on workflow_run of any of the above, and every 15 min while a draft is open):
   per target: smoke test (install, start, hub answers, CLI answers, update-from-previous, uninstall)
   → symbols upload → delta build (vs last 2 versions) → feed entry signed (environment "feed")
   → publish target to the channel (preview: as soon as that target is smoke-green; stable: all 6 + gates)
   → after all targets: release published, Store/snap/apt/brew/winget steps, site rebuild
```

### 3.3 Jobs, runners and time budgets

All runner labels are from GitHub's hosted runner reference [R1]. The targets are 09's: `cargo` release build with thin LTO plus `sccache` on a GitHub cache. Times are estimates to be measured in REL-0.7.

| Job | Runner (public repo) | Fallback | What it does | Budget (warm) |
|---|---|---|---|---|
| `plan` | `ubuntu-latest` | — | Version from tag, channel, matrix, check that the environments exist, open the draft release (idempotent) | 1 min |
| `build-linux-x64` | `ubuntu-22.04` (glibc 2.35 floor) | `ubuntu-24.04` + `cargo zigbuild --target x86_64-unknown-linux-gnu.2.35` | Rust workspace, Node SEA hub, tar.gz, deb, `faustian-server` tar.gz | 15–20 min |
| `build-linux-arm64` | `ubuntu-22.04-arm` (4 vCPU public) | cross from x64 with zigbuild (tests then run on the arm runner later) | Same as above | 15–25 min |
| `build-windows-x64` | `windows-2025` | `windows-2022` | Rust, SEA, zip, Inno installer, MSIX (unsigned), `faustian-server` zip | 20–25 min |
| `build-windows-arm64` | `windows-11-arm` | cross from x64 (`aarch64-pc-windows-msvc`; MSVC cross tools) | Same as above | 20–30 min |
| `build-mac` (×3 pools) | `macos-latest` (arm64, 3 vCPU M1) · `macos-26-intel` / `macos-15-intel` · `[self-hosted, macOS, ARM64, release]` | sign and notarize on Linux with `rcodesign` (§3.5) | Both arches (`aarch64-` and `x86_64-apple-darwin`; cross-compiling between Mac arches is ordinary Rust), sign, notarize, staple, DMG + zip, `faustian-server` tar.gz | 25–40 min per pool |
| `snap` | `ubuntu-24.04`, `ubuntu-24.04-arm` | — | `snapcraft pack` from the tarball (v2's `snap.yml` shape), install, smoke test | 8 min |
| `smoke-<target>` | the same OS/arch label as the target; Mac arm64 smoke on `macos-latest` **or** self-hosted | Intel can smoke only x64 | `build/smoke/<os>.sh`: install from the artifact, start headless with `--bench smoke`, `faustian status --json`, `faustian update apply` from the previous release to this one through a local feed, uninstall | 5–10 min |
| `symbols` | `ubuntu-latest` | — | `sentry-cli debug-files upload` for dSYM/PDB/DWARF; also keeps them as a 1-year private artifact | 2 min |
| `deltas` | `ubuntu-latest`, matrix per target | — | §3.9: per-file bsdiff-style deltas from the last 2 versions of the channel. About 4 min and up to 4 GB RAM per large binary per base version (measured). | 8–10 min |
| `feed` | `ubuntu-latest`, environment `feed` (required reviewer for `stable`) | — | Write and sign `feed/v1/<channel>.json` (§3.8), deploy Pages | 2 min |
| `store-preview` / `store` | `windows-latest`, environment `store` | manual upload (v2's way) | `msstore publish` of the `.msixbundle` (P3, `STORE.md` "Later") | 5 min + certification (1–3 days) |
| `apt` | `ubuntu-latest`, environment `apt` | — | Add the debs to the repo, sign `InRelease` (Ed25519 GPG key), publish to Pages or R2 (P3) | 3 min |
| `brew`, `winget` | `ubuntu-latest` | manual PR | Bump the tap cask and formula; `wingetcreate update --submit` for the portable `faustian-server` (P3) | 2 min |

**Total wall time for a Preview tag** (warm caches, no queue): about 45–60 minutes to the first platform live, and about 70 minutes to all six. Linux and Windows are live after ~35 minutes no matter what the Mac queue does (D3).

**Caches and secrets:**
- `sccache` with the GitHub Actions cache backend per target; `Swatinem/rust-cache` for `target/` on PR lanes only (10's lanes).
- Signing material lives only in environments: `mac-signing` (cert p12, notary API key), `feed` (online release key), `store` (Partner Center client secret), `apt` (GPG subkey). `preview` tags may use them without a reviewer; `stable` tags need the owner's approval.

### 3.4 macOS capacity: three pools, first finisher wins

**Why:**
- `macos-latest` (arm64) queues for hours when GitHub is short. That is the "was not acquired by Runner" failure that `retry.yml` retries, and it made beta.20 wait four times.
- Intel hosted runners are a bridge only. GitHub says Intel macOS support ends with the macOS 15 image's retirement in fall 2027 (one tracker quotes August 2027) [R2]. By 00's timeline, v3 cuts over in 2028, after Intel runners are gone.
- Building macOS from Linux with an Apple SDK is technically possible, but the Xcode and Apple SDKs agreement allows use only on Apple-branded hardware [R3]. **Not adopted.**

**Design:**

1. `mac.yml` runs on the same tag push, with a matrix `pool: [arm64, intel, self]` and `fail-fast: false`. Each leg is a separate job, so a stuck leg does not block the others.
   - The `self` leg runs only if a self-hosted runner with the label `release` is online; `plan` checks this through the API.
   - Self-hosted runners serve only tag builds of this repo, never PRs from forks (09's rule).
2. Each leg builds both Mac targets, signs, notarizes and staples. Then it **claims**: it uploads a zero-byte asset `mac.claim` to the draft release. GitHub refuses a second asset with the same name (HTTP 422), so exactly one leg wins.
   - The winner uploads its 6 files (2 DMGs, 2 zips, 2 server tarballs) and replaces `mac.claim` with `mac.done` (run id and sha256 list).
   - A leg that loses the claim exits 0, marked "superseded".
3. `finalize.yml` sees `mac.done`. It cancels any Mac runs still queued for this tag (`gh run cancel`) and goes on with the Mac smoke tests.
4. **Stale claim:** a `mac.claim` older than 45 minutes with no `mac.done` is deleted by `finalize.yml`, which then re-dispatches `mac.yml` for the pools that are not running.
5. **Signing fallback:** if no leg has started after 60 minutes, `finalize.yml` posts a notice in the run summary. Preview Linux and Windows are already live (D3). The owner may then:
   - start the `self` leg on a local Mac (`gh workflow run mac.yml -f pool=self`), or
   - for the signing half only, build unsigned on whatever Mac gets a slot, then sign and notarize on Linux with `rcodesign` (REL-0.2), so that Mac minutes cover only the compile.
6. **Arch tests:** an Intel leg cannot run arm64 tests, because Rosetta works only the other way. For `preview`, darwin-arm64 goes live after its smoke test on any arm64 Mac (hosted or self). For `stable`, the arm64 smoke test on real arm64 is required, and the self-hosted Mac guarantees it.

**Owner action (Q1):** buy one Apple-silicon Mac mini for release builds, separate from 09's perf machine R-mac, so build load never disturbs the timings. Alternatives to price in P0: a cloud Mac from a hosted provider.

### 3.5 Signing and notarization

**macOS.**

| Executable (inside `Faustian.app/Contents/`) | Entitlements | Why |
|---|---|---|
| `MacOS/Faustian` (GPUI app) | `device.audio-input`, `device.camera`, `automation.apple-events`; **no** JIT, no `disable-library-validation`, no `allow-dyld-environment-variables` | WKWebView runs its JIT in Apple's own processes. Terminals and agents run other programs that may ask for TCC (round 1 §4.1). Drop the two v2 entitlements kept only for Electron (`build/macos/entitlements.plist`). |
| `MacOS/faustiand` (Node SEA) | `cs.allow-jit`, `cs.allow-unsigned-executable-memory` | V8 |
| `MacOS/faustian` (CLI, also `faustian-mcp`), `MacOS/faustian-term` | none | plain Rust |
| `Helpers/faustian-crash` (if separate; §3.10) | none | — |

- **Order:** sign inside-out, as v2's `sign.sh` already does: loose Mach-O, then helpers, then the app. Every signature uses `--options runtime --timestamp`.
- **Notarize** with `xcrun notarytool submit --wait --timeout 60m` on a zip of the `.app`. Staple the app, build the DMG, sign the DMG, notarize and staple the DMG. Check with `spctl --assess` (v2's `notarize.sh` flow).
- **Standalone CLI** in `faustian-server-*-darwin-*.tar.gz`: signed and notarized as a zip. A bare Mach-O cannot be stapled, so Gatekeeper checks it online. Files fetched by `curl` carry no quarantine flag in any case.
- **Notary outage:** retry 3 times with 5, 15 and 30 minutes of backoff. Preview goes live without Mac (D3). Stable waits.
- **Linux fallback:** `rcodesign` (apple-codesign) signs Mach-O and bundles, notarizes and staples from Linux and Windows [R4]. REL-0.2 proves it with our Developer ID p12 and App Store Connect key, and compares the result with `codesign -dvvv` and `spctl` on a Mac.

**Windows.**
- **MSIX:** built unsigned. The Store signs it, as today. CI's install and WACK tests sign with a throwaway self-signed certificate (v2's `windows.yml` does this already).
- **Zip and installer:** unsigned (round 1 §4.2). Users with **Smart App Control** on are blocked from unsigned files [R5]. So the download page sends Windows users to the Store first, and the zip is labelled "advanced".
- **Authenticode:** only if an eligible signing option appears (00 Q29).

**Linux.**
- **Snap:** signed by the Store.
- **deb repo:** signed with an Ed25519 GPG subkey (round 1 S6: `Signed-By`, SHA-256 bindings).
- **Tarball and server bundle:** covered by the signed feed and a `SHA256SUMS` + `SHA256SUMS.minisig` on each release.

**Update and install signatures (D6).**

```
root key (Ed25519, offline: hardware token or paper backup, owner only)
   └─ signs  keys.json  {v:1, keys:[{id:"rel-2027", pub:"…", notAfter:"2028-06-30"}, …], sig}
        └─ release key "rel-2027" (online, in environment "feed")
             └─ signs feed/v1/<channel>.json, SHA256SUMS.minisig, install.sh's manifest
```

- The app embeds the **root public key** only. It accepts a feed signed by a release key that `keys.json` lists and that has not passed `notAfter`.
- **Rotation:** yearly, by publishing a new `keys.json`.
- **If the release key is compromised:** publish `keys.json` without it and with a `revoked` list. Clients refuse feeds signed by revoked keys. The root key never touches CI.

### 3.6 MSIX for the Microsoft Store

**What Microsoft's page says** [R6], `PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY` (Windows 10 1703+, "relevant only to win32 applications converted to … packages"):
- `BREAKAWAY_ENABLE_PROCESS_TREE` (0x01): the process being created *will create any child processes outside of the desktop app runtime environment*.
- `BREAKAWAY_DISABLE_PROCESS_TREE` (0x02): its children are created inside. The policy is inherited.
- `BREAKAWAY_OVERRIDE` (0x04): the process being created *will run inside* the environment. This applies only to that process.

Round 1 read OVERRIDE as "break away". That is wrong: Windows App SDK's RestartAgent uses it to put a relaunched app back into the package.

**v3 design:**
- The packaged `Faustian.exe` starts `faustiand.exe` with `ENABLE_PROCESS_TREE`. `faustiand` keeps package identity, but everything it starts runs outside: agents, `faustian-term` and the shells under it, `npm`, `git`, `cloudflared`.
- `faustiand` writes only to `~\.faustian`, which is not under AppData, so virtualization does not touch it (`STORE.md`).
- Two points stay open for S9: STORE.md's warning that this "is not documented as a way out of virtualization", and the page's odd line that ENABLE is "the default for processes for which no policy has been set".

**S9 checks (REL-0.3)**, on Windows 11 24H2 x64 and arm64 hosted runners. Each check is run with ENABLE on the hub, and also with no flag as the control. Each is asserted in the real profile, not the package's `LocalCache`:

1. `npm i -g cowsay` from a shell under `faustian-term` lands in the real `%APPDATA%\npm`.
2. `pip install --user` lands in the real `%APPDATA%\Python`.
3. `setx FOO 1` writes the real `HKCU\Environment`.
4. `gh auth status` reads the real `%APPDATA%\GitHub CLI`.
5. ConPTY works for the broken-away shell.
6. `faustiand` can execute `faustian-term.exe` from the WindowsApps install folder by path.
7. After an MSIX update, running children keep working until restart.
8. WACK passes.

**Outcomes and manifests:**

| Outcome | Manifest | MinVersion | Notes |
|---|---|---|---|
| **A: breakaway works** (preferred) | `runFullTrust` only. Default write virtualization stays on, with **no exclusions** and no `unvirtualizedResources`. | 10.0.17763.0 (1809, ConPTY) | Windows 10 users come back (00 Q27). Certification notes cite the documented API. |
| **B: breakaway is not enough** | v2's manifest: 4 excluded folders + `HKCU\Environment`, `unvirtualizedResources` with v2's justification (`STORE-justification.md`; Windows Terminal is a precedent, round 1 S4) | 10.0.22000.0 | Port `msstore.test.js`, which keeps the exclusion list and the justification in step. |
| **C: B is refused again** | plan B: full virtualization, `runFullTrust` only | 10.0.17763.0 | Known breakage listed in `STORE.md`. The listing says "install agent CLIs from a terminal outside Faustian". |

- **Candidates for outcome B, added only with a written reason each:**
  - `%LOCALAPPDATA%\pnpm`: pnpm's global store and bin.
  - `%APPDATA%\uv`, `%LOCALAPPDATA%\uv`: uv tool installs.
  - `%LOCALAPPDATA%\Programs`: per-user installers run from a terminal.

  Tools that install under the user's home but outside AppData need no exclusion: `~\.cargo`, `~\.bun`, the Claude Code native installer in `~\.local\bin`, and Faustian's own `~\.faustian`.
- **v3's `AppxManifest.xml` (all outcomes):**
  - `Application Id="Faustian" Executable="Faustian.exe"`.
  - The `uap5:AppExecutionAlias` `faustian.exe` points **straight at the Rust CLI** `faustian.exe` with `desktop4:Subsystem="console"`. v2's `launcher.cs` and `cli/launch.js` go away (11-deep §14).
  - `uap:Protocol Name="faustian"` (Preview: `faustian-preview`).
  - `desktop:StartupTask` is **not** used: the jobs alarm goes through Task Scheduler and the alias, as v2 does (`msstore.js`).
- **WebView2:** declared as a dependency (Evergreen). If it is missing, the app shows a clear error with a link.
- **Preview product:** its own reserved name and identity ("Faustian Preview"), its own PFN and its own alias name.
- **Package flights** on the main product are used for RCs before P4 (round 1 S3b).
- **Submission:** manual in P1–P2. From P3, `msstore publish` from the `store` job (`STORE.md` "Later"), after the Entra app setup.
- **Version map:** v2's `msix-version.js`, unchanged, ported to `xtask msix-version`. A unit test keeps the v2 examples (`2.0.0-beta.4 → 2.0.304.0`) and adds `3.0.0-beta.1 → 3.0.301.0 > 2.x`.

### 3.7 Linux packages

| Package | Phase | Build | Contents | Install and update |
|---|---|---|---|---|
| `Faustian-Preview-<v>-linux-<arch>.tar.gz` | P1 | `xtask dist linux` | `faustian-app`, `faustian`, `faustiand` + Node, `faustian-term`, `install.sh`, `.desktop`, icons, completions | `install.sh` (v2's `build/linux/install.sh` grown up): copies into `~/.local/share/faustian-preview/<v>/`, points the `current` link at it, links `~/.local/bin/faustian-preview`, writes the `.desktop` file with `x-scheme-handler/faustian-preview`. The updater swaps `current` atomically (§3.9). |
| snap `faustian` (classic, core24) | P4 (beta → stable) | v2's `snap.yml` shape on the tarball | as above, plus `stage-packages` for WebKitGTK 4.1 | snapd. The updater stands down (`$SNAP`, as `snap.js`). |
| deb `faustian` / `faustian-preview` and `faustian-server` | P3 | `cargo-deb` | `/opt/faustian/…`, `/usr/bin/faustian` link, `/usr/share/applications`, completions, man pages, `/usr/lib/systemd/user/faustiand.service` (server) | apt repo at `…/apt stable main` and `… preview main`. Key in `/usr/share/keyrings/faustian.gpg`, `Signed-By:`. The updater stands down (it detects `dpkg -S` ownership). |
| rpm | on demand | `cargo-generate-rpm` | same | `rpmsign` |

**Dependencies, declared in the deb and checked by the tarball's first run:**
- `libwebkit2gtk-4.1-0 (>= 2.40)`, `libgtk-3-0`, `libxkbcommon0`, `libvulkan1 | mesa-vulkan-drivers`, `libsecret-1-0` (keychain). WebKitGTK 2.40 is the floor, because the island host hands each envelope to the page with `webkit_web_view_call_async_javascript_function`, which came in 2.40.
- `xdg-utils`

If WebKitGTK is missing, the tarball prints the exact `apt`/`dnf`/`pacman` line and exits with code 1.

### 3.8 Update channels and the feed

**Feed file:** `feed/v1/<channel>.json`. Schema at `schema/update-feed.v1.json` (JSON Schema 2020-12). As a Rust type in `faustian-update`:

```rust
#[derive(Serialize, Deserialize)]
pub struct Feed {
    pub v: u32,                         // 1
    pub channel: Channel,               // stable | preview | nightly
    pub generated: String,              // RFC 3339
    pub releases: Vec<Release>,         // newest first, at most 20
    pub sig: Signature,                 // over the canonical JSON (JCS, RFC 8785) of everything except `sig`
}
pub struct Signature { pub key_id: String, pub ed25519: String /* base64 */ }
pub struct Release {
    pub version: semver::Version,       // 3.0.0-beta.7
    pub published: String,
    pub notes_url: Url,
    pub rollout: f32,                   // 0.0–1.0, staged rollout fraction
    pub pulled: bool,                   // kill switch: never offer; clients on it are offered the newest non-pulled
    pub critical: bool,                 // security fix: shown as urgent, still asks
    pub min_from: Option<semver::Version>, // oldest version that may update straight to this one (else via an intermediate)
    pub major_gate: bool,               // true for the first 3.x seen by a 2.x client (cutover) → consent dialog
    pub targets: BTreeMap<Target, Artifact>, // per-platform publish (D3): a missing target = not yet for that platform
}
#[derive(Serialize, Deserialize, Ord, PartialOrd, Eq, PartialEq)]
pub enum Target { DarwinArm64, DarwinX64, LinuxX64, LinuxArm64, WindowsX64, WindowsArm64 }
pub struct Artifact {
    pub kind: ArtifactKind,             // app-zip | app-tar | win-zip | win-setup | server-tar | server-zip
    pub url: Url,                       // GitHub release asset (Range-capable, measured)
    pub mirrors: Vec<Url>,              // optional, tried in order after url fails
    pub size: u64,
    pub sha256: String,
    pub files: Url,                     // per-file manifest (path, size, sha256, mode) for deltas and repair
    pub deltas: Vec<Delta>,
    pub mac_team: Option<String>,       // expected codesign TeamIdentifier (macOS)
}
pub struct Delta { pub from: semver::Version, pub url: Url, pub size: u64, pub sha256: String }
```

**Client rules:**
- Check 15 s after start, then every 6 h, as v2 does. The client sends no identifiers: one GET of a static file, with `If-None-Match`.
- **Rollout bucket:** `u = first 4 bytes of sha256(install_id ‖ version) / 2^32`. The version is offered when `u < rollout`. `install_id` is a random 128-bit value in `R/run/install-id` that never leaves the machine.
- **Channel:** the user's `update.channel`, or the channel the build came from (`auto`). Moving stable → preview takes the newest preview. Moving preview → stable waits until stable is ≥ the installed version. It never downgrades unless the user runs `faustian update apply --version X --allow-downgrade`.
- **Major gate:** a different major is never installed without a dialog (CLI: `--yes` plus `--allow-major`).
- **Install kinds that stand down:** Store (`Package.Current` identity), snap (`$SNAP`), deb (dpkg owns the path), Homebrew (path under the brew prefix), winget portable (path under `WinGet\Packages`). Each shows where updates come from. The CLI exits 5 `managed` (11 §10).

**Publishing rules (finalize.yml):**
- `preview`: each target is added when its smoke test is green, `rollout: 1.0`.
- `stable`: all six targets present; rollout `0.1` → `0.5` → `1.0`, each step after ≥ 48 h, crash-free ≥ 99.5% and no P0 bug (round 1 §9). Every step is a feed edit signed in the `feed` environment.
- **Kill switch:** `xtask feed pull 3.0.2` sets `pulled: true` and re-signs. Clients on 3.0.2 are offered 3.0.1, as a downgrade the user confirms.

### 3.9 The resumable updater with progress and deltas

**Crate `faustian-update`.** It is shared by the app, the CLI and `faustiand`'s "update available" event; 11-deep lists it.

```rust
pub struct Updater { /* http client (rustls), root key, install kind, paths */ }
pub enum InstallKind { MacApp { bundle: PathBuf, team: String }, WinZip { dir: PathBuf }, WinSetup { dir: PathBuf },
                       LinuxTar { root: PathBuf }, ServerBundle { root: PathBuf }, Managed(Manager) }
pub enum Manager { MsStore, Snap, Apt, Homebrew, Winget }

impl Updater {
    pub fn detect() -> Result<Updater, UpdateError>;
    pub async fn check(&self, channel: Channel) -> Result<CheckResult, UpdateError>;      // feed GET + verify
    pub fn download(&self, plan: &Plan) -> DownloadHandle;                                 // runs on a worker thread
    pub async fn stage(&self, dl: Downloaded) -> Result<Staged, UpdateError>;              // verify, reconstruct, codesign check
    pub fn apply_on_exit(&self, staged: &Staged) -> Result<(), UpdateError>;               // writes the swap helper job
    pub fn confirm_healthy(&self) -> Result<(), UpdateError>;                              // called 30 s after a clean start
    pub fn rollback_if_unhealthy(&self) -> Result<Option<Version>, UpdateError>;           // called at start, before UI
}
pub struct Plan { pub to: Version, pub how: Fetch, pub bytes: u64 }
pub enum Fetch { Delta { from: Version, url: Url }, Full { url: Url }, Repair { files: Vec<String> } }
pub struct DownloadHandle { pub progress: watch::Receiver<Progress>, /* pause(), resume(), cancel() */ }
#[derive(Serialize, Clone)]
pub struct Progress { pub phase: Phase, pub done: u64, pub total: u64, pub rate_bps: u64, pub eta_s: Option<u64>,
                      pub retries: u32, pub source: String }
#[derive(Serialize, Clone)] #[serde(rename_all = "kebab-case")]
pub enum Phase { Checking, Downloading, Paused, Waiting /* offline or metered */, Verifying, Reconstructing, Staged, Failed }
```

**Download algorithm (fixes the 11 silent minutes):**

1. **Disk check:** free space ≥ 2.5 × the artifact size in the staging folder, or `Failed{ENOSPC}` with the number needed.
2. **Journal:** `R/run/update/<version>.part` plus `<version>.part.json`, holding `{url, etag, size, chunk: 8 MiB, done: bitmap, sha256_state}`. A restart continues from the bitmap.
3. **Request:** `GET` with `Range: bytes=a-b` and `If-Range: <etag>`.
   - If the server ignores Range (`200`) or the ETag changed, restart the file and log it.
   - Measured: GitHub's asset host gives `206` and an ETag.
4. **Concurrency:** at most 2 chunks at once, so a weak link is not saturated.
   - **Stall timeout:** no byte for 30 s → retry that chunk (backoff 1, 2, 4 … 60 s), up to 10 retries per chunk. Then try `mirrors[]`, then `Failed{stalled}` with the bytes kept.
   - There is no total timeout.
5. **Progress** is published at most every 250 ms. **The app shows a progress notice from the first byte:** "Downloading Faustian 3.0.1 · 34 MB of 92 MB · 1.2 MB/s · about 48 s", with Pause and Cancel buttons.
   - The CLI prints the same on a TTY, or JSONL events with `--json` (§4.4).
   - The phone and other clients get the hub event `update.progress`.
6. **Metered or constrained networks** (Windows `NetworkCostType`, macOS `NWPath.isExpensive/isConstrained`): above 20 MB, ask first, or wait for an unmetered network (`Phase::Waiting`).
7. **Background:** the download runs at low I/O and thread priority and never blocks the UI thread (09 B17).
8. **Verify:** sha256 of the whole artifact against the feed. On macOS also `codesign --verify --deep --strict` and the team check (as `macupdate.js:37-42`), on the staged copy as well.

**Deltas (D5):**
- **Build (CI `deltas` job):**
  - For each target, take the new per-file manifest and the last 2 versions on the same channel.
  - For each file whose sha256 changed and is over 1 MB, make a **bsdiff-style patch** with its streams zstd-compressed. Rust candidates are `qbsdiff` and `bidiff`; REL-0.5 checks their licences against the allow-list. Small or new files are added whole, zstd-compressed.
  - Unchanged files cost nothing. Pack the result as `delta-<from>-<to>-<target>.tar` with an index.
  - Publish only if the delta is < 60% of the full download.
- **Apply:**
  - Requires the installed files to match the `from` manifest. A quick check of size and mtime against `R/run/update/installed.json`, then a full sha256 of the touched files.
  - Rebuild the new tree in the staging folder. Unchanged files are hard links (APFS: `clonefile`) from the installed tree.
  - Verify every file's sha256 against the new manifest.
  - On macOS, the rebuilt bundle is byte-identical to the signed one, so `codesign --verify` passes. That check is still run.
  - Any mismatch → fall back to the full download (and `Fetch::Repair` for single damaged files).
- **Stores** do deltas themselves (MSIX block maps, snapd deltas), so nothing is built for them.
- **Measured on Zed's real Linux x64 releases** (`/tmp/v3-bench/08-platforms-deep/NOTES.md`; Zed is a Rust/GPUI app of the class v3 will be):

| Pair (Linux x64) | GitHub `tar.gz` | Full tree, zstd -19 | `zstd --patch-from` per file | **bsdiff on the changed binary** | Build / apply |
|---|---|---|---|---|---|
| 1.29.2 → 1.29.3 (hotfix) | 91.5 MB | 73.5 MB | 66.2 MB (90%) | **8.6 MB (12%)** | 233 s / 0.9 s |
| 1.32.0 → 1.33.0 (one week) | 99.3 MB | 79.6 MB | 71.7 MB (90%) | **32.0 MB (40%)** | 234 s, 3.6 GB peak / — |

- **Why `zstd --patch-from` fails:** a relinked Rust binary shifts addresses everywhere. Even with a 512 MB window, `zstd --patch-from` reached only 58.5 MB on the hotfix. bsdiff's approximate matching handles shifted addresses.
- Only 3 of the 15 files change per release, and one ~240 MB binary is almost all of the size.
- **The client cost** is small: under 1 s, and memory about the old plus the new file. The old file is memory-mapped.
- **The CI cost** is about 4 minutes per binary per base version.
- **Switching artifacts from gzip to zstd** alone cuts a full download by ~20%.
- At the measured 2 Mbit/s, a weekly Preview update goes from ~5.5 minutes (v3 full) or 11–15 minutes (v2 today) to ~2 minutes.

**Swap and rollback:**
- **macOS** (from `macupdate.js`):
  - Stage beside the app as `.Faustian.app.update-<id>`. After quit, a helper does two renames.
  - The old app is kept as `.Faustian.app.prev` (not deleted) until `confirm_healthy`.
- **Windows zip** (`winupdate.js`): side-by-side versioned folders `app-<version>\` plus a tiny `Faustian.exe` stub that starts the version named in `current.txt`. This is the swap that Zed and Velopack use; it avoids robocopy over running files.
- **Windows setup:** the new setup runs silently after quit (as today).
- **Linux tar and server bundle:** versioned folders plus an atomic `current` symlink rename.
- **Health:** the new version writes `R/run/update/health.json {version, started}` at start and `confirmed: true` after 30 s of a running UI without a crash. If the next start finds an unconfirmed version that crashed twice, it switches `current` back, marks that version `bad` locally (never offered again) and reports it (opt-in).
- **The hub:** after the app swap, the new app finds an older `faustiand` and runs 05-deep §2.4's drain-and-upgrade. A server install does the same through `faustian update apply --restart-daemon`.

```mermaid
sequenceDiagram
  participant UI as App / CLI
  participant U as faustian-update (worker)
  participant F as Pages feed
  participant G as GitHub asset host
  UI->>U: check(channel)
  U->>F: GET feed/v1/preview.json (If-None-Match)
  F-->>U: 200 feed + sig
  U->>U: verify sig (keys.json chain), pick release (rollout bucket, pulled, major gate), pick delta if installed manifest matches
  U-->>UI: CheckResult{to: 3.0.0-beta.8, fetch: Delta 31 MB}
  UI->>U: download(plan)
  loop chunks of 8 MiB, ≤ 2 in flight
    U->>G: GET Range bytes=a-b, If-Range etag
    G-->>U: 206 partial
    U-->>UI: Progress{done,total,rate,eta} (≤ 4/s)
  end
  Note over U,G: link drops → stall 30 s → backoff retry; app quit → resume from bitmap next start
  U->>U: sha256, reconstruct, verify every file, codesign check (mac)
  U-->>UI: Staged → "Restart to update"
  UI->>U: apply_on_exit → helper swaps after quit → new version starts → confirm_healthy after 30 s
```

**Edge cases:**

| Case | Behaviour |
|---|---|
| Laptop sleeps mid-download | The socket dies and the stall timer fires after wake; resume from the bitmap. |
| ETag changes (asset re-uploaded) | Restart that file. The feed's sha256 still protects integrity. |
| Proxy that strips Range | Detected by a `200` on a ranged GET. Fall back to one stream with stall detection. Progress still shows. |
| App translocated (macOS, run from Downloads) | Refuse with "move Faustian to Applications first" (as `macupdate.js:101`). |
| No write permission on the install folder | Offer to download the DMG/installer for the user to run. The CLI exits 5 `not-allowed`. |
| Two windows or the CLI start an update at once | A lock in `R/run/update/lock`. The second one attaches to the running download's progress. |
| Feed signature invalid | `Failed{bad-signature}`, nothing downloaded. A notice offers "Report". Never fall back to unsigned. |
| Clock wrong (key `notAfter` check) | Use the larger of the system time and the feed's `generated` time. An expired key with a correct clock → refuse. |

### 3.10 Crash reporting

| Process | Capture | Written to |
|---|---|---|
| `Faustian` app (Rust) | Panic hook → `report.json` (version, OS, arch, backtrace, thread name, last 200 log lines scrubbed). Native crashes → **out-of-process minidump**: the app re-executes itself as `Faustian --crash-handler <socket>` at start (the `crash-handler` + `minidumper` + `minidump-writer` crates, as Zed does; round 1 S12). **Windows arm64:** those crates do not list it, so use the Sentry SDK's minidump mode there if REL-0.6 confirms the gap. | `R/crashes/<ulid>/{report.json, minidump.dmp, log-tail.txt}` |
| `faustiand` (Node SEA) | `process.on('uncaughtException')` already logs (05-deep §2.5). After the 3-in-60 s exit, or on a fatal error, **Node's diagnostic report** (`--report-on-fatalerror --report-uncaught-exception --report-directory R/crashes/hub-<ulid>`). The app records the crash loop (`hub.json.crashes`) and offers it for sending. | same |
| `faustian-term`, `faustian-mcp`, CLI | Panic hook → `report.json`; `faustian-term` also registers with the app's crash handler socket when the app runs. | same |
| Hangs | The UI watchdog (09 B17): main thread blocked > 2 s → a `hang` report with all thread stacks (native unwinder). | same |

**Privacy and consent:**
- `crash.upload: ask | always | never`. Default `ask` for stable; `always` for nightly, and preview by consent at first run (00 Q30).
- The report is shown before the first send: "Show report" opens `report.json`.
- **Scrubbing** happens before anything is written to disk:
  - the home folder is replaced by `~`, and user names in paths by `<user>`;
  - strings matching token shapes (`sk-…`, `ghp_…`, JWTs, base64 > 40 characters) are dropped;
  - no chat text, prompts, file contents, environment values or URLs with queries.

  The minidump holds memory only for stacks (`MiniDumpWithIndirectlyReferencedMemory` is off) and is sent only with explicit consent per report, because stack memory can hold text.
- **Upload:** a Sentry envelope over HTTPS to the DSN in the build (Sentry SaaS free tier to start, round 1 §7). Retries with backoff. Kept on disk up to 20 reports / 50 MB, oldest deleted first.
- **No backend or offline:** "Report a problem" makes a zip and opens a prefilled GitHub issue, as round 1 says.
- **Symbols:** the `symbols` job uploads dSYM, PDB and split DWARF. The Node hub's source maps are uploaded too.
- **Release health:** opt-in session start and clean-end counters (one event each, no identifiers beyond a per-session random id). These feed the crash-free rate that gates rollout (round 1 §9; 10's minimum-sample rule). The privacy page is updated before P2.
- **CLI:** `faustian crash list|show|send|delete` (§4.4).

---

## 4. CLI distribution and updates

This section covers the release side. 11-cli-deep §14 owns the command design and the PATH table; nothing here contradicts it.

### 4.1 What is built and shipped

| Artifact | Contents | Built in | Signed | Channels |
|---|---|---|---|---|
| CLI inside each app package | `faustian` (also `faustian-mcp` by argv0; `faustian-preview` in Preview) | each `build-*` job | as part of the app (macOS notarized; MSIX by the Store) | wherever the app goes |
| `faustian-server-<v>-<target>.tar.gz` / `.zip` | `faustian`, `faustiand` (Node SEA + hub JS), the pinned Node for adapters, `faustian-term`, completions, man pages, `install.sh`/`install.ps1` | each `build-*` job (Mac: the winning pool) | macOS: signed and notarized (zip); others: `SHA256SUMS.minisig` and the feed | GitHub release, feed `server-*` artifact, Homebrew formula (P3), winget portable (P3), deb `faustian-server` (P3), container image (P2, 11) |
| `install.sh` / `install.ps1` | ~150-line scripts with the release public key embedded | `xtask dist installers` | the scripts are served from Pages over HTTPS and their own hashes are in the signed feed | `curl -fsSL https://<pages>/v3/install.sh \| sh -s -- --channel preview` |

**What `install.sh` does:**
1. Detect OS and arch.
2. Fetch `feed/v1/<channel>.json`, then verify it with `minisign` if installed, else with the bundled 60-line `ed25519` check in POSIX `sh` + `openssl` (≥ 3.0 `pkeyutl -rawin`). If neither works, refuse unless `--insecure-skip-verify`.
3. Download the server bundle with resume (`curl -C -`).
4. Check sha256, then unpack into `~/.local/share/faustian-server/<v>/`, link `current` and `~/.local/bin/faustian`.
5. Print `faustian doctor`.

It needs no root. `--system` installs to `/opt` with sudo.

### 4.2 CLI self-update

| Install kind (detected by `Updater::detect`) | `faustian update apply` |
|---|---|
| inside the app (macOS, Windows zip/setup, Linux tar) | Stages the **app** update (one artifact for app + CLI). The swap happens when the app quits. If the app is not running, the CLI runs the swap helper itself. |
| server bundle | Versioned folder plus `current` swap, as §3.9. Windows: the running `faustian.exe` is renamed to `faustian.exe.old` (allowed while running), then the new one is moved in, and the old one is deleted on the next run. `--restart-daemon` drains and restarts `faustiand` (05-deep §2.4). |
| Store, snap, apt, Homebrew, winget | Exit 5 `managed`, with the right hint (`brew upgrade faustian`, `ms-windows-store://downloadsandupdates`, `sudo apt upgrade`, `snap refresh`). |

### 4.3 Version skew

- **CLI and `faustiand` ship together** in every artifact. A newer CLI talking to an older hub negotiates (11 §5.4), and `faustian status` says "hub outdated, restart with `faustian daemon restart`".
- **Two `faustian` binaries on PATH** (for example a server bundle and the app's link): `faustian doctor` lists both with versions and install kinds, and `doctor --fix` keeps the newest.
- **v2's CLI against a v3 hub at P4:** served by protocol-3 compatibility (05-deep §2.6). **v3's CLI against a v2 hub:** v2 mode or exit 10 (11 §5.4).

### 4.4 New CLI commands owned by this topic

All of these work headless, print one JSON document (or JSONL for streams) with `v`, `type` and `ok`, and use 11's exit codes. They join `schema/cli-output.v1.json`.

| Command | What | Notable exits |
|---|---|---|
| `faustian migrate plan [--from PATH] [--json]` | What an import would do: items, bytes, warnings | 0; 4 `no-file` (no v2 root) |
| `faustian migrate import [--from PATH] [--only accounts,usage,…] [--dry-run] [--json]` | Runs the import (§2.7 A). With `--json`, JSONL `{"type":"migrate.progress","item":…,"done":…,"total":…}` then `migrate.result` | 0; 1 `io` (partial; resumable); 11 `conflict` (v2 wrote during the run 3 times) |
| `faustian migrate status [--json]` | `schema.json`, `owner.json`, `import.json` summary, slots held | 0 |
| `faustian migrate adopt [--yes] [--json]` | P4 cutover (§2.7 B); needs `--yes` in scripts | 5 `needs-confirmation`; 9 `no-window` never (runs headless); 11 if v2 windows are open |
| `faustian migrate rollback [--yes] [--json]` | §2.7 C | 5; 4 `no-file` (no snapshot) |
| `faustian job move <id> --to preview\|v2` | §2.6 | 11 `conflict` (run in progress); 5 without the guard release |
| `faustian update status\|check\|apply\|channel` (11) | With `--json`, `apply` streams `{"type":"update.progress","phase":"downloading","done":…,"total":…,"rateBps":…,"etaS":…}` every ≥ 250 ms, then `update.staged` or `update.error` | 0; 5 `managed`; 1 `stalled` / `bad-signature` / `no-space`; 124 with `--timeout` |
| `faustian update pause\|resume\|cancel` | Controls a running download (any client) | 4 if none |
| `faustian crash list\|show <id>\|send <id\|--all>\|delete <id\|--all> [--json]` | Local crash reports | 0; 4 `no-file` |
| `faustian doctor` (11) adds | update health, install kind, crash count, migration state | — |

**CI and agents.** Release smoke tests use these commands. Each smoke test ends with:

```
faustian update apply --channel test --feed file://… --json | jq -e 'select(.type=="update.staged")'
```

Agents may run `migrate status`, `update status` and `crash list`. They may not run `migrate adopt|rollback`, `update apply` or `crash send`: those need the `control` grant, which agents never get (11 §6).

---

## 5. Mapping from v2 (release and migration files → v3 home)

| v2 file / feature | v3 home |
|---|---|
| `build/build.sh` (VSCodium download + rebrand) | `xtask dist <target>` (cargo build, SEA, package). No base editor to download. |
| `build/VSCODIUM_VERSION`, `patch-*.js`, `workbench.css`, `frame/`, `strings` | removed (no VS Code). Branding comes from `crates/faustian-app/resources/`. |
| `build/macos/sign.sh`, `notarize.sh`, `entitlements.plist`, `README.md` | `xtask sign-mac`, `xtask notarize` (codesign or rcodesign backend); `dist/macos/entitlements/{app,faustiand}.plist` |
| `build/windows/msix.ps1`, `msix-bundle.ps1`, `msix-version.js`, `msix/AppxManifest.xml` | `xtask msix`, `xtask msix-version`; `dist/windows/AppxManifest.{A,B,C}.xml` (§3.6) |
| `build/windows/launcher.cs` | removed: the alias points at the Rust CLI |
| `build/windows/faustian.iss`, `installer.ps1`, `brand-exe.ps1`, `rebrand.js`, `make-ico.js`, `sign.ps1` | `dist/windows/faustian.iss` (kept for the non-Store installer; installs `app-<v>\` + stub), icon at build time with `winres`, no rebrand |
| `build/windows/smoke.js`, `build/linux/snap-smoke.sh`, `snap-smoke-cdp.js` | `dist/smoke/{macos,windows,linux}.sh` using `faustian --bench smoke` and the CLI, no CDP |
| `build/windows/STORE*.md`, `store-screenshots/` | `docs/release/STORE.md` (updated for outcome A/B/C), new screenshots from the design stream (00 §10) |
| `build/linux/install.sh`, `SNAP.md`, `snap/snapcraft.yaml` | `dist/linux/install.sh` (versioned folders), `dist/linux/snap/snapcraft.yaml` |
| `.github/workflows/release.yml` | `release.yml` (Linux, Windows, draft) + `mac.yml` (3 pools) + `finalize.yml` (smoke, feed, publish) |
| `.github/workflows/retry.yml` | kept and extended to `mac.yml` legs. Less needed because of the pools. |
| `.github/workflows/snap.yml`, `windows.yml` | `snap` and `msix-check` jobs, plus PR lanes in 10 |
| `extension/updates.js` | `crates/faustian-update` (check, feed, channel rules) + app UI + `faustian update` |
| `extension/macupdate.js`, `winupdate.js` | `faustian-update::{mac, win}` swap helpers (staging, team check, rollback kept; whole-file fetch replaced by resumable chunks) |
| `extension/snap.js`, `msstore.js` | `faustian-update::InstallKind::Managed(..)`; Store alias rules in `faustian-hub` alarm writer |
| `extension/cli/install.js` | `faustian doctor --fix` + first-run "Command line" step (11 §14) |
| `extension/backup.js` (`format: 1`) | `faustian-migrate::backup` (reads 1, writes 2; "Export for Faustian 2" writes 1) |
| `extension/appversion.js`, `product.json` `faustianVersion` | `env!("CARGO_PKG_VERSION")` + build info in `faustian --version --json` |
| `site/` download page labels (`build-info.json`) | feed-driven download page; `build-info.json` replaced by the feed |

---

## 6. Open questions for the owner

1. **Buy a release Mac mini** (separate from the perf R-mac), or rent a cloud Mac? Recommended: buy one Apple-silicon Mac mini in P0. Hosted Intel runners end in 2027.
2. **Ship deltas in P1**, as recommended, or after GA? They are small to build, but they add a CI job and a reconstruct step to test.
3. **Feed and assets on GitHub only**, or also a CDN mirror (for example Cloudflare R2, free egress)? Recommended: GitHub only, with `mirrors[]` ready in the format.
4. **Offline root key custody:** a hardware token kept by the owner, plus a paper backup in a safe place?
5. **Crash reports** go to Sentry SaaS (a third party sees stack traces). Minidumps go only with explicit consent per report: acceptable?
6. A **`faustian-preview` snap** during the beta (a second snap name to register), or tarball only until P4 (round 1)? 11-deep lists the snap at P1; this file recommends tarball only. **plan/12 §5 recommends tarball only until P4** (deb from P3; the snap is built and installed in CI from P3 but published only at P4 as `faustian`).
7. **`install.sh | sh`** as an official path for servers and CI? Recommended yes, with signature checks.
8. **Windows zip users and Smart App Control:** label the zip "advanced" and point to the Store, as recommended?
9. If **S9 gives outcome A**, bring back Windows 10 (1809+) in the Store listing?

---

## New project tasks

Sizes: S ≤ 2 days, M 3–5 days, L 1–2 weeks (split before starting). Phases follow 00 §5. "Depends on" names tasks here, master spikes (S8, S9, S12), P1 deliverables (P1-n = 00 §5 P1 item n), 05-deep (HUB-n), 11-deep (CLI-n) or 10 (T-n). The v2 guard release tasks (V2G) are v2 work and must ship before P2.

| id | title (Turkish) | size | phase | depends on | acceptance criteria |
|---|---|---|---|---|---|
| REL-0.1 | Altı hedefli merhaba-dünya sürüm hattı: release/mac/finalize iş akışları, hedef başına yayın | L | P0 | S8 | A GPUI + web view hello-world tag builds 6 targets. Linux and Windows go live in the test feed without waiting for Mac. 3 Mac pools run; exactly one uploads (claim test: start all 3 at once, 10 times). A stale claim is recovered. The run summary shows each pool's queue and run times. |
| REL-0.2 | Linux'ta rcodesign ile imzala, noterleştir, zımbala | S | P0 | REL-0.1 | An unsigned hello-world `.app` from a Mac job is signed, notarized and stapled on `ubuntu-latest` with our p12 and API key. On a clean Mac, `spctl --assess` passes and the app opens with no warning. Times recorded. |
| REL-0.3 | MSIX ayrılma (breakaway) denemesi S9: 8 kontrol, A/B/C sonucu | M | P0 | S9 | A packaged hub starts children with `ENABLE_PROCESS_TREE` on Windows 11 x64 and arm64. The 8 checks of §3.6 are scripted, each against the real profile, with a no-flag control. WACK runs. The written outcome (A, B or C) and the chosen manifest are recorded. |
| REL-0.4 | Sürdürülebilir güncelleyici prototipi: Range parçaları, ilerleme, takılma zaman aşımı, Ed25519 | M | P0 | — | Against GitHub's asset host: kill the network at 50% and resume with ≤ 8 MB lost. `tc`/`pfctl` throttled to 1 Mbit/s shows progress within 1 s and updates at least every 250 ms. A 30 s stall triggers a retry. A feed with a bad signature is refused. Notes in the bench folder. |
| REL-0.5 | Dosya başına ikili delta (bsdiff türü + zstd): CI üretimi ve istemcide yeniden kurma | M | P0 | REL-0.4 | A Rust crate (`qbsdiff` or `bidiff`, licence checked) reproduces the bench: ≤ 15% for the Zed hotfix pair and ≤ 45% for the weekly pair. The delta applies into a staging tree and every file's sha256 matches. On macOS, a signed app rebuilt from a delta passes `codesign --verify` and `spctl`. |
| REL-0.6 | Çökme yakalama denemesi: süreç dışı minidump, panik, Windows arm64 boşluğu | S | P0 | — | Panic, segfault and hang are each captured on 3 OSes (plus Windows arm64 with the fallback). The report is scrubbed (a test home path never appears). A Sentry test project symbolicates the trace. |
| REL-0.7 | Rust sürüm derleme sürelerini havuz başına ölç (soğuk/ılık) | S | P0 | REL-0.1 | Cold and warm release-build times for each of the 6 targets and 3 Mac pools, recorded in this file's §3.3. Queue times from 10 tag runs. |
| REL-0.8 | "Faustian Preview" mağaza adı ve kimliği, WACK'ten geçen MSIX | S | P0 | REL-0.3 | The name is reserved in Partner Center. The identity values are set as CI variables. An MSIX of the hello-world passes WACK. The Preview PFN is recorded. |
| MIG-0.1 | v2 dosya envanteri makine biçimi (`migrate/v2-files.toml`) ve v2 biçimli ev üretici | M | P0 | T-0.9 | Every row of §2.3–2.5 is in the TOML with path pattern, format, strictness and action. A generator builds a v2-shaped home from v2's test fixtures. A test fails on any file it creates that has no row. |
| V2G-1 | v2: v3 için dışa aktarma kancası (`faustian.exportForV3`, Link op) | S | P0 | — | The command writes `~/.faustian/export/<ts>/` with every Faustian-owned file after flushing `open-chats.json`. The tunnel token is written only after consent. v2 tests are green. |
| V2G-2 | v2: `owner.json`'a uy, v3 hub'ını asla değiştirme | S | P0 | — | With `owner.json` (`app: faustian3`) and the lock held, a v2 window never sends `quit`/`off` and shows the "managed by Faustian 3" notice with "Roll back". Tested with a fake protocol-4 hub. |
| V2G-3 | v2: ana sürüm atlamama ve geniş hesap kökleri | S | P0 | — | `newerRelease` skips other majors unless the cutover marker is present (unit tests with a `3.0.0-beta.1` in the list). Sign-in and removal accept `~/.faustian-preview/accounts/`. |
| V2G-4 | v2: iş sahipliği (`jobs/owners.json`, kilit, `*.v3.json` ayrılmış adlar) | M | P0 | — | v2 skips jobs owned by Preview. The lock is respected and recovered after 30 s if stale. `*.v3.json` is never read as a job. The run-once test (with a fake second scheduler) passes for 7 simulated days. |
| V2G-5 | v2: güncelleyicide ilerleme, sürdürme ve takılma zaman aşımı | S | P0 | — | `macupdate.js`/`winupdate.js` stream to `.part`, show percent, MB and rate in the notice from the first second, and resume with `Range` after a cut (5 retries). Stall timeout 30 s. A throttled test (1 Mbit/s) shows progress. |
| REL-1.1 | Üretim sürüm hattı: ortamlar, sccache, taslak sürüm, hedef başına yayın | L | P1 | REL-0.1, REL-0.7 | Preview tags publish all 6 targets. The `mac-signing`, `feed`, `store` and `apt` environments exist, with the reviewer rule for stable. A tag goes live on Linux/Windows within 40 min warm. Re-running any job is idempotent. |
| REL-1.2 | Kendi barındırılan sürüm Mac'i: kurulum, etiket, güvenlik kuralları | S | P1 | Q1 answered | The runner serves only tag builds of the v3 repo (fork PRs refused in config). It auto-updates and is monitored. One tag run is won by the self pool while the hosted pools are blocked on purpose. |
| REL-1.3 | macOS imzalama ve noterleştirme: yetki dosyaları, DMG, çevrimdışı hata yolu | M | P1 | REL-1.1 | The app, `faustiand`, CLI and term each carry exactly their §3.5 entitlements (checked by `codesign -d --entitlements`). DMG and zip are notarized and stapled. A notary outage (simulated) retries 3 times and does not block Linux/Windows. |
| REL-1.4 | Akış (feed) biçimi, şema, imza zinciri (kök + sürüm anahtarı), `xtask feed` | M | P1 | REL-0.4 | `schema/update-feed.v1.json` exists. `xtask feed add|pull|rollout` edits and re-signs. Clients verify the `keys.json` chain; expired and revoked keys are refused (tests). The key ceremony is written down and done once. |
| REL-1.5 | `faustian-update` crate'i: denetim, kanal kuralları, yayılım kovası, ana sürüm kapısı | M | P1 | REL-1.4 | Unit tests cover the channel moves, the rollout bucket (stable per install, 10% ± 1% over 100k ids), pulled versions, the major gate and the managed install kinds (each gives `managed`). |
| REL-1.6 | Sürdürülebilir indirme ve ilerleme: uygulama bildirimi, CLI JSONL, hub olayı | M | P1 | REL-1.5 | Throttled to 1 Mbit/s, the app notice shows MB, rate and ETA within 1 s, and Pause/Cancel work. Quitting at 60% resumes at the next start. `faustian update apply --json` streams `update.progress`. Metered networks wait or ask. |
| REL-1.7 | Hazırla ve değiştir: macOS, Windows zip (sürüm klasörleri + stub), setup, Linux tar | L | P1 | REL-1.6, HUB-29 | On each install kind, three releases in a row update in place (G1). A swap killed mid-way leaves a runnable app. Failing the health check twice rolls back to the previous version and marks the bad one. |
| REL-1.8 | Delta üretimi CI'da ve istemcide uygulama | M | P1 | REL-0.5, REL-1.7 | The `deltas` job publishes deltas below 60% of full for the last 2 versions. The client uses a delta when the installed manifest matches and falls back to full on any mismatch (tamper test). |
| REL-1.9 | Çökme raporlama: uygulama, hub (Node raporu), term/mcp; onay ve temizleme | M | P1 | REL-0.6 | Panic, native crash, hub crash loop and hang each produce a scrubbed report in `R/crashes`. Upload only with consent. `faustian crash list/show/send/delete --json` works. A redaction test finds no home path, token or chat text. |
| REL-1.10 | Sembol yükleme ve sürüm sağlığı sayaçları | S | P1 | REL-1.9, REL-1.1 | dSYM/PDB/DWARF and hub source maps upload per release. A test crash in a release build is symbolicated. Opt-in session start/end events give a crash-free rate per channel. |
| REL-1.11 | Linux tar.gz ve install.sh: sürüm klasörleri, `current`, `.desktop`, URL şeması | S | P1 | REL-1.1 | On fresh Ubuntu 22.04/24.04 and Fedora VMs: install, `faustian-preview://` links open the app, update swaps `current`, uninstall removes everything except `P`. Missing WebKitGTK prints the exact install line. |
| REL-1.12 | MSIX Preview paketi CI'da: S9 sonucuna göre manifest, takma ad doğrudan Rust CLI | M | P1 | REL-0.3, REL-0.8 | The chosen manifest (A/B/C) builds for x64 and arm64 and is bundled. WACK passes. Install with a throwaway cert. The `faustian-preview` alias runs the Rust CLI with the right exit codes. The jobs alarm through the alias survives an MSIX update. |
| REL-1.13 | `faustian-server` paketi ve `install.sh`/`install.ps1` imza denetimiyle | M | P1 | REL-1.4, CLI-1.11, HUB-05 | The server bundle is built and signed for 6 targets. `curl … install.sh | sh` and `irm … install.ps1 | iex` verify the signature, resume a cut download, and install without root. `faustian daemon run --ephemeral -- true` works after install on fresh VMs. |
| REL-1.14 | Sürüm duman testleri: kur, başlat, CLI, önceki sürümden güncelle, kaldır | M | P1 | REL-1.7, REL-1.12 | Each of the 6 targets plus MSIX runs `dist/smoke/<os>.sh` in finalize. A failing smoke test blocks that target's feed entry. The update-from-previous step uses a local feed. |
| MIG-1.1 | `faustian-migrate` crate'i: plan, içe aktarma motoru, `import.json`, sürdürme | M | P1 | MIG-0.1 | The plan and import of §2.7 A run on the v2-shaped home. Killing the import at random points and re-running converges to the same result (20 random kills). v2 files are byte-identical before and after (hash check). |
| MIG-1.2 | Dönüştürücüler: hesaplar (yerinde referans), kullanım JSONL akışı, projeler, mcp, docker, cihazlar | M | P1 | MIG-1.1 | Each §2.3 row marked Copy/Merge/Referenced is implemented with a golden test. A 500 MB usage log imports with < 50 MB RSS. Claude keychain item names are unchanged (a test computes the hash before and after). |
| MIG-1.3 | `open-chats.json` → `sessions/index.json` ve "v2'de açık" uyarısı | S | P1 | MIG-1.1, HUB-16 | Imported chats appear as "Recent, not open". Opening one that v2 has open shows the warning and stays read-only until confirmed. Queue and draft are kept. |
| MIG-1.4 | VS Code durumu: `state.vscdb` okuyucu, globalState/workspaceState eşleme, ayar tablosu | M | P1 | MIG-1.1, P1-2 settings store | Reads a copy of `state.vscdb` while v2 runs. Every §2.5 key is mapped or reported as dropped. The `faustian.*` settings table is applied with validation. The tab colour keys are dropped. The report lists everything skipped. |
| MIG-1.5 | Windows: Mağaza v2'nin sanallaştırılmış AppData'sından ayar okuma | S | P1 | MIG-1.4, REL-1.12 | On a CI VM with the v2 Store package installed, Preview reads the settings from the other package's `LocalCache`. If access is refused, the import skips settings with a clear note (test both). |
| MIG-1.6 | Gizli değerler: dışa aktarılan tünel jetonunu anahtarlığa taşı | S | P1 | V2G-1, MIG-1.1 | With a V2G-1 export, the token lands in the OS keychain under the Preview service and `secrets.json` is deleted. Without it, the settings page asks for the token. Tested on 3 OSes. |
| MIG-1.7 | İş taşıma (`job move`) ve iki zamanlayıcıyla bir kez çalışma testi | M | P1 | V2G-4, MIG-1.1 | `faustian-preview job move` and "Move back" work with the lock. Fake-clock test: both hubs over 7 simulated days with moves in the middle; every occurrence runs exactly once. A move during a run exits 11. |
| MIG-1.8 | Ek-yalnız kural denetimi: v2 okuyucularıyla gidiş-dönüş testleri | M | P1 | MIG-1.2 | A CI job runs v2's own readers (accounts, jobs validator, workitems parser, backup restore, devices runs) on files written by v3. All parse; strict files are untouched; sidecars are ignored. Runs on every PR that touches `faustian-migrate` or the hub's file writers. |
| MIG-1.9 | `faustian migrate plan|import|status` ve `job move` komutları, JSON şeması | S | P1 | MIG-1.1, CLI-1.3 | Commands as §4.4 with golden tests, the JSONL progress shape in `schema/cli-output.v1.json`, and the exit codes listed. Headless on 3 OSes. |
| MIG-1.10 | Devir provası iskeleti: `migrate adopt` ve `migrate rollback` (sahte v2 kurulumuyla) | M | P1 | MIG-1.8, REL-1.7 | On a VM with a v2-shaped home and v2's app: adopt takes the slots in order and writes `owner.json`. Rollback restores exactly the three rewritten files and the slots; v2 then starts, keeps its pairings and runs a job once. (The full rehearsal is a P3 gate item.) |

## Sources

All checked on 2026-12-24.

- [R1] GitHub, GitHub-hosted runners reference (labels, specs, `macos-15-intel`, `macos-26-intel`, `windows-11-arm`, `ubuntu-*-arm`; queue delays at high demand): https://docs.github.com/en/actions/reference/runners/github-hosted-runners
- [R2] Intel macOS runner end of support (fall 2027 / August 2027): GitHub changelog via https://github.blog/changelog/2025-09-19-github-actions-macos-13-runner-image-is-closing-down/ · OpenJDK tracker https://bugs.openjdk.org/browse/JDK-8377375 · WordPress ticket https://core.trac.wordpress.org/ticket/64246 (the exact date differs between sources; check before relying on it)
- [R3] Xcode and Apple SDKs Agreement (Apple-branded hardware only): https://apple.com.cn/legal/sla/docs/xcode.pdf · discussion https://developer.apple.com/forums/thread/114179
- [R4] apple-codesign / rcodesign (sign, notarize, staple from Linux and Windows): https://github.com/indygreg/apple-platform-rs/tree/main/apple-codesign
- [R5] SmartScreen and Smart App Control on unsigned files: https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation · https://textslashplain.com/2024/11/15/best-practices-for-smartscreen-apprep/
- [R6] Microsoft, UpdateProcThreadAttribute (`PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY` and the three breakaway flags): https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute
- [R7] winget manifest (installer types incl. msix; Store-backed packages; portable): https://learn.microsoft.com/en-us/windows/package-manager/package/manifest
- [R8] dist (cargo-dist) installer kinds (shell, PowerShell, npm, Homebrew, MSI), considered and not adopted in favour of our own feed-aware scripts: https://axodotdev.github.io/cargo-dist/book/installers/index.html
- [R9] Zed releases used for the delta bench (Linux x64 tarballs v1.29.2, v1.29.3, v1.32.0, v1.33.0): https://github.com/zed-industries/zed/releases
- Round 1 sources S1–S15 (Apple notarization, MSIX capabilities, Store signing, snap, apt keys, Sentry, Velopack, Zed updater) still apply: see [08-platforms-release.md](08-platforms-release.md#sources).
- v2 code read: `extension/{updates.js, macupdate.js, winupdate.js, msstore.js, snap.js, backup.js, cli/install.js, cli/faustian, cli/faustian.js, cli/schema.json, remote/client.js:160-180, remote/hub.js:44-46, jobs/validate.js:46, workitems/service.js:146}`, `build/{build.sh, macos/*, windows/{msix/AppxManifest.xml, msix-version.js, launcher.cs, STORE.md, STORE-resubmit.md}, linux/*}`, `snap/snapcraft.yaml`, `.github/workflows/{release.yml (origin/main), retry.yml, snap.yml, windows.yml}`. The full data inventory (every `~/.faustian` writer with file:line) was compiled from the whole `extension/` tree and is reflected in §2.3–2.5.
