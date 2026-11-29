# splitload

fast, resumable, multi-connection download manager. rust engine, tauri desktop app (in progress).

## layout

```
crates/
  engine/   download engine library (no ui, no global state)
    src/
      task.rs     public api: Engine, Job, Options, Handle, Progress + supervisor
      worker.rs   one http connection: range request, stream, positional write
      plan.rs     segment map, claiming and work stealing
      ramp.rs     adaptive connection count (slow start, back off on 429)
      probe.rs    first request: size, range support, validator, file name
      journal.rs  crash-safe resume state (<file>.splitload-part.json)
      storage.rs  preallocated file, positional writes, fsync
      limiter.rs  global speed limit (token bucket)
      naming.rs   content-disposition, windows-safe file names
    tests/        integration tests against a local throttled http server
  cli/      `splitload` command line, used to exercise the engine
  bridge/   local pipe protocol between the app and the native host
  host/     native messaging host, started by the browser, forwards to the app
extension/  chrome / edge extension (manifest v3)
apps/
  desktop/        tauri v2 app
    src/          react ui (hero flow view, segment lanes, queue list, add dialog)
    src/mock.ts   simulated engine, used when the ui runs in a plain browser
    src-tauri/    rust side: download queue, persistence, ipc commands
docs/
  ROADMAP.md
```

## try it

```
cargo run --release -p splitload-cli -- <url> -d ./downloads -n 8
cargo run --release -p splitload-cli -- <url> --limit 2M --sha256 <hex>
```

ctrl+c pauses. running the same command again resumes.

## desktop app

```
cd apps/desktop
npm install
npm run tauri dev
```

`npm run dev` alone opens the ui in a browser with simulated downloads.

## browser extension

```
browser extension -> splitload-host (native messaging, stdio) -> named pipe -> splitload app
```

1. build once: `cargo build -p splitload-host -p splitload-desktop` (host must sit next to the app binary)
2. start the app once, it registers `app.splitload.host` for chrome, edge, chromium and brave
3. open `chrome://extensions`, turn on developer mode, load unpacked, pick `extension/`

the extension id is fixed by the key in `extension/manifest.json`. there is no open local port; the pipe only takes local clients of the same user. if the app is closed the host starts it.

## release

```
cd apps/desktop
npm run release
```

builds the native host, copies it in as a tauri sidecar, packages the extension and builds the installer. the first run lets tauri fetch its installer tools.

## store

- `npm run package:extension` writes `dist/store/splitload-chrome-<v>.zip` (chrome, edge) and `splitload-firefox-<v>.zip`
- `npm run store:images` renders screenshots and promo tiles into `docs/store/` (needs `npm run dev` running)
- listing texts, permission notes and steps: `docs/store/LISTING.md`
- privacy policy: `PRIVACY.md`

## test

```
cargo test --release
```
