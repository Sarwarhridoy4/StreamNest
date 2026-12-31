// StreamNest Companion background worker/event page.
// Works with Chromium MV3 (service_worker) and Firefox MV3 (background.scripts).
const api = typeof browser !== "undefined" ? browser : chrome;

const DEFAULTS = {
  port: 17836,
  token: "",
  mode: "video",
  autostart: true,
};

async function getSettings() {
  try {
    return await api.storage.local.get(DEFAULTS);
  } catch (error) {
    return { ...DEFAULTS };
  }
}

function endpoint(path, port) {
  return `http://127.0.0.1:${port}${path}`;
}

async function callApp(path, options = {}) {
  const settings = await getSettings();
  const headers = { "Content-Type": "application/json", ...(options.headers || {}) };
  if (settings.token) headers["X-StreamNest-Token"] = settings.token;
  const response = await fetch(endpoint(path, settings.port), {
    method: options.method || "GET",
    headers,
    body: options.body,
  });
  const data = await response.json().catch(() => ({}));
  if (!response.ok || data.ok === false) {
    throw new Error(data.error || `StreamNest returned HTTP ${response.status}`);
  }
  return data;
}

async function sendUrl(url, overrides = {}) {
  const settings = await getSettings();
  const payload = {
    url,
    mode: overrides.mode || settings.mode || "video",
    autostart: overrides.autostart === undefined ? settings.autostart : overrides.autostart,
  };
  return callApp("/download", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

function notify(title, message) {
  try {
    api.notifications?.create({
      type: "basic",
      iconUrl: "icons/icon-48.png",
      title,
      message,
    });
  } catch (_) {
    // Notifications are optional and not declared as a required permission.
  }
}

function installMenus() {
  api.contextMenus.removeAll(() => {
    api.contextMenus.create({
      id: "streamnest-page",
      title: "Download this page with StreamNest",
      contexts: ["page"],
    });
    api.contextMenus.create({
      id: "streamnest-link",
      title: "Download this link with StreamNest",
      contexts: ["link"],
    });
  });
}

api.runtime.onInstalled.addListener(installMenus);
// Firefox event pages may start without an onInstalled event.
installMenus();

api.contextMenus?.onClicked.addListener(async (info) => {
  const url = info.linkUrl || info.pageUrl;
  if (!url || !/^https?:\/\//i.test(url)) return;
  try {
    await sendUrl(url);
    notify("StreamNest", "Link sent to StreamNest.");
  } catch (error) {
    notify("StreamNest", error.message || "Could not reach the StreamNest app.");
  }
});

// Popup/options pages ask the background page to do the fetch so one code path handles CORS.
api.runtime.onMessage.addListener((message, _sender, sendResponse) => {
  (async () => {
    if (message.type === "ping") return await callApp("/ping");
    if (message.type === "send") return await sendUrl(message.url, message);
    if (message.type === "settings") return await getSettings();
    throw new Error("Unknown message");
  })()
    .then((data) => sendResponse({ ok: true, data }))
    .catch((error) => sendResponse({ ok: false, error: error.message }));
  return true;
});
