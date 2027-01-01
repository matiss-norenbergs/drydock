# Drydock

A desktop app for seeing and controlling the Docker containers on this computer,
including rebuilding and updating individual Compose services. Tauri 2, a Rust
backend, and EVA-UI components in the Modern theme.

## Prerequisites

Installers are on the
[releases page](https://github.com/matiss-norenbergs/drydock/releases); see
[Installing](#installing).

To use it:

- Docker (Docker Desktop or Docker Engine), running
- Docker Compose v2, for Rebuild and Update
- Git, only for the optional pull before an update
- On Windows, the WebView2 runtime (part of Windows 11)

To build it, additionally:

- Rust (stable, 1.92 or newer)
- Node.js 26 and pnpm 12
- The [Tauri system dependencies](https://tauri.app/start/prerequisites/) for your OS

If pnpm is not installed, put `npx pnpm@12.31.0` wherever the commands below say
`pnpm`.

## Commands

```sh
pnpm install                 # once
pnpm tauri dev               # run with live reload
pnpm tauri build --no-bundle # release program in src-tauri/target/release
pnpm tauri build             # release program plus installers
```

A full `pnpm tauri build` also signs the installers for the updater, so it needs
`TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` in the
environment. Without the key, use `--no-bundle`, or build installers that cannot
be published as updates:

```sh
pnpm tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

The same checks CI runs:

```sh
pnpm build                   # type check and frontend build (do this first)
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The integration tests build a private copy of `fixtures/demo-stack` under its own
project name and remove it afterwards. Without a Docker engine that runs Linux
containers they print `SKIPPED` and pass; use `cargo test -- --nocapture` to see
that.

To try the app by hand without touching your own containers, see
[fixtures/demo-stack](fixtures/demo-stack/README.md).

## Installing

| System | File | Notes |
| --- | --- | --- |
| Windows | `-setup.exe` | Installs for your user only. SmartScreen warns about an unknown publisher: choose **More info**, then **Run anyway**. |
| Linux | `.AppImage` or `.deb` | Both update themselves. Updating the `.deb` asks for your password. |

## Updates

A release build asks GitHub whether there is a newer version only when you choose
**Check for updates**, in the status bar or the **Help** menu; it does not check
at startup. Nothing is installed until
you confirm, and not while a job or container action is running. Downloads are
checked against the project's updater key. That key is not OS code signing.

## Releasing

One time: create an updater key with
`pnpm tauri signer generate -w ~/.tauri/drydock.key`, add the Actions secrets
`TAURI_SIGNING_PRIVATE_KEY` (the content of that file) and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and put the public key in
`src-tauri/tauri.conf.json`. Back up the key and password: **without them,
installed copies can never be updated again.**

For each release:

1. On GitHub, open **Actions › Release › Run workflow** and keep the branch on
   `main`.
2. Enter the version as `MAJOR.MINOR.PATCH`, without `v`. It must not be lower
   than the current one, and its tag must not exist yet. Release notes are
   optional; they are shown in the app and default to `Drydock v<version>`.
3. The workflow runs the CI checks, sets the version, and pushes the tag
   `v<version>`, with a version commit to `main` if the version changed. Then it
   builds the installers into a draft release.
4. When it has passed, review the draft release on GitHub and publish it.
   Installed copies see it only once it is published and not marked as a
   pre-release.
5. Run `git pull` to get the version commit and the tag.

If a job fails, use **Re-run failed jobs**; this also works after the tag has
been created. If `main` gets new commits before the tag is pushed, the push fails
and nothing changes: start a new run.

## The window

Drydock draws its own title bar in place of the system's. It holds the **View**
menu (open or close the Logs and Job output panel), the **Help** menu, the
container filter and the window buttons. Drag its empty space to move the window,
double-click it to maximize, and resize from the window's edges as usual. While
a dialog is open, the window buttons and dragging keep working and the menus and
the filter are inactive. On Windows 11, hovering Maximize does not show the snap
layout menu.

The window opens maximized the first time. After that it opens as you left it:
the same size, position and maximized state.

The status bar at the bottom shows the engine state, how many containers are
running, **Job output** once a job has run, the version and **Check for
updates**.

## Favorites

The star on a row moves it to a **Favorites** group at the top, which shows each
container's project name; press it again to move it back. Filtering and row
actions work there as they do everywhere else.

A favorite is a Compose service (all replicas of a scaled one), or the name of a
container started outside Compose, so it survives a rebuild. It stays saved
while the container is gone, for example between `docker compose down` and `up`.
Favorites are stored by the app on this computer.

## What the app can do to your containers

Control of Docker is close to administrator access to the computer.

| Button | Effect |
| --- | --- |
| Start, Stop, Restart | Any container. Stop and Restart ask first. Restart is in the row's ⋯ menu, as are the three below. |
| Rebuild | `up -d --build --no-deps <service>`, for services with a `build` section |
| Rebuild from scratch | `build --no-cache <service>`, then `up -d --no-deps <service>` |
| Update | `build --pull` or `pull`, then `up -d --no-deps <service>`; optionally `git pull --ff-only` first |

Rebuild and Update **replace containers**. Data written inside a container,
outside volumes and bind mounts, is lost. The confirmation shows the project
folder, the Compose files and the exact commands.

- A service that was stopped stays stopped.
- A failed build or pull leaves the running container as it was.
- A job applies to every replica of a scaled service. A service scaled by hand
  keeps its size.
- One operation runs per project at a time.
- Cancel kills the job. Cancelling while a container is being replaced can leave
  it stopped or missing; run the job again.

It never removes containers, images, volumes or networks on request, never edits
Compose files, and cannot rebuild or update containers started with `docker run`.

### Where it connects

`DOCKER_HOST` if set, otherwise the active Docker context. Only local endpoints
are accepted. The app opens no network ports. Its only requests of its own go to
GitHub, when you check for or install [updates](#updates); Docker and Git use the
network when they pull.

### Trust

Project folders and Compose file paths come from container labels, which anyone
who can create a container can set. To show which buttons apply, the app runs
`docker compose config` on each project it finds, and the Update dialog runs
`git status` in the project folder. Check the folder shown before confirming a
job.

## Limitations

- On Windows, projects started from inside WSL can be controlled but not rebuilt
  or updated, because their paths are Linux paths.
- Variables that came from the terminal that started a project are not available
  to the app.
- No OS code signing.
- No macOS build: installers are made for Windows and Linux only.

## License

[MIT](LICENSE). The code and fonts it includes keep their own licenses; see
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
