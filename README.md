<div align="center">

<img src="site/media/logo.svg" width="88" alt="Splitload logo" />

# Splitload

**Split it. Load it faster.**

A free, open-source download manager for Windows, macOS and Linux.<br />
It opens several connections per file, adapts to every server, and never loses a byte when your PC crashes.

[![Latest release](https://img.shields.io/github/v/release/hasanerman/splitload?style=flat-square&color=22c55e&label=release)](https://github.com/hasanerman/splitload/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/hasanerman/splitload/total?style=flat-square&color=7fa9d6)](https://github.com/hasanerman/splitload/releases)
[![License: GPL v3](https://img.shields.io/badge/license-GPL--3.0-e8b928?style=flat-square)](LICENSE)
![Platforms](https://img.shields.io/badge/platform-windows%20%7C%20macos%20%7C%20linux-8d92a0?style=flat-square)
![Built with Rust and Tauri](https://img.shields.io/badge/built%20with-rust%20%2B%20tauri-e5483b?style=flat-square)

[**Download**](#download) · [**Website**](https://hasanerman.github.io/splitload/) · [**Browser extension**](#connect-your-browser) · [**Known issues**](#known-issues)

<br />

<img src="site/media/demo.gif" width="760" alt="Splitload downloading a file over eight connections" />

</div>

<br />

## Why Splitload

Your browser downloads a file over **one** connection. Many servers cap each connection, so a 5 GB file crawls even on a fast line. Splitload asks the server for the file in pieces, fetches them side by side and stitches them back together on disk.

| | Browser | Classic download managers | **Splitload** |
|---|:---:|:---:|:---:|
| Connections per file | 1 | fixed number | **adapts to the server** |
| Finished parts help slower ones | — | rarely | **yes, work stealing** |
| Survives a crash or power cut | partly | partly | **yes, journaled resume** |
| Backs off when a server says "too many" | — | no | **yes** |
| Shows how much time you saved | — | no | **yes** |
| Price | free | often paid | **free, GPL-3.0** |
| Tracking, ads, account | — | sometimes | **none** |

## Features

<table>
<tr>
<td width="50%" valign="top">

**Live view of every connection**<br />
Each lane is one connection. You see which parts are done, which are in flight, and how many connections the server allows right now.

</td>
<td width="50%" valign="top">

**Adaptive connection count**<br />
Splitload starts small and adds connections while speed keeps rising. If the server answers *429 Too Many Requests*, it backs off instead of getting you blocked.

</td>
</tr>
<tr>
<td valign="top">

**Crash-safe resume**<br />
Progress is written to a small journal every second (write, fsync, atomic rename). Pull the plug, start again, it picks up where it stopped.

</td>
<td valign="top">

**One click from the browser**<br />
The extension hands downloads to the app together with the cookies they need, so files behind a login keep working.

</td>
</tr>
<tr>
<td valign="top">

**Schedule and speed limit**<br />
Start new downloads only at night, cap the total speed live, choose how many files run at once.

</td>
<td valign="top">

**Signed automatic updates**<br />
The app checks GitHub Releases, verifies the update signature and installs it with one click.

</td>
</tr>
</table>

<div align="center">

<img src="site/media/history.png" width="49%" alt="History page with time saved" />
<img src="site/media/settings.png" width="49%" alt="Settings page with update notes" />

<sub>Left: finished downloads and the time Splitload saved compared to a single connection. Right: settings and release notes.</sub>

<br /><br />

<img src="site/media/main-light.png" width="70%" alt="Splitload in light theme" />

<sub>Light theme follows your system, or pick it yourself. The app speaks English, Turkish and Russian.</sub>

</div>

## Download

Grab the file for your system from the [latest release](https://github.com/hasanerman/splitload/releases/latest).

| System | File | Notes |
|---|---|---|
| **Windows 10 / 11** | `Splitload_x.y.z_x64-setup.exe` | Installs for your user only, no admin rights needed |
| **macOS, Apple Silicon** (M1 and newer) | `Splitload_x.y.z_aarch64.dmg` | macOS 11 or newer |
| **macOS, Intel** | `Splitload_x.y.z_x64.dmg` | macOS 11 or newer |
| **Linux** (Ubuntu, Debian, Mint…) | `Splitload_x.y.z_amd64.deb` | `sudo apt install ./Splitload_*.deb` |
| **Linux** (any distro) | `Splitload_x.y.z_amd64.AppImage` | `chmod +x` it, then run |

> [!IMPORTANT]
> **Splitload is not code-signed.** This is a free hobby project: there is **no paid Windows code-signing certificate** and **no Apple Developer account** behind it. Your system will warn you the first time. The source is right here and every release is built by [GitHub Actions](.github/workflows/release.yml) in the open. Here is how to get past the warning:

<details>
<summary><b>Windows: "Windows protected your PC"</b></summary>

<br />

SmartScreen shows this for programs it has not seen many times yet.

1. Click **More info**.
2. Click **Run anyway**.

The warning fades on its own as more people install the same release.

</details>

<details>
<summary><b>macOS: "Splitload cannot be opened" or "is damaged"</b></summary>

<br />

Apps that are not notarized by Apple are blocked on first launch.

1. Drag **Splitload** into **Applications**.
2. Right-click it, choose **Open**, then **Open** again.

If macOS still says the app is damaged, remove the download quarantine flag once:

```bash
xattr -cr /Applications/Splitload.app
```

</details>

<details>
<summary><b>Linux: AppImage does not start</b></summary>

<br />

```bash
chmod +x Splitload_*.AppImage
./Splitload_*.AppImage
```

On Ubuntu 22.04 and newer, AppImages need FUSE 2: `sudo apt install libfuse2`. The `.deb` package does not need it.

</details>

## Connect your browser

The extension sends downloads from Chrome, Edge, Brave or Firefox to Splitload. It is **not in the browser stores yet**, so you add it by hand once. Splitload walks you through it: open the app and pick your browser on the **Connect your browser** card.

<div align="center">
<img src="site/media/connect-card.png" width="80%" alt="Connect your browser card in Splitload" />
</div>

Splitload opens the browser's extensions page and shows the `extension` folder in your file manager. Then:

<table>
<tr>
<td width="50%"><img src="site/media/ext-step1.png" alt="Turn on developer mode" /></td>
<td width="50%"><img src="site/media/ext-step2.png" alt="Click Load unpacked" /></td>
</tr>
<tr>
<td align="center"><sub><b>1.</b> Turn on <b>Developer mode</b> in the top right</sub></td>
<td align="center"><sub><b>2.</b> Click <b>Load unpacked</b></sub></td>
</tr>
<tr>
<td><img src="site/media/ext-step3.png" alt="Pick the extension folder" /></td>
<td><img src="site/media/ext-step4.png" alt="Splitload extension installed" /></td>
</tr>
<tr>
<td align="center"><sub><b>3.</b> Pick the <code>extension</code> folder Splitload showed you</sub></td>
<td align="center"><sub><b>4.</b> Done. The card in Splitload turns into <b>Browser connected</b></sub></td>
</tr>
</table>

<sub>The step images are drawn illustrations; your browser's wording and colors may differ slightly.</sub>

| Browser | Extensions page | Where the folder is |
|---|---|---|
| Chrome | `chrome://extensions` | Splitload's *Copy path* button puts it on your clipboard |
| Edge | `edge://extensions` (developer mode is bottom left) | same |
| Brave | `brave://extensions` | same |
| Firefox | `about:debugging#/runtime/this-firefox` → *Load Temporary Add-on* | Unzip `splitload-firefox-x.y.z.zip` from the release and pick its `manifest.json`. Firefox removes temporary add-ons on restart until the extension is on addons.mozilla.org |

## Known issues

| Problem | What to do |
|---|---|
| Windows SmartScreen or macOS Gatekeeper blocks the app | Expected, see [Download](#download). No signing certificate yet. |
| **"Developer mode extensions"** warning in Chrome on every start | Chrome shows this for any extension added by hand. Click *Keep*. It goes away once the extension is in the Chrome Web Store. |
| The extensions page did not open when you clicked *Connect* | Some browsers refuse to open their settings pages from outside. Type the address from the table above into the address bar. |
| Browser downloads still go to the browser | Check that the extension is enabled and that **Settings → Browser → Take downloads from the browser** is on. The card in Settings tells you if the link is broken. |
| A download is stuck on one connection | The server does not support ranged downloads (or hides the file size). Splitload falls back to a single connection; nothing to fix on your side. |
| Speed drops and the note says the server is limiting | The server answered *429* or slowed down. Splitload reduced connections on purpose to avoid a ban. |
| A link from a site with a login fails with *403* | The link expired. Start the download again from the browser so the extension passes fresh cookies. |
| Firefox forgets the extension after a restart | Temporary add-ons are removed by Firefox. A signed version on addons.mozilla.org is planned. |
| Antivirus flags the installer | Unsigned new programs sometimes trigger heuristics. Every release is built from this source by GitHub Actions; you can check the workflow logs. Please report false positives to your antivirus vendor. |
| Linux tray icon is missing | Your desktop needs AppIndicator support (on GNOME: the *AppIndicator* extension). |

Something else? [Open an issue](https://github.com/hasanerman/splitload/issues/new) with your OS, Splitload version and the download link if you can share it.

## How it works

```mermaid
flowchart LR
    B[Browser + extension] -- native messaging --> H[splitload-host]
    H -- local pipe / socket --> A[Splitload app]
    A --> E[Download engine]
    E -- range request 1 --> S[(Server)]
    E -- range request 2 --> S
    E -- range request n --> S
    E -- positional writes --> F[file.splitload-part]
    E -- every second --> J[resume journal]
```

1. **Probe.** The first request learns the size, whether ranges work, and the real file name.
2. **Split.** The file is cut into segments, one per connection.
3. **Ramp.** Connections are added while the speed keeps going up, removed when the server pushes back.
4. **Steal.** When a connection finishes its part, it takes over the back half of the slowest remaining one.
5. **Journal.** Progress is saved every second with write, fsync and atomic rename, so a crash never corrupts it.
6. **Finish.** The part file is renamed to the real name, optionally checked against a SHA-256.

There is no open network port. The app and the browser helper talk over a named pipe (Windows) or a Unix socket that only your user can open.

## Build from source

You need [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 22+ and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system.

```bash
git clone https://github.com/hasanerman/splitload.git
cd splitload/apps/desktop
npm install
npm run tauri dev      # run the app
npm run dev            # ui only, in a browser, with simulated downloads
npm run release        # build the installer for this machine
```

Engine only, from the command line:

```bash
cargo run --release -p splitload-cli -- <url> -d ./downloads -n 8
cargo test --release
```

<details>
<summary><b>Project layout</b></summary>

```
crates/
  engine/   download engine (segments, ramp, work stealing, journal, limiter)
  cli/      command line front end for the engine
  bridge/   local pipe protocol between the app and the browser helper
  host/     native messaging host, started by the browser
extension/  Chrome, Edge, Brave and Firefox extension (Manifest V3)
apps/desktop/
  src/        React UI
  src-tauri/  Rust side: queue, settings, tray, updater, browser link
site/       website served by GitHub Pages
scripts/    release, packaging and CI helpers
```

</details>

## Privacy

Splitload has no server, no account, no analytics and no ads. The extension only reads what a download needs (its address, referrer, cookies for that address and your user agent) and passes it to the app on the same computer. Details in [PRIVACY.md](PRIVACY.md).

## License

Splitload is free software, released under the [GNU General Public License v3.0](LICENSE) or later. You can use, study, share and change it; if you share a changed version, share its source under the same license.
