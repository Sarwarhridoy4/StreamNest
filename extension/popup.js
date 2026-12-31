const api = typeof browser !== "undefined" ? browser : chrome;

const urlInput = document.getElementById("url");
const modeSelect = document.getElementById("mode");
const autostartCheck = document.getElementById("autostart");
const sendButton = document.getElementById("send");
const statusLine = document.getElementById("status");
const connection = document.getElementById("connection");

function message(payload) {
  return new Promise((resolve, reject) => {
    api.runtime.sendMessage(payload, (response) => {
      if (!response || !response.ok) {
        reject(new Error(response?.error || "Could not reach the StreamNest app"));
      } else {
        resolve(response.data);
      }
    });
  });
}

function setStatus(text, kind = "") {
  statusLine.textContent = text;
  statusLine.className = kind;
}

async function init() {
  try {
    const settings = await message({ type: "settings" });
    modeSelect.value = settings.mode || "video";
    autostartCheck.checked = settings.autostart !== false;
  } catch (_) {
    // Defaults are already sensible.
  }

  try {
    const tabs = await api.tabs.query({ active: true, currentWindow: true });
    urlInput.value = tabs?.[0]?.url || "";
  } catch (_) {
    // activeTab permission is granted when the user opens the popup.
  }

  try {
    const ping = await message({ type: "ping" });
    connection.textContent = `Connected · StreamNest ${ping.version || ""}`;
    connection.className = "connected";
  } catch (error) {
    connection.textContent = "App not running — start StreamNest";
    connection.className = "disconnected";
  }
}

sendButton.addEventListener("click", async () => {
  const url = urlInput.value.trim();
  if (!/^https?:\/\//i.test(url)) {
    setStatus("Enter a valid http(s) page URL.", "error");
    return;
  }
  sendButton.disabled = true;
  setStatus("Sending…");
  try {
    await message({
      type: "send",
      url,
      mode: modeSelect.value,
      autostart: autostartCheck.checked,
    });
    setStatus(autostartCheck.checked ? "Download started in StreamNest." : "Link queued in StreamNest.", "ok");
    // Remember the preferred mode for the right-click menu as well.
    await api.storage.local.set({ mode: modeSelect.value, autostart: autostartCheck.checked });
  } catch (error) {
    setStatus(error.message || "Could not reach the StreamNest app.", "error");
  } finally {
    sendButton.disabled = false;
  }
});

document.getElementById("options").addEventListener("click", (event) => {
  event.preventDefault();
  api.runtime.openOptionsPage();
});

init();
