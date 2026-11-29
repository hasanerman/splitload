# store listing

everything the chrome web store, edge add-ons and firefox add-ons forms ask for.

## packages

```
node scripts/package-extension.mjs
```

| store | file |
|---|---|
| chrome web store | `dist/store/splitload-chrome-<version>.zip` |
| microsoft edge add-ons | same chrome zip |
| firefox add-ons (amo) | `dist/store/splitload-firefox-<version>.zip` |

the script removes the `key` field (stores assign their own id). after the first publish, put the store ids into `CHROME_STORE_ID` and `EDGE_STORE_ID` in `apps/desktop/src-tauri/src/browser.rs`. the app then allows those ids in the native host manifest and registers the store update url, so chrome and edge offer the extension to the user on their own.

## name

- en: Splitload download manager
- tr: Splitload indirme yöneticisi

## short description (max 132)

- en: Sends your downloads to the Splitload desktop app for faster, resumable downloads.
- tr: İndirmeleri daha hızlı ve devam ettirilebilir olsun diye Splitload masaüstü uygulamasına gönderir.

## long description

### en

Splitload splits every download into parts and fetches them over several connections at once, so large files finish much faster than in the browser.

This extension connects your browser to the Splitload desktop app:

- takes over browser downloads larger than 1 MB and hands them to Splitload
- right click any link, image, video or audio and pick "Download with Splitload"
- keeps your login: cookies for the file being downloaded are passed along, so downloads behind a sign-in keep working
- one switch to turn the takeover off

The Splitload app (Windows, macOS, Linux) is required. It adapts the number of connections to each server, resumes after crashes and network drops, verifies files with SHA-256 and shows a live speed chart.

No account, no tracking, no data leaves your computer.

### tr

Splitload her indirmeyi parçalara bölüp aynı anda birden fazla bağlantıyla indirir; büyük dosyalar tarayıcıya göre çok daha hızlı biter.

Bu eklenti tarayıcını Splitload masaüstü uygulamasına bağlar:

- 1 MB üstündeki tarayıcı indirmelerini devralıp Splitload'a verir
- herhangi bir link, görsel, video ya da sese sağ tıklayıp "Splitload ile indir" diyebilirsin
- girişin korunur: indirilen dosyanın cookie bilgisi aktarılır, giriş isteyen indirmeler çalışır
- tek düğmeyle devralmayı kapatabilirsin

Splitload uygulaması (Windows, macOS, Linux) gerekir. Bağlantı sayısını sunucuya göre ayarlar, çökme ve kopmalardan sonra kaldığı yerden devam eder, dosyaları SHA-256 ile doğrular ve canlı hız grafiği gösterir.

Hesap yok, takip yok, hiçbir veri bilgisayarından çıkmaz.

## category

productivity (chrome: "Tools" or "Workflow & Planning", edge: "Productivity", amo: "Download Management")

## single purpose (chrome)

Send browser downloads to the Splitload desktop download manager.

## permission justifications (chrome)

| permission | why |
|---|---|
| downloads | see when a download starts, cancel it in the browser and hand it to the desktop app |
| nativeMessaging | the only channel to the Splitload app installed on the same computer |
| cookies | read cookies for the one file being downloaded, so downloads that need a login keep working |
| host permissions (all urls) | required by the cookies api to read cookies for any download address; no page content is read |
| contextMenus | adds "Download with Splitload" to the right click menu |
| storage | remembers whether the takeover is on or off |

remote code: no. all code is in the package.

## data usage disclosures (chrome)

- collects: authentication information (cookies of the download address), web history (download address and referrer only)
- used only for the extension's single purpose, sent only to the local desktop app
- not sold, not used for anything else, not used for credit or lending

## privacy policy url

the stores need a public url. the repository is private, so publish `PRIVACY.md` one of these ways:

- make a public gist with its contents, or
- enable github pages for a small public repo with only `PRIVACY.md`

## images

| asset | size | file |
|---|---|---|
| store icon | 128 x 128 | `extension/icons/128.png` |
| screenshots | 1280 x 800 | `docs/store/screenshot-*.png` |
| small promo tile | 440 x 280 | `docs/store/promo-small.png` |
| marquee | 1400 x 560 | `docs/store/promo-marquee.png` |

regenerate with `node scripts/store-images.mjs` (needs chrome installed and `npm run dev` running in `apps/desktop`).
