# StreamNest — Python/Flet implementation (legacy)

This directory contains the original Python implementation of StreamNest (v2.1.0), kept for reference.
The shipping application is now the Rust build at the repository root (see `../README.md`).

Everything here is unchanged except for its location: it still runs, but it is no longer maintained.

## Layout

```
legacy-python/
├── main.py                     # Flet entry point + splash
├── pyproject.toml              # deps: flet, yt-dlp, cryptography
├── uv.lock
├── services/                   # downloader.py, format_extractor.py
├── state/app_state.py
├── ui/                         # Flet views, mixins, theme manager
├── utils/                      # file_manager, history_store, settings_store, validators
├── tests/                      # pytest suite
├── scripts/build_linux_packages.sh
├── LINUX_BUILD_INSTRUCTIONS.md
└── screenshots/                # screenshots of the Flet UI
```

## Run it

```bash
cd legacy-python
uv venv && source .venv/bin/activate
uv pip install -e .[test,dev]
python main.py
```

Tests: `pytest`. Lint: `ruff check .`. Types: `mypy .`.

## Data compatibility

The Rust application uses the same encrypted state layout and the same Fernet-encrypted JSON field names,
so `~/.local/state/streamnest/*.enc` files written here are readable by the Rust app (and vice versa).

See `LINUX_BUILD_INSTRUCTIONS.md` for the old `.deb`/`.AppImage` packaging flow.
