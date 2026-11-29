const HOST = "app.splitload.host";
const MIN_BYTES = 1024 * 1024;
let capture = true;

chrome.storage.local.get({ capture: true }).then((s) => {
  capture = s.capture;
});

chrome.storage.onChanged.addListener((changes) => {
  if (changes.capture) capture = changes.capture.newValue;
});

function hello() {
  chrome.runtime.sendNativeMessage(HOST, { type: "ping" }).catch(() => {});
}

chrome.runtime.onStartup.addListener(hello);
chrome.runtime.onInstalled.addListener(hello);

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({
    id: "splitload-download",
    title: chrome.i18n.getMessage("menuDownload"),
    contexts: ["link", "video", "audio", "image"],
  });
});

async function cookieHeader(url) {
  try {
    const list = await chrome.cookies.getAll({ url: url });
    const pairs = list.map((c) => c.name + "=" + c.value);
    return pairs.length ? pairs.join("; ") : undefined;
  } catch (e) {
    return undefined;
  }
}

function flash(ok) {
  chrome.action.setBadgeBackgroundColor({ color: ok ? "#43d6c8" : "#e5675f" });
  chrome.action.setBadgeText({ text: ok ? "+1" : "!" });
  setTimeout(() => chrome.action.setBadgeText({ text: "" }), 2500);
}

async function handOff(url, referrer) {
  const reply = await chrome.runtime.sendNativeMessage(HOST, {
    type: "add",
    urls: [url],
    referrer: referrer || undefined,
    cookies: await cookieHeader(url),
    userAgent: navigator.userAgent,
  });
  if (!reply || !reply.ok) throw new Error((reply && reply.error) || "no reply");
}

function takeable(item) {
  const url = item.finalUrl || item.url || "";
  if (!capture || item.state !== "in_progress") return false;
  if (!/^https?:/i.test(url)) return false;
  if (item.byExtensionId === chrome.runtime.id) return false;
  if (item.totalBytes > 0 && item.totalBytes < MIN_BYTES) return false;
  return true;
}

chrome.downloads.onCreated.addListener(async (item) => {
  if (!takeable(item)) return;
  const url = item.finalUrl || item.url;
  try {
    await chrome.downloads.cancel(item.id);
    await chrome.downloads.erase({ id: item.id });
  } catch (e) {}
  try {
    await handOff(url, item.referrer);
    flash(true);
  } catch (e) {
    flash(false);
    chrome.downloads.download({ url: url });
  }
});

chrome.contextMenus.onClicked.addListener(async (info) => {
  const url = info.linkUrl || info.srcUrl;
  if (!url || !/^https?:/i.test(url)) return;
  try {
    await handOff(url, info.pageUrl);
    flash(true);
  } catch (e) {
    flash(false);
  }
});
