# Security policy

## Supported versions

Only the current Rust release line is supported. Security fixes land on `production` and are shipped
in the next tagged release.

| Version | Supported |
| --- | --- |
| 3.4.x (Rust/egui) | ✅ |
| 2.1.x (Python/Flet) | ❌ removed; no longer in the repository |

## Reporting a vulnerability

Please use GitHub's private vulnerability reporting (Security → Report a vulnerability) or open a
draft security advisory rather than a public issue. Include the affected version, reproduction steps
and impact; you will get an acknowledgement before a fix is merged.

## Dependency scope

StreamNest is a pure Rust binary. `Cargo.toml` / `Cargo.lock` are the only dependency manifests in
this repository, and `.github/dependabot.yml` scans only `cargo` and `github-actions`. There is no
`uv.lock`, `pyproject.toml`, `requirements.txt` or Python code on `production`, and no Python
interpreter or pip package is needed at runtime (yt-dlp ships as a self-contained executable).
CI rejects any Python dependency manifest added back to the tree.

## Dependabot alert #12 — Pillow `ImageMath` integer division / modulo

**Advisory:** [GHSA-rr9w-vmjp-9cg9](https://github.com/advisories/GHSA-rr9w-vmjp-9cg9) /
CVE-2026-137940 (medium). `INT32_MIN` divided or modulo `-1` in Pillow's `ImageMath` on a mode-`I`
image can raise a hardware divide exception (denial of service via a crafted TIFF).

**Why the alert appears:** it was raised against `uv.lock` from the removed Python/Flet 2.1.0 tree,
where `flet[all] 1.0.5` pulled in `pillow 13.0.0`. The default branch was rewritten in Rust before
the advisory was published; the alert is a stale reference to a dependency that is no longer part of
the project, so the shipped application is not affected.

**Resolution:** removal of the vulnerable dependency, not an upgrade. Pillow `13.0.0` is the latest
published version and the advisory lists no patched version, so there is no safe version to pin.
The Rust tree never used Pillow or `ImageMath`, downloads no TIFFs into an image-math pipeline, and
the CI guard prevents the Python manifest from returning.

**Action for repository admins:** dismiss the open alert in
Security → Dependabot alerts → #12 with the reason "This is not used" (or "Not applicable"), noting
that `uv.lock`/`flet`/`pillow` were removed with the Python/Flet tree. Dismissal needs the
`security_events` write permission, which is not available to the automation token used for
branch/CI work. Once dismissed, the "1 moderate" notice on pushes disappears.
