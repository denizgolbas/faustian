# Faustian as a snap

Faustian is published to the Snap Store (and so to the Ubuntu App Center) as the snap `faustian`.
The name is registered and private until 2.0.

- `snap/snapcraft.yaml`: the snap. It packages the Linux archive that `build/build.sh` makes,
  without building the editor again.
- `snap/local/`: `electron-launch` (taken from Visual Studio Code's own core24 snap) and the
  desktop entries for the editor and for `faustian://` links.
- `.github/workflows/snap.yml`: builds the archive and the snap for amd64 and arm64, installs it,
  runs `build/linux/snap-smoke.sh` and, for a release tag, publishes it.

The snap file sits at the top of the repository (`snap/`) because that is where snapcraft and
`snapcore/action-build` look by default, and because snapcraft only sees files inside the project
folder: from the top folder it reads `dist/` (the archive) and `assets/` (the icon) directly.

## Build it yourself

On Ubuntu with snapcraft installed (`sudo snap install snapcraft --classic`):

```sh
build/build.sh linux-x64            # or linux-arm64 on an arm64 machine
snapcraft pack                      # writes faustian_<version>_<arch>.snap
sudo snap install --dangerous --classic ./faustian_*.snap
```

## Why classic confinement

Faustian is a code editor whose job is running the user's own tools: the coding-agent CLIs
(`claude`, `codex`, `gemini`, `opencode`…) wherever they are installed, shells, git, docker, adb,
compilers and package managers, in any project folder. A strictly confined snap cannot do that, so
the snap is classic, like `code` and `codium`. Classic snaps need the store's approval: see the
request below.

## What changes inside the snap

- **Updates.** snapd updates the snap by itself, so Faustian's release notice is off and
  *Faustian: Check For Updates* says "Updates come from the Snap Store".
- **The `faustian` command** is `/snap/bin/faustian`, already on PATH. *Install 'faustian'
  Command* says so instead of linking into `~/.local/bin`.
- **The editor runs with `--no-sandbox`**: a snap cannot carry Chromium's setuid sandbox helper.
  The `code` and `codium` snaps do the same.
- **Paths that outlive a run** (`~/.faustian/bin/faustian-mcp`, which MCP clients run) go through
  `/snap/faustian/current/…`, not the revision's folder, which snapd removes a few updates later.
- **Everything else is as in the archive**: settings in `~/.config/Faustian`, Faustian's data in
  `~/.faustian`, the hub, phone access, cloudflared (installed into `~/.faustian/bin`), agents.
  The editor gives the programs it starts (terminals, agents, the hub) the user's own environment,
  not the snap's library paths.

## Channels

| Tag | Channel | Grade |
| --- | --- | --- |
| `v1.0.0` | `stable` | stable |
| `v0.2.0-beta.1`, `v1.0.0-rc.1` (any suffix) | `beta` | devel |

A pull request that changes the snap, or a run by hand (Actions > Snap > Run workflow), builds and
tests the snap and keeps the `.snap` files as workflow artifacts; it never publishes.

## The store login (`SNAPCRAFT_STORE_CREDENTIALS`)

The workflow publishes only when the repository has the secret `SNAPCRAFT_STORE_CREDENTIALS`.
Without it, release tags build and test the snap and skip publishing quietly. To create it, on a
machine with snapcraft, signed in to the Snapcraft account that owns the name:

```sh
snapcraft export-login --snaps=faustian \
  --acls package_access,package_push,package_update,package_release -
```

The command prints a login limited to this snap and to uploading and releasing it. Copy the
output into a repository secret named `SNAPCRAFT_STORE_CREDENTIALS` (GitHub: Settings > Secrets
and variables > Actions > New repository secret), or pipe it straight in without showing it:

```sh
snapcraft export-login --snaps=faustian \
  --acls package_access,package_push,package_update,package_release - \
  | gh secret set SNAPCRAFT_STORE_CREDENTIALS --repo denizgolbas/faustian
```

Do not paste it anywhere else. The login expires (one year by default; `--expires` changes that);
make a new one the same way when publishing starts failing with an authentication error.

Add the secret only after the classic confinement request below is granted: until then the store
holds every upload for manual review and the publish step fails.

## Going public at 2.0

The name is private: only the owner (and collaborators added on the dashboard) can see and install
the snap. At 2.0:

1. On https://snapcraft.io/faustian/listing, check the listing (summary, description, icon,
   screenshots from `docs/images/`, links). Fill in the contact and the license if they are empty.
2. On https://snapcraft.io/faustian/settings, set the visibility to **Public** and save.
3. Make sure a stable revision is released (a plain `v2.0.0` tag does that), so that
   `sudo snap install faustian --classic` installs it. Until then, beta builds install with
   `sudo snap install faustian --classic --beta`.
4. The Ubuntu App Center lists public snaps by themselves; nothing else needs submitting.

## Classic confinement request

Post this on https://forum.snapcraft.io in the category **store-requests**, with the title
"Classic confinement request for faustian":

> **Snap:** faustian
>
> **Request:** classic confinement
>
> **What it is:** Faustian is a code editor (IDE) for working with coding agents. It is a
> rebranded build of VSCodium (Code - OSS) with an extension built in that runs coding-agent CLIs
> such as Claude Code, Codex, Gemini CLI and OpenCode, and shows their chats, diffs and permission
> prompts in the editor. Source: https://github.com/denizgolbas/faustian (MIT). The snapcraft.yaml:
> https://github.com/denizgolbas/faustian/blob/main/snap/snapcraft.yaml
>
> **Why classic is needed:** like any code editor, Faustian runs the user's own tools and works on
> the user's own files, wherever they are:
>
> - it starts the coding-agent CLIs the user has installed (from npm, pip, Homebrew, ~/.local/bin,
>   version managers such as mise or nvm), and those agents in turn run arbitrary commands: the
>   user's shell, git, compilers, package managers, docker, adb, test runners;
> - its integrated terminal runs the user's login shell with the user's full environment;
> - it opens, edits and watches projects in any folder, including hidden folders and folders
>   outside the home directory;
> - it reads and writes the agents' own configuration and sign-in folders (~/.claude, ~/.codex,
>   ~/.gemini) and its own data in ~/.faustian.
>
> None of this fits into interfaces: the set of programs and paths is whatever the user has
> installed and works on. This is the same reason the existing editor snaps are classic.
>
> **Precedent:** `code` (Visual Studio Code) and `codium` (VSCodium), which Faustian is built on,
> are both classic for these reasons; so are other IDEs such as `sublime-text` and the JetBrains
> IDEs.
>
> **Packaging:** core24, amd64 and arm64. It packages the project's released Linux archive with
> the dump plugin, stages the libraries Electron needs, uses `enable-patchelf`, and follows the
> layout and launcher of Visual Studio Code's own core24 snap. The editor runs with `--no-sandbox`
> as code and codium do, since a snap cannot ship a setuid helper. It does not update itself
> inside the snap; updates come from the store.
>
> **Publisher:** the snap is published from the project's GitHub Actions workflow
> (.github/workflows/snap.yml), the same source as the GitHub releases.
>
> Thank you!
