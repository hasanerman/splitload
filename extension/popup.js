const msg = (key) => chrome.i18n.getMessage(key);

document.querySelectorAll("[data-i18n]").forEach((el) => {
  el.textContent = msg(el.dataset.i18n);
});

const box = document.getElementById("capture");
chrome.storage.local.get({ capture: true }).then((s) => {
  box.checked = s.capture;
});
box.addEventListener("change", () => chrome.storage.local.set({ capture: box.checked }));

const status = document.getElementById("status");
function show(state, text) {
  status.dataset.state = state;
  status.querySelector("span").textContent = text;
}

chrome.runtime
  .sendNativeMessage("app.splitload.host", { type: "ping" })
  .then((reply) => {
    if (reply && reply.ok) show("ok", msg("statusOk"));
    else show("idle", msg("statusClosed"));
  })
  .catch(() => show("bad", msg("statusMissing")));
