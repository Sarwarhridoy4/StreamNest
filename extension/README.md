# StreamNest Companion (browser extension)

Send the site you are browsing — or any link on it — straight to the StreamNest desktop app.
One codebase covers the major browsers:

| Browser family | Manifest | Install |
| --- | --- | --- |
| Chrome, Edge, Brave, Vivaldi, Opera and other Chromium builds | `manifest.json` (Manifest V3 service worker) | Load the `chromium` folder unpacked |
| Firefox 115+ | `manifest.firefox.json` (Manifest V3 event page) | Load `firefox/manifest.json` as a temporary add-on, or install the signed `.xpi` |

## How it works

1. StreamNest starts a loopback-only HTTP bridge on `127.0.0.1:17836` (override with
   `STREAMNEST_EXTENSION_PORT`). Set `STREAMNEST_EXTENSION_TOKEN` to require the matching
   `X-StreamNest-Token` header.
2. The extension toolbar popup shows the current tab URL, a Video/Audio choice and an
   "Start download" toggle. The right-click menu adds **Download this page with StreamNest** and
   **Download this link with StreamNest**.
3. The background page POSTs `{"url": "...", "mode": "video|audio", "autostart": true}` to
   `/download`. The app validates the URL with the same `is_valid_url` rules as typed links,
   switches to the Single tab, fills the URL, loads formats and optionally starts the download.
4. `GET /ping` returns the app version; `OPTIONS` handles CORS/private-network preflight.
   The extension only requests `http://127.0.0.1/*`, which per Chrome's match-pattern docs
   matches any port on localhost.

## Install from a release

Release assets include `streamnest-extension-chromium.zip` and
`streamnest-extension-firefox.zip`. The app also writes both ready-to-load folders to its local
state directory (`Settings → Companion extension → Open extension folder`), so no download is
needed when the app is installed.

### Chromium browsers

Open `chrome://extensions` (`edge://extensions`, `brave://extensions`, `vivaldi://extensions`,
`opera://extensions`), enable **Developer mode**, click **Load unpacked**, and pick the
`chromium` folder.

### Firefox

Open `about:debugging#/runtime/this-firefox`, click **Load Temporary Add-on**, and select
`firefox/manifest.json`.

## Settings

The extension's options page stores the local port and optional token in `storage.local`, plus the
default mode and autostart preference used by the right-click menu. No browsing data leaves the
machine: the only network request is to the local StreamNest app.
