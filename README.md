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
| macOS | `.dmg`, Apple silicon (`aarch64`) or Intel (`x64`) | Not notarized, so the first launch is blocked. Open **System Settings › Privacy & Security** and choose **Open Anyway**. |
| Linux | `.AppImage` or `.deb` | Both update themselves. Updating the `.deb` asks for your password. |

## Updates

A release build asks GitHub once at startup whether there is a newer version, and
again when you choose **Check for updates**. Nothing is installed until you
confirm, and not while a job or container action is running. Downloads are
checked against the project's updater key. That key is not OS code signing.

## Releasing

One time: create an updater key with
`pnpm tauri signer generate -w ~/.tauri/drydock.key`, add the Actions secrets
`TAURI_SIGNING_PRIVATE_KEY` (the content of that file) and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and put the public key in
`src-tauri/tauri.conf.json`. Back up the key and password: **without them,
installed copies can never be updated again.**

For each release:

1. `node scripts/version.mjs 0.2.0`, commit, and push.
2. `git tag -a v0.2.0 -m "What changed"`, then `git push origin v0.2.0`. The tag
   message becomes the release notes shown in the app.
3. When the Release workflow has passed, review the draft release on GitHub and
   publish it. Installed copies see it only once it is published and not marked
   as a pre-release.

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
GitHub, to check for and download [updates](#updates); Docker and Git use the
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
- No OS code signing or notarization.

## License

[MIT](LICENSE). The code and fonts it includes keep their own licenses; see
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
