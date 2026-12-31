# Drydock: build plan

The app is called "Drydock".

A desktop app for seeing and controlling local Docker containers, including rebuilding and updating individual Compose services. Built with Tauri 2, a Rust backend, and the EVA-UI component set in its **Modern** theme.

---

## 0. Instructions for the building agent

- Read this whole file before writing code.
- Build in the milestone order in section 10. Each milestone must build and pass its checks before the next one starts.
- Check current versions of every dependency and tool. Do not rely on remembered APIs, especially for Tauri 2, `bollard`, Tailwind and the shadcn CLI.
- EVA-UI component names and props below are not verified against source. After installing, read the files in `src/components/evangelion/` and follow them.
- Never test destructive actions on the owner's existing containers. Use only the fixture project in section 9.
- Ask the owner before installing system-level software.
- If something here turns out to be impossible or wrong, say so and propose an alternative.

## 1. Language decision

EVA-UI is a **React** library. It cannot be used from Rust UI frameworks such as egui or Leptos. This plan therefore uses:

| Layer | Language |
|---|---|
| All Docker logic, process handling, state | Rust |
| UI | TypeScript + React 19 (thin, no business logic) |

If the owner requires a Rust-only UI, stop and ask. That means re-creating the EVA-UI look in Leptos or similar, which is a different plan.

## 2. Scope of version 1

**In**
- List all containers, grouped by Compose project, with standalone containers in their own group
- State, health, image, ports, uptime, CPU and memory
- Start, Stop, Restart for any container
- Rebuild, Rebuild from scratch and Update for Compose services
- Live container logs
- Live output of build, pull and update jobs, with Cancel
- Clear screen when Docker is missing or not running

**Out**
- Updating or recreating containers started with `docker run`
- Removing containers, images, volumes or networks
- Editing Compose files, including version tags
- Remote hosts, registry login UI, Swarm, Kubernetes
- Auto-update of containers on a schedule
- Installer signing and app auto-update

## 3. Stack

- **Shell:** Tauri 2
- **Rust:** `tokio`, `bollard` (Docker Engine API), `serde`, `serde_json`, `thiserror`, `tracing`
- **Frontend:** Vite, React 19, TypeScript (strict), Tailwind CSS, shadcn CLI
- **Fonts:** Geist and Geist Mono, bundled locally (for example through `@fontsource-variable`), with no network requests at runtime
- **Package manager:** pnpm

## 4. Architecture

```
React UI  --invoke()-->  Tauri commands  -->  docker module (bollard)  --> Docker Engine
          <--events----                  -->  compose module (CLI)    --> docker compose
                                         -->  git module (CLI)        --> git
```

- **Reads and simple actions** (list, inspect, stats, logs, events, start, stop, restart) use `bollard`.
- **Compose operations** run the `docker compose` CLI through `tokio::process::Command`.
- Arguments are always passed as a list. Never build a shell string.

### Suggested layout

```
src-tauri/src/
  main.rs
  commands.rs      # Tauri commands only
  docker.rs        # bollard client
  compose.rs       # project discovery and compose jobs
  git.rs
  jobs.rs          # job registry, locking, cancel, output streaming
  model.rs         # types shared with the UI
  error.rs
src/
  App.tsx
  api.ts           # typed wrappers around invoke and events
  components/evangelion/   # installed by shadcn
  features/containers/
  features/logs/
  features/jobs/
fixtures/demo-stack/
```

### Commands

| Command | Purpose |
|---|---|
| `check_environment` | Engine reachable, `docker`, Compose v2 and `git` present, with versions |
| `list_containers` | All containers with Compose metadata |
| `container_action(id, start\|stop\|restart)` | Simple lifecycle |
| `start_logs(id)` / `stop_logs(stream_id)` | Stream logs |
| `preview_job(project, service, kind)` | Return the exact commands and any warnings |
| `run_job(project, service, kind)` | Start a job, return `job_id` |
| `cancel_job(job_id)` | Kill the job's process tree |

