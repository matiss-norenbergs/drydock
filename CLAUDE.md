# Drydock: agent guide

Desktop app for controlling local Docker containers and rebuilding or updating single Compose services. Tauri 2: all logic in Rust (`src-tauri/`), a thin React + TypeScript UI (`src/`) using EVA-UI in its Modern theme.

## Read first (only what the task needs)

- `README.md`: what the app does, what it does to containers, installing and releasing. **Source of truth for behavior.**
- `PLAN.md`: the original version 1 design and security rules. It is history: where it differs from `README.md` or the code, they win.
- `fixtures/demo-stack/README.md`: the only containers you may experiment on.

## Layout

- `src-tauri/src/`: `commands.rs` (Tauri commands, kept thin), `docker.rs` (Engine API), `compose.rs`, `git.rs`, `jobs.rs` (locking, cancel), `process.rs`, `update.rs`, `model.rs` (types shared with the UI), `error.rs`.
- `src/`: `api.ts` (the only place that calls `invoke` or `listen`), `features/<area>/`, `components/` (shared), `components/evangelion/` (third-party EVA-UI).

## Verify before saying it is done

Run all of these. They must pass:

```
node scripts/version.mjs check
pnpm install --frozen-lockfile
pnpm build
cargo fmt --check                              # in src-tauri/
cargo clippy --all-targets -- -D warnings      # in src-tauri/
cargo test -- --nocapture                      # in src-tauri/
```

- Docker tests print `SKIPPED` without a Linux engine. Say whether they ran or skipped. A skip is not a pass.
- `pnpm build` does not show that a UI change works. Look at it in `pnpm tauri dev` if you can, and say so if you could not.
- New Rust behavior needs a test. Do not delete or weaken a test to get green.
- On the owner's Windows machine, Application Control may block freshly built binaries. Report it and rely on CI.

## Never

- Experiment on containers, images or volumes outside the fixture project (`dockerdesk-demo`).
- Remove containers, images, volumes or networks from the app, unless the task explicitly asks for it.
- Build shell strings. Pass process arguments as a list.
- Give the frontend Tauri shell, filesystem or updater permissions, or loosen the Content Security Policy.
- Send paths from the UI to the backend. It sends identifiers; Rust validates them and looks paths up.
- Log or return the output of `docker compose config`. It contains resolved secrets.
- Make network requests of the app's own, other than the update check the user starts.
- Run the Release workflow, push tags, publish releases or change version numbers.
- Read, change or regenerate signing keys or secrets, or change the updater public key or app identifier.

## Behavior that must stay true

- Only local Docker endpoints are accepted.
- One operation per project at a time, and none while an app update installs.
- Stop, Restart, Rebuild and Update ask for confirmation. Jobs show the exact commands first.
- Actions target one service (`--no-deps`). A stopped service stays stopped. A failed build or pull leaves the running container alone.
- Container IDs change on rebuild. Anything saved about a container is keyed by Compose project and service, or by name.

## UI conventions

- Reuse what exists: `components/ui`, `ConfirmDialog`, `useToast`, the row menu. Do not add a UI library without asking.
- Colors come from `--eu-*` variables. Never hard-code them. Dialogs and menus render inside the themed shell.
- Icons are from `lucide-react`. An icon-only button has a tooltip and an accessible label.
- A disabled control says why. State is shown with text, not only color.
- Everything works with the keyboard.
- Saved UI preferences go in `localStorage`, and missing, corrupt or unwritable storage must not break the app.
- Leave `components/evangelion/` as installed unless the task requires a change, and say why.

## Process

- **Ask before** adding a dependency, widening permissions, or doing something this file rules out. If the request is ambiguous and a wrong guess would be costly, ask.
- Stay inside the task. Mention other problems you notice instead of fixing them.
- **Branches:** `DDMMYY-short-slug`, for example `010127-favorites`, cut from an up-to-date `main`. Never commit to `main`. This applies even if the session assigns a `claude/...` branch: create the `DDMMYY-slug` branch instead. Open a pull request only when asked.
- **Commits:** short subject, bulleted body, wrapped at about 72 columns.
- **Docs are part of the change.** When behavior changes, update `README.md` and add a line to `CHANGELOG.md` (newest first; create it if missing). Not needed for purely visual fixes or refactors.
- Finish with: what changed, what you ran and its result, what you could not verify, and anything the owner has to do.
