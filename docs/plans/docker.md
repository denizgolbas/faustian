# Plan: Docker management in Faustian

Status: phase 1 built in the window. That covers the Engine API client and engine detection (Docker Desktop, OrbStack,
colima, Podman, contexts), the event stream, and the Docker view with projects, containers, images, volumes and networks. It
also covers the actions with modal confirmations, logs and inspect in the preview panel, and exec in a terminal. On the
resources side, R1 is built (the RAM gauge and the resources view grouped by owner) along with the first R2 actions: end
an agent's process and shut down a simulator. Link has the read and operate rows; the destroy rows are left out. Not built
yet: the MCP tools, the hub-resident service, phase 2 (start on open), notifications, and the R2 alerts, guard and limits.

## Goal

Manage the containers a project runs on, from the same window as the agents that work on it, and from the phone:

- see compose projects first, then their containers: state, health, ports, CPU and memory;
- see images, volumes and networks;
- start, stop and restart; compose up, down and rebuild;
- read logs, followed and searchable, in the preview panel beside the chat;
- open a shell in a container, inspect it, prune with a clear warning;
- work with Docker Desktop, OrbStack, colima, Podman, remote contexts and SSH hosts, and switch between them;
- start a project's services when the project opens or before an agent's job, and wait until they are healthy;
- let agents read container status and logs through MCP ("the API container is crashing, look at its logs") and restart a service, while anything destructive needs the user;
- tell the user, on the computer and on the phone, when a container exits or turns unhealthy;
- show how much memory the computer, the Docker engine, the containers, the agents and the simulators use, and help free it (see *Memory and resources*).

Not in scope:
- writing Dockerfiles or compose files (language support comes from existing extensions, below);
- Kubernetes;
- registries beyond `pull` and the sign-in the `docker` CLI already has;
- running agents inside containers (weighed in *Agents in a container, later*, not planned for now);
- Windows.

## What exists today

### In Faustian

Nothing for Docker. A search of the repository for `docker`, `container`, `compose` and `podman` finds only:
- syntax colours for `Dockerfile` and `Containerfile` in the preview panel (`media/previewview.js`, through the bundled highlight.js);
- `viewsContainers` in `package.json`, which is the editor's word for a group of side panels.

There is no Docker view, no container command, no engine detection and no compose handling. Agents can still run `docker` themselves in their own shell, under their own permission cards.

### In the editor build

- `build/build.sh` copies `extension/` into VSCodium's built-in extensions and `build/patch-product.js` rebrands `product.json`. Neither adds, removes or recommends any other extension, and `extensionsGallery` is left as VSCodium has it, so extensions come from Open VSX.
- VSCodium ships the built-in **Docker Language Basics** (`vscode.docker`): Dockerfile syntax only.
- On Open VSX today (checked for this plan):
  - **Container Tools** (`ms-azuretools.vscode-containers`, 2.4.5), Microsoft's container explorer: containers, images, registries, compose commands. The older **Docker** extension (`ms-azuretools.vscode-docker`, 2.0.0) now only installs it;
  - **Docker DX** (`docker.docker`, 0.19.2), Docker's language server for Dockerfiles and compose files;
  - **Dev Containers** (`ms-vscode-remote.remote-containers`) is not on Open VSX; its licence limits it to Microsoft's builds. Community replacements exist (for example `3timeslazy.vscodium-devpodcontainers`).

  So a Faustian user can install Container Tools today. It is a good explorer, but it knows nothing of chats, the preview panel, the phone or agents, and it shells out to the `docker` CLI for everything.

### On a typical machine

On the Mac this plan was written on: Docker Desktop 4.78 (engine 29.5, API 1.54, minimum 1.40), two contexts (`default` on `/var/run/docker.sock`, `desktop-linux` on `~/.docker/run/docker.sock`, the current one), Compose v5, and two compose projects running at once from two git worktrees of one repository, with the same service names (`app`, `nginx`, `pgsql`, `redis`, ...). Projects per worktree with clashing service names are the normal case the view and the agents must handle.

## Decisions proposed

1. **Faustian's own Docker view, not a dependency on Container Tools.** It is built around compose projects, the chat, the preview panel, the phone and agents. Container Tools stays installable for those who want it; *Install Docker Extensions* (a command) offers it and Docker DX from Open VSX, and installs nothing by itself.
2. **The Engine API over its socket for reading, streaming and single-container actions; the CLI for compose and for terminals.** Details in *Engine API or CLI*.
3. **No Docker Desktop extension APIs** and nothing that only Docker Desktop has. Every engine is reached the same way; engine-specific code is limited to finding its socket and reading its VM size.
4. **One Docker service per computer, in the hub, reached through Faustian Link.** The editor's view, the CLI, the MCP server, the phone and later voice all call the same operations, so they see the same names and obey the same rules. The first phase runs the same code inside the window, so the view does not wait for the hub core.
5. **Three tiers of operations:** read, operate, destroy. Agents may read and operate (restart is always allowed in their own project); destroy always needs a person, and automatic approval never answers it.
6. **Secrets stay out.** Environment values and secret-looking labels are never sent to the phone, to agents, to logs or to the CLI's JSON; the inspect view hides them until clicked, on the computer only.

## Architecture

```
 Docker view (window)   CLI   MCP server (agents, outside clients)   phone page
         \               |                  |                         /
          \──────────── Faustian Link: docker.* operations ─────────/
                                   |
                        hub core: docker service
                 engines · event watch · log and stats streams
                     /            |               \
        unix socket        ssh dial-stdio      tcp + TLS        docker compose / podman (CLI)
  (Desktop, OrbStack,     (remote hosts)      (remote contexts)
   colima, Podman, ...)
```