### Events

`containers-changed` (from the Docker events stream), `stats`, `log-line`, `job-output`, `job-finished`.

### Connecting to the engine

Both `bollard` and the CLI must talk to the **same** engine. Honour `DOCKER_HOST`, otherwise resolve the active Docker context (`docker context inspect`), then fall back to platform defaults. Refuse non-local endpoints in version 1. GUI apps (notably on macOS) may not inherit the terminal's `PATH`, so locate `docker` and `git` explicitly.

## 5. Compose behaviour

### Discovery

Read these container labels:

- `com.docker.compose.project`
- `com.docker.compose.service`
- `com.docker.compose.project.working_dir`
- `com.docker.compose.project.config_files` (comma-separated)
- `com.docker.compose.project.environment_file` (if present)

Every Compose call passes the same project name, project directory, all config files and env file:

```
docker compose -p <project> --project-directory <dir> -f <file> [-f <file>...] [--env-file <env>] ...
```

Run `config --format json` to find out whether a service has a `build` section. Treat its output as sensitive, because it contains resolved environment values: never log it or send it to the UI.

If the directory or a config file is missing or unreadable, keep Start, Stop, Restart and Logs, and disable Rebuild and Update with the reason shown.

### Jobs (after the common prefix above)

| Kind | Service has `build` | Service uses an image only |
|---|---|---|
| Rebuild | `up -d --build --no-deps <svc>` | Not offered |
| Rebuild from scratch | `build --no-cache <svc>`, then `up -d --no-deps <svc>` | Not offered |
| Update | optional `git pull --ff-only`, `build --pull <svc>`, then `up -d --no-deps <svc>` | `pull <svc>`, then `up -d --no-deps <svc>` |

Rules:

- If the service was **stopped** before the job, replace `up -d` with `up --no-start` (and `up -d --build` with `build` followed by `up --no-start`), so it stays stopped.
- Stop at the first failed step. A failed build or pull must leave the running container untouched.
- One job per project at a time.
- A job applies to every replica of a scaled service. Say so in the confirmation.
- `git pull` is opt-in per job through a checkbox, off by default. Offer it only if the directory is a Git work tree with a clean status and an upstream. It pulls the whole repository, which may affect other services.
- Disable Git and Compose credential prompts that would hang (`GIT_TERMINAL_PROMPT=0`) and show the error.

### Warnings to show before running

- Data written inside the container, outside volumes and bind mounts, will be lost.
- `up` applies any changes made to the Compose files since the container was created.
- Variables that came from the original terminal session are not available to the app and may resolve differently.
- A pinned tag such as `postgres:16` only gets newer images under that tag.

## 6. UI

### EVA-UI setup

Docs: https://www.ff.bio/ui/evangelion/docs/installation and https://www.ff.bio/ui/evangelion/docs/theming

1. Scaffold Tauri 2 with React and TypeScript on Vite.
2. Set up Tailwind and the `@/` path alias, then run `pnpm dlx shadcn@latest init`.
3. Add only the components used, for example `pnpm dlx shadcn@latest add https://www.ff.bio/r/eva-progress.json`.
4. The docs assume Next.js. With Vite, load fonts manually and replace any `next/*` imports such as those in `fonts.ts`.
5. Review the installed code before committing. It is third-party code. The page states MIT; keep the license notice.

### Modern theme

- Fixed to Modern, with no theme switcher.
- Styles are scoped to `.eu-shell`. Set `data-theme="modern"` and `data-fui` on the shell, using the shell component's own API if it has one. Also render portals (dialogs, toasts, tooltips) so they keep the theme.
- Use the `--eu-*` variables for all colors. Do not hard-code values.
- Geist for text, Geist Mono for readouts and logs.
- Dark only. No sound effects.
- Readability comes before decoration. Keep animation minimal and respect `prefers-reduced-motion`.

### Screen

