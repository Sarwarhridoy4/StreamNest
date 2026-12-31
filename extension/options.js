const api = typeof browser !== "undefined" ? browser : chrome;

const DEFAULTS = { port: 17836, token: "", mode: "video", autostart: true };
const portInput = document.getElementById("port");
const tokenInput = document.getElementById("token");
const statusLine = document.getElementById("status");

api.storage.local.get(DEFAULTS, (settings) => {
  portInput.value = settings.port;
  tokenInput.value = settings.token || "";
});

document.getElementById("save").addEventListener("click", () => {
  const port = Number(portInput.value);
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    statusLine.textContent = "Enter a port between 1 and 65535.";
    statusLine.className = "error";
    return;
  }
  api.storage.local.set({ port, token: tokenInput.value.trim() }, () => {
    statusLine.textContent = "Saved. The extension will use these settings immediately.";
    statusLine.className = "ok";
  });
});