- **`extension/docker/`**, with no `vscode` dependency and no npm dependency, like `remote/`:
  - `engines.js`: finds engines and contexts, picks one, reports what it is;
  - `api.js`: a small Engine API client on Node's `http` (`socketPath`, or a connection made from an `ssh` child's stdio, or TLS); version negotiation; the stream decoders;
  - `compose.js`: compose projects from container labels and compose files; runs `docker compose` with the right engine;
  - `watch.js`: the event stream per engine, container state, health, exits, OOM;
  - `logs.js`, `stats.js`: shared streams with ring buffers, fanned out to every viewer;
  - `ops.js`: the `docker.*` rows of Link's operation table (names, arguments, result shapes, tier);
  - `redact.js`: what is removed before anything leaves the service.
- **Phase 1** loads it in the window's extension host and the view calls it directly. **Phase 3** loads it in the hub core (the always-on hub proposed by the CLI and MCP plans), one per computer, and the view calls it through Link. The operation table is the same in both, so only the transport changes.
- **One per computer matters** for the event watch and the notifications: two windows must not each say "api exited", and the phone and agents must see one state.

## Engines and contexts

### Finding them

In this order, every candidate that answers `GET /_ping` is listed:

1. `DOCKER_HOST`, then `DOCKER_CONTEXT`, from the editor's environment and from the login shell's (GUI apps on macOS do not get the shell's variables; Faustian already reads a search path from the shell, `SEARCH_PATH`).
2. Docker contexts: `~/.docker/config.json` (`currentContext`) and `~/.docker/contexts/meta/<sha256 of name>/meta.json` (each context's endpoint and, for TLS, `~/.docker/contexts/tls/<hash>/docker/`). Read as files; `docker context` is not run.
3. Known sockets, when no context points at them:

   | Engine | Socket |
   | --- | --- |
   | Docker Desktop (macOS, Linux) | `~/.docker/run/docker.sock`, `~/.docker/desktop/docker.sock`; `/var/run/docker.sock` when it links there |
   | OrbStack | `~/.orbstack/run/docker.sock` |
   | colima | `~/.colima/<profile>/docker.sock` (and `$XDG_CONFIG_HOME/colima/...`) |
   | Rancher Desktop | `~/.rd/docker.sock` |
   | Lima | `~/.lima/<instance>/sock/docker.sock` |
   | Podman (macOS) | the machine's API socket, from `podman machine inspect --format '{{.ConnectionInfo.PodmanSocket.Path}}'` |
   | Podman (Linux) | `$XDG_RUNTIME_DIR/podman/podman.sock` (rootless, needs `podman.socket` on), `/run/podman/podman.sock` |
   | Docker Engine (Linux) | `/var/run/docker.sock` (the user must be in the `docker` group) |

4. **What it is** comes from `GET /info` and `GET /version`: `OperatingSystem` ("Docker Desktop", "OrbStack", ...), `Name`, the `Podman Engine` component, the API version, CPUs and `MemTotal`. Shown as "OrbStack · 8 CPUs · 16 GB".

A socket that exists but does not answer is shown as "stopped", with how to start it (open Docker Desktop or OrbStack; `colima start`; `podman machine start`). Faustian does not start engines by itself; a *Start* button runs that command when the user clicks it.

### Remote engines

- **SSH contexts** (`ssh://user@host`): as the `docker` CLI does, Faustian runs `ssh -o BatchMode=yes -- user@host docker system dial-stdio` and speaks HTTP over the child's stdin and stdout. `BatchMode` means a key or the SSH agent is needed; Faustian never asks for or keeps an SSH password. One `ssh` per engine is kept open while something watches it, and reopened with backoff.
- **TCP with TLS** (`tcp://host:2376`): the context's certificates. A context with plain TCP (no TLS) is listed with a warning and used only when the user turns it on for that context.
- **Ports of remote containers** are not on `localhost`. *Open in browser* offers the host's address, or (later) an SSH port forward (`ssh -L`) made and closed by Faustian.

### Switching

- The view's title shows the engine in use; clicking it lists every engine found, with its state.
- **Faustian's choice is its own** (decided): picking an engine changes what Faustian shows and what its compose commands use (`--context` or `DOCKER_HOST` for the child), not the global current context. Terminals the user opens are not affected. A second item, *Use In Terminals Too*, runs `docker context use <name>` for people who want that.
- The choice is kept per folder (a project on a remote host stays on it) and otherwise globally, in `~/.faustian/docker/state.json`.
- Several engines can be watched at once (for notifications); the view shows one at a time.

## Engine API or CLI

| | Engine API over the socket | `docker` CLI |
| --- | --- | --- |
| Speed | one HTTP request, a few ms | a process per call, 100 ms to 1 s |
| Streams (logs, stats, events) | native, one connection each, easy to share | a process per stream, text to parse |
| Engines | Docker, Podman (its compatible API), every socket above, SSH through `dial-stdio` | needs the right CLI per engine (`docker`, `podman`) |
| Compose | none: compose is client-side | `docker compose`: the real behaviour, file merging, profiles, `.env`, `--wait` |
| Terminals | exec over a hijacked connection: real work to make a good terminal | `docker exec -it` in an editor terminal: works, resizes, colours |

So (decided):

- **API** for listing, inspecting, the event stream, logs, stats, `start` / `stop` / `restart` / `pause` / `unpause` / `kill` / `update` of one container, removing a container, image, volume or network, `system/df` and the prunes.
- **CLI** for compose (`up`, `down`, `build`, `pull`, `config`, `ps` of a project not yet started) and for the exec terminal. Compose is run as `docker compose`, or `podman compose` when only Podman is there; with neither, compose actions are greyed out with the reason.
- The client is written by hand on Node's `http`, like `acp.js` and `remote/ws.js`, with no `dockerode` or other dependency.
- **API version.** `/_ping` gives the server's version; Faustian uses the lower of that and the newest it was tested with, and needs at least 1.41 (one-shot stats). Podman's compatible API reports 1.41 and is tested as its own case.

### Streams, efficiently

- **Events.** One `GET /events?filters={"type":["container"]}` per watched engine, always open while Faustian runs (it costs nothing while idle). It drives the view (no polling for state), the notifications and the agents' "wait for healthy". On reconnect, `since=<last event time>` fills the gap and a fresh `GET /containers/json?all=1` resets the state.
- **Logs.** `GET /containers/{id}/logs?follow=1&stdout=1&stderr=1&timestamps=1&tail=<n>`:
  - decoded from Docker's multiplexed frames (an 8-byte header per chunk, telling stdout from stderr) when the container has no TTY, read raw when it has one;
  - one stream per container however many viewers follow it (the preview, a phone, an agent waiting), each viewer with its own position, as the hub already fans out chat updates;
  - a ring buffer per container (last 5,000 lines or 2 MB), so opening, searching and an agent's "last 200 lines" need no new request;
  - sent to viewers in batches every 100 ms, never per line;
  - a compose project's logs are the services' streams merged by timestamp, each line marked with its service;
  - closed 30 seconds after the last viewer leaves.
- **Stats.** CPU and memory for every running container would be one streaming connection each, sending a second-by-second JSON document; that is too much to keep for 20 containers nobody looks at. Instead:
  - `GET /containers/{id}/stats?stream=false&one-shot=true` every 3 seconds, only for containers shown (an open project in the view, the resources view, a phone looking at them);
  - at most 8 requests at once;
  - CPU % from two of Faustian's own samples (`cpu_stats.cpu_usage.total_usage` and `system_cpu_usage` deltas, times `online_cpus`), since one-shot results carry no previous sample;
  - memory as `usage` minus the page cache (`inactive_file` on cgroup v2, `cache` on v1), which is what `docker stats` shows, with `limit`;
  - nothing at all while no view, phone or agent asks.

## The Docker view

A side panel, **Docker**, in Faustian's group (`faustian.docker`, a `SidePanel` like the MCP panel), with *Open In A Tab* for a wide version. Both show the same state.

### Projects first

- **Compose projects** are found from container labels (`com.docker.compose.project`, `.project.working_dir`, `.project.config_files`, `.service`, `.container-number`, `.oneoff`), and from compose files in the open folders even when nothing runs yet (`compose.yaml`, `compose.yml`, `docker-compose.yaml`, `docker-compose.yml` and their `override` files).
- **Order:** projects of the open folders first, marked with the folder; then other running projects; then single containers with no project, under *Other containers*.
- **A project row:** name, folder (`~/code/shop`, or the worktree's name), how many services run out of how many (`4/5`), the worst health among them, CPU and memory together, and buttons: *Up*, *Down*, *Restart*, *Rebuild*, *Logs*.
- **Worktrees:** two projects from two worktrees of one repository are shown under the repository's name with the worktree beside each, so `app` in one is never confused with `app` in the other.

### Containers

Each row (a service of a project, or a container):
- **state:** running, paused, restarting (with how many times), exited (with its code and when), created;
- **health:** healthy, unhealthy, starting, or none; the last failing check's output on hover;
- **ports:** each published port as a link: *Open In Browser*, *Open In Preview* (the preview beside the chat, as for links today; some pages refuse to be shown inside another page and say so), *Copy Address*;
- **CPU and memory**, with the memory limit when one is set, as a small bar;
- **image and uptime**;
- **actions:** start, stop, restart, pause and unpause; *Logs*; *Terminal*; *Inspect*; *Remove* (destroy tier).

A container that keeps restarting, or exited with a code other than 0, is marked, and its last 20 log lines are one click away.

### Images, volumes, networks

Three more sections (tabs in the wide version), each with size and what uses it:
- **images:** repository, tag, size, created, the containers using it, dangling ones marked; *Pull*, *Remove*;
- **volumes:** name, driver, size (from `system/df`, which can be slow: computed when the section opens, not before), the containers and projects using it, anonymous ones marked; *Remove*;
- **networks:** name, driver, the containers on it; *Remove* for user-made ones.

### Actions in detail

- **Start, stop, restart** of a container: API calls, at once, with the row showing the transition.
- **Compose up** (`docker compose -p <project> -f <files> up -d --wait`): output in the preview panel as a log; `--wait` makes it end when services are running and healthy.
- **Compose down:** removes the project's containers and networks, keeps volumes. A normal confirmation ("Remove the 5 containers of shop? Volumes are kept").
- **Compose down with volumes** (`down -v`): a separate item, never a checkbox on *Down*. Its confirmation lists each volume with its size and asks for the project's name to be typed.
- **Rebuild** (`up -d --build --wait`, optionally for one service): build output in the preview panel.
- **Pull** (`compose pull`, or an image's pull).

### Logs in the preview panel

The preview panel already shows files, links, subagents and simulators per chat. Logs become one more kind:

- a card in the strip, `Logs · api` or `Logs · shop` for a whole project, added when the user opens logs from the view, when an agent reads them, or when a notification is clicked;
- the log view: the lines with their time and (for a project) the service in a colour; stderr marked; ANSI colours kept;
- **follow:** on by default; scrolling up pauses it, with a "N new lines" button to jump back;
- **search:** a box that filters or highlights (plain text or a regular expression), within the buffer; *Load earlier* asks the engine for the hour before;
- **filters:** services of the project, stderr only, since a time;
- **wrap**, **copy**, **save as a file**;
- **send to the chat:** selected lines (or the last 100) go into the chat's composer as a quoted block with the container's name, ready for the user to add a question; nothing is sent by itself;
- the stream runs only while the card is in sight, as simulator screens already do.

### Terminal

*Terminal* opens an editor terminal named after the container running `docker exec -it <id> sh -c 'command -v bash >/dev/null && exec bash || exec sh'` (`podman exec` for Podman), with `--context` or `DOCKER_HOST` set for the chosen engine. The user picks a different shell or a user from the row's `...` menu. A stopped container offers *Start And Open Terminal*. The terminal opens beside the chat by default (`faustian.docker.terminalLocation`: `editor` or `panel`).

### Inspect

*Inspect* shows `GET /containers/{id}/json` (or the image's, volume's, network's) in the preview panel's code view as coloured JSON, with:
- every value of `Config.Env` replaced by `•••` (names kept); a *Show Values* button on the computer only reveals them, for that view only;
- label values whose name looks secret (`password`, `secret`, `token`, `key`, `auth`, `credential`, case-insensitive) hidden the same way;
- a summary on top: image, command, restart policy, mounts, ports, networks, health check, memory limit.

### Prune

*Clean Up* in the view's `...` menu opens a dialog that first shows what would go, with sizes from `system/df`:
- stopped containers;
- dangling images (and, ticked separately, unused images);
- unused networks;
- build cache;
- unused volumes: off by default, in red, with each volume's name, size and the project it came from. Since API 1.42 prune removes only anonymous volumes unless `all=true`; Faustian says which it is doing.

Nothing is removed until *Remove* is clicked; with volumes ticked, the button reads "Remove N volumes (X GB) for good" and a second confirmation follows. Prune is never part of an automatic action and is not offered to agents or the phone.

## Projects and services

### A folder's compose file

- When a folder opens, Faustian looks for its compose files (the names above, at the folder's top and in one level of `docker/`, `deploy/`, `.devcontainer/`; and `COMPOSE_FILE` in its `.env`). `docker compose config --format json` gives the services, their ports and health checks without starting anything.
- The project's name is what compose would use (`name:` in the file, `COMPOSE_PROJECT_NAME`, or the folder's name), so a running project is matched to its folder by the `working_dir` label, and two worktrees stay two projects.
- A folder may have several compose files (`compose.yaml` and `compose.test.yaml`); each is a project, and the folder's settings say which is the default.

### "Start this project's services"

- **When the project opens** and its services are not running: a notice, "shop has 5 services (api, db, redis, ...). Start them?", with *Start*, *Always For This Folder* and *Not Now*. The choice is kept per folder in `~/.faustian/docker/projects.json`, not in the repository. Default: ask (`faustian.docker.startOnOpen`: `ask`, `always`, `never`).
- **Before an agent's job:** the new-agent picker and the chat's menu get *Start services first*. With it, Faustian runs `compose up -d --wait` before the first prompt is sent; the chat shows a notice item ("Starting shop's services... db healthy, api healthy") and the prompt waits. If a service fails or the wait times out (`faustian.docker.healthTimeout`, 120 s), the chat says which one and why (its last log lines), and the prompt is sent anyway with a note to the agent that the service is down, unless the user stops it.
- **Health waits** use the events stream: `health_status: healthy` for services with a health check, `start` plus 2 seconds for those without. `compose up --wait` does the same; Faustian also watches events so it can show each service's progress.
- Services started this way are not stopped when the chat ends. *Stop services when the folder closes* is a per-folder choice, off by default.

## Faustian Link: the Docker operations

Rows added to Link's operation table (`link/ops.js`, from the MCP plan; the CLI plan calls it `hub-client`). Every client (view, CLI, MCP server, phone, voice) goes through them.

| Operation | Arguments | Tier |
| --- | --- | --- |
| `docker.engines` | | read |
| `docker.useEngine` | engine, folder or window | read (changes only Faustian's view) |
| `docker.projects` | engine?, folder? | read |
| `docker.containers` | project?, all? | read |
| `docker.inspect` | target | read (redacted) |
| `docker.logs` | target, tail?, since?, until?, grep?, stderrOnly?, follow? | read |
| `docker.stats` | targets | read |
| `docker.images`, `docker.volumes`, `docker.networks`, `docker.df` | | read |
| `docker.waitHealthy` | project or target, timeout | read |
| `docker.start`, `docker.stop`, `docker.restart`, `docker.pause`, `docker.unpause` | target | operate |
| `docker.composeUp` | project, services?, build?, wait? | operate |
| `docker.pull` | image or project | operate |
| `docker.setMemory` | target, limit | operate (see *Memory and resources*) |
| `docker.composeDown` | project, volumes? | destroy |
| `docker.remove` | container, image, volume or network | destroy |
| `docker.kill` | target | destroy |
| `docker.prune` | kinds | destroy (not for agents or the phone) |

- **Targets** are resolved the same way for everyone (`link/resolve.js`): a service name within the caller's project (`api`), `project/service`, a container name, or a unique id prefix. For an agent, "its project" is the compose project whose folder is the chat's folder or contains it, so `api` in one worktree never means `api` in another. Two matches is an error listing both.
- **Results** carry names, states, health, ports, numbers and log lines. Never environment values, secret-looking labels, registry credentials or the contents of `~/.docker/config.json`.
- **The tier is enforced by the hub's docker service**, not by the client, as for every Link rule.

## Agents and Docker

### MCP tools

The `faustian` MCP server (MCP plan) gets these tools, built from the rows above:

| Tool | What it does |
| --- | --- |
| `docker_status` | the projects of the chat's folder (or a named one): services, state, health, exit codes, restarts, ports, CPU and memory |
| `docker_logs` | lines of a service or container: `tail` (200, at most 2,000), `since`, `grep`, `stderrOnly`; each line cut at 2,000 characters |
| `docker_inspect` | the redacted summary of a container: image, command, mounts, ports, health check and its last results, restart policy, limits |
| `docker_wait_healthy` | waits (at most 120 s, then `pending`, as `send_message` does) until services are healthy |
| `docker_restart`, `docker_start`, `docker_stop` | the action, then the new state |
| `docker_compose_up` | `up -d --wait`, optionally with `build` and chosen services; returns per-service state and, for failures, their last log lines |
| `docker_compose_down`, `docker_remove` | always ask the user; see below |

"The API container is crashing, look at its logs" becomes `docker_status` (api: restarting, exit code 1, 7 restarts) then `docker_logs api --tail 200 --stderrOnly`, with no shell and no `docker` CLI needed by the agent.

### What an agent may do

| Tier | Agents | Notes |
| --- | --- | --- |
| read | yes | in any project; logs and inspect are redacted as above |
| operate | yes in the chat's own projects (restart is always allowed there); elsewhere asks, as reaching another chat does in the MCP plan (`faustian.docker.agentReach`: `ask`, `own`, `all`) | each action shows in the chat as a notice ("Deli Recep restarted shop/api") and goes to the log |
| destroy | only with the user's confirmation, every time | never answered by automatic approval or an automatic mode; never by another agent |

- **The confirmation is Faustian's own**, not an ACP permission card: automatic approval answers permission cards, so the destructive question must not be one. It is a dialog in the window of the chat ("Deli Recep wants to remove shop's 5 containers and volumes `shop_db` (2.1 GB), `shop_redis` (40 MB). Allow once?") and, while phone access is on, the same question on paired phones. The first answer counts; no answer in 2 minutes is a refusal. `down -v` and volume removal ask for the project's name to be typed on the computer, and cannot be approved from the phone.
- **Prune is not offered to agents** at all.
- **No exec tool.** Running commands in a container is what the agent's own shell does, under its own permission cards; adding an MCP exec would be a second way around them. (Open question 4.)
- **What this does not stop:** an agent allowed to run any shell command can still run `docker rm` itself. That is the agent's permission system's job, as the MCP plan says of the hub socket. The note given to agents (`AgentSession.systemNote`) tells them to use the `docker_*` tools for containers, which are logged, shown in the chat, and ask the user for destructive steps.
- **Logs go to the model provider.** Whatever an agent reads is sent to its model. The tools cut lines and counts; `faustian.docker.agentLogs` (`on`, `ask`, `off`) lets a user keep logs from agents, and a project can be marked private in the view.

### Outside clients

Outside MCP clients (Claude Desktop and the like) get the same tools under the MCP plan's grants: `read` covers the read tier; a new `docker` grant (off by default) covers operate; destroy still asks at the computer.

## Phone

On the phone page, a **Services** tab next to the chat list:
- the projects and containers of every engine Faustian watches, projects of open folders first, with state, health and memory;
- **Restart** (operate tier), **Start** and **Stop**, each with a short confirmation on the phone;
- **Logs:** the last 200 lines, then follow live, with a search box and a stderr filter; streamed through the hub over the existing encrypted channel, in batches;
- **Ports:** shown, not opened (a container's port on `localhost` means nothing on the phone; remote access does not forward them);
- not on the phone: compose down, remove, prune, terminal, inspect values. Approving an agent's destructive request is allowed from the phone, except `down -v` and volume removal.
- The phone's allowlist grows by the read and operate rows only, written as Link grants, as the MCP plan's open question 7 suggests.

## Notifications

The hub's event watch decides; windows and phones only show.

- **What is noticed:**
  - a container exits with a code other than 0, or is killed by the OOM killer (`oom` event, or `State.OOMKilled`), when nobody asked it to stop (a `stop` or `kill` event from a user just before is not a crash);
  - a container turns `unhealthy`, or stays `starting` past its health check's start period;
  - a container restarts in a loop (3 restarts within 5 minutes): one notice with the count, not one per restart;
  - an engine stops answering, or comes back.
- **Which ones:** `faustian.docker.notify`: `projects` (default: projects of open folders and projects started from Faustian), `all`, or `off`; and per project in the view.
- **On the computer:** an editor notification with *Show Logs* (opens the log card in the preview), *Restart* and *Ask The Agent*: the last 100 lines go into the composer of the chat working in that folder, for the user to send.
- **In the chat:** the chat whose folder is the project's gets a notice item ("api exited with code 1"); it does not start a turn. `faustian.docker.tellAgent` (off by default) sends it to the agent as a message instead.
- **On the phone:** pushed through the phone's Web Push (remote access phase 2) with as little as possible ("shop/api is unhealthy"); while the page is open, a banner.
- **Not too many:** one notice per container per 10 minutes for the same cause; a summary when more than 3 fire at once.

## Memory and resources

The second request: show how memory is spent on the computer, by Docker and by everything Faustian runs, and help free it. Containers are one owner among several; the agents, their MCP servers and the simulators are often the bigger ones.

### What is shown

- **The computer:**
  - macOS: total, used (as Activity Monitor counts it: app memory, wired, and compressed, from `vm_stat`'s pages), free, cached, swap used (`sysctl vm.swapusage`), and **memory pressure** (`sysctl kern.memorystatus_vm_pressure_level`: 1 normal, 2 warning, 4 critical; `memory_pressure` gives the same with more text but costs more). A small helper calling `host_statistics64` would avoid two processes per sample; it is only worth building if sampling shows up in profiles;
  - Linux: `/proc/meminfo` (`MemTotal`, `MemAvailable`, `SwapTotal`, `SwapFree`) and pressure from `/proc/pressure/memory` (PSI `some` and `full` averages), all read as files.
- **The Docker engine's VM:** its limit against what it uses, which differs per engine:
  - Docker Desktop: the limit from its settings file (`MemoryMiB`) and `MemTotal` from `/info`; the host memory the VM process really takes (the virtualization process's resident size);
  - OrbStack: memory is given back to macOS as containers free it, so the figure that matters is the host-side size; the cap from `orb config get memory_mib`;
  - colima: the limit from `colima list --json`; the host-side size of its VM process;
  - Podman: `podman machine inspect` for the limit;
  - Linux engines run without a VM: containers' memory is the computer's.
  Shown as "VM limit 24 GB · VM takes 6.1 GB of the Mac · containers 3.2 GB".
- **Each container:** memory against its limit (or the VM's, when it has none), from the stats samples above; CPU.
- **Faustian and its agents:** each chat's process tree, from the agent's child process (`acp.js` already spawns it and holds its pid): the ACP adapter (`node`), the agent CLI (`claude`, `codex`, ...), its MCP servers, and what the agent started (a test run, a dev server). Summed per chat, with the biggest process named. The editor itself (its main, window and extension host processes) and the hub, as one line.
- **Simulators and emulators:** booted iOS simulators (`simctl`, already used by the preview) with the memory of their processes; Android emulators (`qemu-system-*` processes, named by `adb devices`).

### Where

- **A status bar gauge:** "RAM 71%" with a colour by pressure (normal: none; warning: amber; critical: red) and swap when it is above 1 GB. Hover: the top five owners. Click: the resources view.
- **A resources view** (`faustian.resources`, a side panel with a tab version): a list like `top`, grouped by owner and sorted by memory:
  - agents, one group per chat (nickname, account colour, idle for how long), expanding to its processes;
  - containers, one group per compose project, expanding to services;
  - simulators and emulators;
  - the editor and the hub;
  - "everything else" as one line (the computer's used memory minus the above), so the groups add up.
  Each group shows memory, its share, CPU, and a small trend of the last 10 minutes.
- **The phone:** the gauge on the chat list, and a **Resources** section in the Services tab with the same groups (no process names beyond the agent CLI's, no command lines).

### Actions

- **Containers:** stop, restart (as above); **pause and unpause** (frees CPU, not memory; the view says so); **set the memory limit** with `POST /containers/{id}/update` (`Memory` and `MemorySwap`), which applies at once. The dialog says the limit lasts until compose recreates the container, and offers to copy the `mem_limit` line for the compose file; Faustian does not edit the file.
- **Agents:**
  - *Close Chat* for an idle chat (the tab closes, the agent process ends; it can be reopened from the Chats panel as today);
  - *Sleep Chat*: the agent process ends but the tab stays, marked asleep, and the next message reopens the same conversation (as restoring tabs at start already does). An option, `faustian.resources.sleepIdleChats` (off; or after 30, 60, 120 minutes idle), does it automatically for chats that are idle, not waiting for permission and have no queued message;
  - *End Process* for one process of a chat's tree (a runaway dev server), with a confirmation naming it.
- **Simulators:** *Shut Down* (`xcrun simctl shutdown <udid>`; for Android, `adb -s <serial> emu kill`), listed with how long each has not been shown in the preview. Never automatic.
- **Docker VM limits:** a suggestion, never a change. When the VM's limit is more than half the computer's memory and pressure is often at warning, or when containers sit near the VM's limit, the view suggests a size and says how to set it for that engine (Docker Desktop's settings, `orb config set memory_mib`, `colima start --memory`, `podman machine set --memory`). Changing it restarts the engine, so Faustian only opens the place to do it.
- **Heavy starts wait or ask.** While pressure is at critical, or at warning with swap growing, starting a new agent, `compose up` or a rebuild, and booting a simulator first ask: "Memory is under pressure: 1.2 GB free, 9 GB swap. Start anyway?" Work that nobody is watching (services started before an agent's job; scheduled jobs, when Faustian has them) waits up to 10 minutes for pressure to drop, then asks. `faustian.resources.guard`: `ask` (default), `wait`, `off`.

### Alerts

Each goes to the computer (an editor notification with the matching action) and to the phone (Web Push), with the same rate limit as container notices:
- pressure at critical for 30 seconds;
- swap grew by more than 2 GB in 10 minutes;
- a container above 90% of its memory limit for a minute, or OOM-killed;
- an agent's process tree that keeps growing: more than 1 GB in 15 minutes without falling, or above 4 GB (`faustian.resources.agentLimitGB`), naming the chat and the process;
- the Docker VM above 90% of its limit.

### Agents

- MCP tools: `resources_summary` (memory, swap, pressure, the top owners by group) and `docker_stats` (per container, with limits). Read tier; no process command lines, no environment.
- An agent may stop or end only what its own chat started (its process tree; containers it started through `docker_compose_up` or `docker_start`, remembered by the hub). Stopping, pausing, limiting or ending anything else, including another chat's processes and any simulator, needs the user's confirmation, as the destroy tier does. Agents cannot close or put to sleep other chats.

### Keeping it cheap

- **Two speeds.** The gauge samples every 10 seconds: one `sysctl` process on macOS (a few milliseconds), file reads on Linux. While the resources view, the Docker view or a phone's Resources section is in sight, every 2 seconds.
- **Process trees** come from one `ps -axo pid,ppid,rss,%cpu,comm` (macOS) or `/proc/<pid>/stat` reads (Linux) per sample, only while the resources view is in sight, and otherwise once a minute for the leak alert.
- **Container stats** only as described under *Streams*: one-shot, for containers in sight, at most 8 at a time; for alerts, the events stream (`oom`, `die`) costs nothing, and the "near its limit" check runs once a minute for containers that have a limit.
- **VM sizes** are read when the engine is found and once a minute after that.
- **One sampler per computer,** in the hub (phase 3 onwards), whatever the number of windows; until then, in the focused window only.
- Its own cost is measured in phase R1: the hub's CPU with the gauge on must stay under 0.5% of one core.

## Agents in a container, later

Running an agent's commands inside a dev container or a sandbox container would contain mistakes (`rm -rf`, a bad migration) to the container and keep the host clean. Weighed:

- **For:** a real boundary, unlike the hub's rules; a project's toolchain without installing it on the host; easy reset.
- **Against, today:**
  - the agents run their own tools inside their own process. Faustian cannot move only the commands into a container; the whole agent CLI would have to run there, with its account directory (sign-ins, refreshed tokens) mounted in, which puts credentials inside a container the agent controls;
  - Claude Code and Codex already have their own sandboxing; a second layer may fight with them;
  - Dev Containers is not available to VSCodium builds; `devcontainer.json` support would mean the open `@devcontainers/cli` or our own reading of the file;
  - file watching, previews and the editor's diff view all expect the files on the host (a bind mount keeps that working, but permissions and speed on macOS vary by engine).
- **So:** later, as its own plan, starting from "run this chat's agent with `docker exec` in the project's dev container, with the workspace bind-mounted and the account directory mounted", tried with one tool first. Nothing in this plan blocks it.

## Settings and commands

- `faustian.docker.enabled` (true): the view, the engine watch and the notifications.
- `faustian.docker.engine` (`auto`): an engine or context name to prefer.
- `faustian.docker.notify` (`projects`): `projects`, `all`, `off`.
- `faustian.docker.tellAgent` (false).
- `faustian.docker.startOnOpen` (`ask`): `ask`, `always`, `never`.
- `faustian.docker.healthTimeout` (120).
- `faustian.docker.terminalLocation` (`editor`).
- `faustian.docker.agentReach` (`own`): `own`, `ask`, `all`.
- `faustian.docker.agentLogs` (`on`): `on`, `ask`, `off`.
- `faustian.resources.gauge` (true), `faustian.resources.guard` (`ask`), `faustian.resources.sleepIdleChats` (`off`), `faustian.resources.agentLimitGB` (4).
- **Commands:** *Faustian: Docker* (focus the view), *Docker: Choose Engine*, *Docker: Start Project Services*, *Docker: Show Logs*, *Docker: Open Terminal In Container*, *Docker: Clean Up*, *Install Docker Extensions*, *Faustian: Resources*.
- **CLI** (once the CLI plan's command exists): `faustian docker ps|logs|restart|up|down|stats`, and `faustian resources`, mapped onto the Link rows, with `--json`.

## Phases

### Phase 1: the engine client and the Docker view (about 1.5 weeks)

In the window, with no hub dependency.

1. `docker/engines.js`, `api.js`, `compose.js`, `watch.js`, `logs.js`, `stats.js`, `redact.js`, `ops.js`.
2. The view: projects, containers, images, volumes, networks; start, stop, restart, pause; compose up, down, down with volumes, rebuild, pull; ports to browser and preview.
3. Logs in the preview panel; the terminal; inspect; clean up.
4. Engine switching.

Done when:
- on a Mac with Docker Desktop, one with OrbStack, one with colima, and on Linux with Docker Engine and with rootless Podman: the engine is found and named, and the view lists projects and containers within 300 ms of opening;
- two worktrees' projects with the same service names are shown apart, each under its folder;
- a container stopped from a terminal shows as exited in the view within a second, without polling;
- following a project's logs that print 1,000 lines a second keeps the editor responsive (no frame over 50 ms) and loses no line; search finds a line among 5,000;
- with no view in sight, Faustian makes no stats request (checked in the engine's request log);
- `down -v` cannot run without typing the project's name; prune shows sizes before removing;
- no environment value appears in the inspect view before *Show Values*, nor in any log Faustian writes;
- an SSH context to a Linux host lists its containers and follows a log.

### Phase 2: projects and services (about 3 days)

1. Compose files of open folders, `compose config`, the start-on-open notice and its per-folder choice.
2. *Start services first* for a new agent, with the health wait and the notices in the chat.

Done when:
- opening a folder with a compose file and nothing running offers to start it once, and *Always* starts it next time without asking;
- an agent started with *Start services first* sends its prompt only after every service with a health check is healthy; a failing service is named in the chat with its last lines.

### Phase 3: the hub and Faustian Link (about 4 days)

Requires the hub core (phase 0 of the CLI or MCP plan).

1. The docker service in the hub; the view calls it through Link; one event watch per engine for the computer.
2. Notifications on the computer and in chats.
3. The `faustian docker` commands, if the CLI exists by then.

Done when:
- two windows open: one notification per crash, not two;
- an exit, an unhealthy container and a restart loop each give one notice with *Show Logs* and *Restart* working;
- the view behaves as in phase 1, through Link.

### Phase 4: agents (about 4 days)

Requires the MCP server (MCP plan, phase 1).

1. The `docker_*` tools, tiers, reach, chat notices, the destroy confirmation in the window and on the phone, the note to agents.

Done when, with Claude Code and Codex:
- told "the API container is crashing, look at its logs", the agent finds it through `docker_status` and reads its logs without running `docker` in a shell;
- `docker_restart` of its own project's service works without asking and shows in the chat;
- `docker_compose_down` asks the user every time, also with automatic approval on and in an automatic mode; refusing or not answering in 2 minutes refuses the call;
- an agent asking to restart another folder's project triggers the reach question;
- no tool result contains an environment value (checked with a container holding a known secret in its environment).

### Phase 5: the phone (about 4 days)

Requires remote access phase 2 for push.

1. The Services tab: list, start, stop, restart, logs with search; the destroy approval for agents' requests.
2. Notifications by Web Push.

Done when, from a phone on mobile data: the services of two projects show with their health; a restart is reflected within 2 seconds; a followed log shows new lines within a second; a crash notification arrives with the page closed.

### Resources phases

- **R1, the gauge and the view (about 4 days, with phase 1):** computer memory, swap and pressure on macOS and Linux; the Docker VM per engine; containers; agents' process trees; simulators and emulators; the status bar gauge and the resources view; read only.
  Done when the groups add up to the used memory within 5% (against Activity Monitor and `free`), the pressure colour follows `memory_pressure` under a synthetic load, and the sampler's cost stays under 0.5% of a core.
- **R2, actions, alerts and the guard (about 4 days, with phase 3):** pause, memory limits, close and sleep chats, end a process, shut down simulators, VM suggestions; the alerts; heavy starts that ask or wait.
  Done when a container OOM-killed in a test raises one alert; an agent process growing past the limit is named in an alert; a slept chat continues its conversation on the next message; starting an agent under critical pressure asks first.
- **R3, the phone and agents (about 3 days, with phases 4 and 5):** the Resources section on the phone, the gauge on its chat list; `resources_summary` and `docker_stats`; confirmations for stopping what an agent did not start.
  Done when the phone shows the same groups as the view, and an agent asking to stop another chat's container or a simulator needs the user's answer.

## Tests

- **Unit tests:**
  - the multiplexed log decoder (split frames, a frame across two chunks, TTY streams), the ring buffer, merging by timestamp;
  - CPU and memory from one-shot samples, cgroup v1 and v2;
  - engine discovery against fake home folders (contexts, each engine's socket, `DOCKER_HOST`);
  - compose project grouping from labels, worktrees with clashing names;
  - target resolution (service in own project, `project/service`, prefixes, two matches);
  - redaction of `Config.Env`, secret-looking labels and compose `config` output;
  - tiers and reach per caller; the destroy confirmation not being answered by automatic approval;
  - notification rules: user stop versus crash, restart loops, rate limits;
  - memory figures from recorded `vm_stat`, `sysctl` and `/proc/meminfo` output; process trees from recorded `ps` output.
- **A fake engine:** a small HTTP server on a Unix socket that plays recorded Docker and Podman answers and event streams, for the view and the hub in CI, where no engine runs.
- **In a test window over CDP**, as for other features: the view, logs in the preview, an agent stub calling `docker_*` tools.
- **By hand:** Docker Desktop, OrbStack, colima, Podman on macOS; Docker Engine and Podman on Linux; one SSH context.

## Open questions

1. **Bundling extensions.** Should Faustian recommend or bundle Docker DX for compose and Dockerfile language support (it is Docker's, on Open VSX), or only offer it from *Install Docker Extensions*?
2. **Where phase 1 lives.** If the hub core lands first, is it better to build the docker service in the hub from the start and skip the in-window step?
3. **`compose down` for agents.** Proposed: every `down` asks, with or without volumes. Should `down` without volumes be operate tier inside the agent's own project, since it loses only containers?
4. **Exec for agents.** Should agents get a `docker_exec` tool (logged, in their own project only), or stay with their own shell and its permission cards (proposed)?
5. **Logs and privacy.** Is `agentLogs: on` the right default, given that logs are sent to the model provider? Should Faustian also mask token-like strings in log lines given to agents, at the risk of hiding what they need?
6. **Remote ports.** Is an SSH port forward made by Faustian worth it in phase 1 for remote engines, or later?
7. **Sleeping chats.** Can every tool's conversation be reopened reliably after its process ends (Claude Code and Codex can; the others to check), and should sleeping idle chats be on by default when pressure is high?
8. **The macOS helper.** Is the `sysctl` and `vm_stat` route accurate and cheap enough, or should a small signed helper read `host_statistics64` and process memory directly?
9. **Docker Desktop's settings file.** Its path and key for the VM's memory are not a public interface and may change; is reading it acceptable, or should Faustian show only `MemTotal` and the VM process's size?