```
+-------------------------------------------------------------+
| DRYDOCK              engine status    running 7 / total 12  |
+-------------------------------------------------------------+
| search / filter                                             |
| PROJECT shop                                                |
|  name   state   health  image   ports   cpu  mem   actions  |
| PROJECT blog                                                |
|  ...                                                        |
| STANDALONE                                                  |
|  ...                                                        |
+-------------------------------------------------------------+
| drawer: [Logs] [Job output]                                 |
+-------------------------------------------------------------+
```

- Likely components: Card, Table, Button, Status Plate, Stat Tile, Dialog, Toast, Tooltip, Meter.
- State is shown by text as well as color.
- Buttons that do not apply are disabled with a tooltip explaining why.
- While a job or action runs, disable conflicting buttons on that project.
- Stop, Restart, Rebuild and Update ask for confirmation. Job confirmations show the exact commands and warnings.
- Logs: start with the last 500 lines, follow mode, pause, clear view, capped buffer (about 5,000 lines). Render as plain text, never as HTML.

## 7. Errors and performance

- Show the real error from Docker, Compose or Git, plus a short plain explanation.
- Handle: engine not running, permission denied on the socket, Compose v2 missing, missing project files, job cancelled, engine restarting while the app is open.
- Refresh on Docker events, with a slow poll as a fallback.
- Collect stats only for running containers that are visible, about every 2 seconds.
- Batch log and job output events so the UI stays responsive.

## 8. Security

- The app has full control of Docker, which is close to administrator access. It opens no network ports.
- Do not give the frontend Tauri shell or filesystem permissions. It can only call the commands in section 4.
- The backend looks up paths from container labels itself. The UI sends only project, service and container identifiers, which are validated against the current list.
- Labels can be set by anyone who creates a container. The confirmation dialog must show the project directory and config files before a job runs.
- Set a strict Content Security Policy.
- Do not store or log secrets.

## 9. Testing

**Fixture** (`fixtures/demo-stack/`), project name `drydock-demo`:

- `web`: built from a small local Dockerfile that prints a version string
- `cache`: a pinned public image
- `worker`: depends on `cache`, logs every second
- `broken`: a second Compose file with a Dockerfile that fails to build

**Automated**
- Unit tests for label parsing, command construction for every job kind and state, and path validation
- Integration tests against the fixture, skipped clearly when Docker is unavailable
- `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, TypeScript type check, frontend build

**Manual acceptance**
- [ ] Containers appear and update when changed from a terminal
- [ ] Start, Stop, Restart work
- [ ] Editing the `web` version string and pressing Rebuild shows the new version
- [ ] Rebuilding `web` does not recreate `cache` or `worker`
- [ ] A stopped service is still stopped after Rebuild or Update
- [ ] A failing build leaves the old container running and shows the error
- [ ] Cancel stops a long build
- [ ] Standalone containers cannot be rebuilt or updated
- [ ] Stopping Docker shows a clear message, and the app recovers when it returns
- [ ] Modern theme applies everywhere, including dialogs and toasts
- [ ] The app works offline, apart from pulls and Git

## 10. Milestones

1. **Skeleton:** Tauri app, EVA-UI installed, Modern theme shell, environment check
2. **Read:** container list, grouping, live refresh, stats
3. **Control:** start, stop, restart, logs
4. **Jobs:** discovery, preview, rebuild, update, output, cancel, locking
5. **Finish:** errors, tests, README, release build, CI

## 11. Platforms and repository

- Target the owner's OS first. Detect it at the start. Keep the code portable to Windows, macOS and Linux.
- On Windows, projects started from inside WSL have Linux paths in their labels. Detect this and disable jobs with an explanation rather than guessing a path.
- Repository contains: `README.md` (prerequisites, dev and build commands, what the app can do to your containers), `PLAN.md`, `.gitignore`, a license chosen by the owner, and a CI workflow running the checks in section 9.

## Definition of done

All five milestones complete, automated checks pass, the manual checklist passes on the owner's OS, and a release build launches on that machine.
