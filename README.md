# akis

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
      journal.rs  crash-safe resume state (<file>.akis-part.json)
      storage.rs  preallocated file, positional writes, fsync
      limiter.rs  global speed limit (token bucket)
      naming.rs   content-disposition, windows-safe file names
    tests/        integration tests against a local throttled http server
  cli/      `akis` command line, used to exercise the engine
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
cargo run --release -p akis-cli -- <url> -d ./downloads -n 8
cargo run --release -p akis-cli -- <url> --limit 2M --sha256 <hex>
```

ctrl+c pauses. running the same command again resumes.

## desktop app

```
cd apps/desktop
npm install
npm run tauri dev
```

`npm run dev` alone opens the ui in a browser with simulated downloads.

## test

```
cargo test --release
```
