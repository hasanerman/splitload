# roadmap

## engine design rules

1. never slower than a single connection. start with 2 connections, add more only while measured speed grows, drop back on 429/503, refused connections or timeouts.
2. never trust the disk state more than the journal. snapshot segments, fsync data, then write the journal atomically.
3. never write a corrupted file silently. every range request carries `If-Range`; a 200 instead of 206 aborts as "remote file changed".
4. never ask the server for compressed bytes (`Accept-Encoding: identity`), byte offsets must match the file.
5. be polite. per-host limits are learned, not guessed. getting the user's ip banned is a bug.

## done

- probe with `Range: bytes=0-0` instead of HEAD
- dynamic segmentation with work stealing (largest remaining segment is split)
- adaptive connection count (`ramp.rs`)
- crash-safe resume (tested with hard kill)
- fallback for servers without range support or without content-length
- retry with exponential backoff + jitter, honours `Retry-After`
- global speed limit
- sha256 verification
- windows-safe file names, reserved names, unique `name (1).ext`
- local test server with per-connection throttling and connection limits

## next: engine

- [ ] remember per-host connection limit across downloads
- [ ] queue + scheduler (max parallel downloads, per-host fairness)
- [ ] mirror / multi-source: same file from several urls, segments spread across mirrors
- [ ] refresh expired links: when a signed url dies, ask the browser extension for a fresh one and keep the bytes
- [ ] cookies, referer and auth headers forwarded from the browser
- [ ] proxy / socks5 per download
- [ ] disk-space check before preallocation
- [ ] hls / dash (m3u8, mpd) segment downloader + mux
- [ ] torrent / magnet (later, maybe via librqbit)
- [ ] md5 / sha1 / sha512, auto-detect `.sha256` files next to the url
- [ ] post-download actions: open, extract, move by category, run antivirus scan

## next: app (tauri)

- [x] tauri v2 shell, engine runs in the rust side, ui gets progress events
- [x] segment map visual (each connection as a live bar)
- [x] queue with 3 parallel downloads, persisted across restarts
- [x] paste or drop a link anywhere to add it
- [x] dark / light follows the system
- [ ] clipboard watcher, drag & drop links, batch paste
- [ ] categories by type, smart folders
- [x] notifications on done / failed
- [x] speed chart with minute grid, average line and hover readout
- [x] download table: size, progress, speed, elapsed time, time left from average speed, total time when done
- [x] default folder `Downloads/Splitload`
- [x] single instance (a second launch focuses the open window)
- [ ] keep speed history across restarts
- [x] sort finished files into folders by type (optional)
- [x] tray icon, close to tray so downloads keep going
- [x] ship splitload-host inside the installer (tauri sidecar via `tauri.release.conf.json`)
- [ ] code signing for the windows installer (smartscreen warns on unsigned apps)
- [ ] auto update via github releases
- [x] settings: folder, parallel downloads, connections, global live speed limit, theme
- [ ] schedule (start at night, shutdown when done)
- [ ] keyboard first, accessible
- [ ] auto update via github releases

## next: browser extension

- [x] manifest v3 extension for chrome and edge
- [x] native messaging host (no local http port to attack), starts the app when closed
- [x] capture downloads with cookies, referrer and user agent; right click "download with splitload"
- [x] in-app setup card: detects chrome / edge / brave, opens the extensions page and the extension folder, waits for the first ping
- [ ] publish to chrome web store + edge add-ons, then register external extension keys (`Software\Google\Chrome\Extensions\<id>` with the store update url) so browsers offer the extension on their own. chrome blocks silent installs of extensions that are not from the store, so this is the only real "auto install" path
- [x] store packages for chrome, edge and firefox, listing texts, privacy policy, screenshots
- [x] firefox build (background scripts, gecko id, allowed_extensions host manifest)
- [ ] publish, then fill `CHROME_STORE_ID` / `EDGE_STORE_ID`
- [ ] post / form downloads (the browser re-requests them, we can not replay the body yet)
- [ ] media sniffer for page videos

## idm gaps we fix

| idm | splitload |
|---|---|
| windows only, closed source, paid, license nags | open source, windows / mac / linux |
| fixed connection count, can get you rate limited | adaptive connection count |
| no checksum verification | sha256 built in, auto-detect later |
| expired links usually mean starting over | link refresh keeps downloaded bytes |
| dated win32 ui | modern ui, live segment map |
| browser integration via dll injection style hooks | standard manifest v3 + native messaging |
| no real cli / api | engine is a library, cli included, local api later |
| no torrent, weak hls | planned |
| resume metadata can break on crash | journal with fsync ordering, tested by hard kill |

## risks

- **429 / ip bans:** mitigated by ramp, needs per-host memory
- **http/2:** many connections to one host may be multiplexed into one tcp connection, so no speed gain. if a host speaks h2, force separate http/1.1 connections or accept the limit
- **antivirus scanning the .splitload-part file:** can lock it and break rename, so retry rename with backoff
- **network drives / fat32:** no sparse files, 4 gb limit on fat32, check before preallocating
- **sleep / hibernate:** connections die silently, read timeout + resume covers it
- **signed urls bound to ip or cookie:** must forward the browser's cookies, user agent and referer exactly
- **disk full mid-download:** preallocation catches it at start; check free space first

## similar projects

| project | stack | notes |
|---|---|---|
| aria2 | c++ | cli engine, http / ftp / bittorrent / metalink, the reference |
| free download manager | c++ / qt | mature, closed source |
| motrix | electron + aria2 | nice ui, heavy, slowed down |
| gopeed | go + flutter | cross platform, http + bt, extension api |
| ab download manager | kotlin compose | open source idm-like, active |
| xtreme download manager (xdm) | java / c# | open source idm clone, video capture |
| jdownloader 2 | java | file hosters, captcha, link grabber |
| persepolis | python + aria2 | aria2 gui |
| uget | c / gtk | linux classic |
| neat download manager | native | light, free, closed source |
| axel, pget, surge | c / go | small multi-connection cli tools |
