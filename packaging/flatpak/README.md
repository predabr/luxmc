# Luxmc — Flatpak / Flathub packaging

App ID: `io.github.luxmc.Luxmc` (same identifier as `src-tauri/tauri.conf.json`).
License: LicenseRef-Luxmc-Noncommercial-2.0 (source-available, noncommercial; see ../../LICENSE). Note: Flathub does not require an OSI-approved/open-source license; it requires legal redistribution and a correct license declaration. The real blockers are the app ID, the offline from-source build, the EOL runtime, metainfo gaps and Flathub AI policy for the manifest - see FLATHUB.md (2026-12-20). Packaging was written at 4.3.3; the public release is newer, update before any submission.

## Files

| File | Purpose |
|---|---|
| `io.github.luxmc.Luxmc.yml` | flatpak-builder manifest |
| `io.github.luxmc.Luxmc.metainfo.xml` | AppStream metainfo (store listing) |
| `io.github.luxmc.Luxmc.desktop` | Desktop entry (incl. `luxmc://` deep-link handler) |
| `icons/<size>/io.github.luxmc.Luxmc.png` | Icons 32–512 px, copied from `src-tauri/icons/` |
| `flathub.json` | Restricts Flathub builds to x86_64 (only tested arch) |

## Permissions (finish-args) and why

- `--socket=wayland`, `--socket=fallback-x11`, `--share=ipc` — Tauri/WebKitGTK
  GUI; the X11 fallback also covers the Minecraft (GLFW) window.
- `--device=dri`, `--socket=pulseaudio` — GPU rendering and audio for the game.
- `--share=network` — Minecraft/Java/mod downloads, Microsoft auth, multiplayer.
- `--filesystem=home` — import existing installs (`~/.minecraft`, other
  launchers, `~/.sdkman` Java) and user-chosen instance folders. Luxmc's own
  data lives in `~/.var/app/io.github.luxmc.Luxmc`. This is the permission
  Flathub reviewers scrutinize most; if they push back, the fallback is
  `--filesystem=~/.minecraft:ro` plus portal file choosers, at the cost of
  importer features.
- `--filesystem=xdg-run/app/com.discordapp.Discord:create` — Discord Rich
  Presence IPC.

## Build locally

```sh
flatpak install flathub org.gnome.Platform//47 org.gnome.Sdk//47 \
  org.freedesktop.Sdk.Extension.rust-stable//24.08 \
  org.freedesktop.Sdk.Extension.node20//24.08
flatpak-builder --user --install --force-clean build-dir \
  packaging/flatpak/io.github.luxmc.Luxmc.yml
flatpak run io.github.luxmc.Luxmc
```

Known risks to confirm on the first real build (not verifiable in the
environment where this packaging was prepared — no flatpak-builder there):

1. Tauri 2 on Linux links **webkit2gtk-4.1 (GTK3)**. If the GNOME 47 runtime
   no longer ships it, add a `webkit2gtk-4.1` module to the manifest or pin an
   older runtime that does.
2. The Flathub build sandbox has **no network**: `cargo` and `pnpm` deps must
   be vendored as manifest sources before submission
   (`cargo vendor` → sources + `.cargo/config.toml`;
   `flatpak-node-generator pnpm pnpm-lock.yaml` for the frontend), and the
   build commands switched to `--offline`.

## What Pedro still needs to do for Flathub (nothing was submitted)

1. Confirm control of the GitHub org/repo matching the `io.github.luxmc`
   namespace (Flathub verifies app-ID ownership against it) and publish the
   source there — the manifest's `type: dir` source must become a pinned
   `type: git` source (url + tag `v4.3.3` + commit) for submission.
2. Vendor dependencies for the offline build (above) and do one successful
   local `flatpak-builder` build + run.
3. Add at least one screenshot at a stable public URL to the metainfo
   (placeholder comment is in the XML) and fill in bugtracker/VCS URLs and the
   real 4.3.3 changelog.
4. Create a Flathub account, fork `flathub/flathub`, add the manifest +
   metainfo + desktop + icon on a branch named `io.github.luxmc.Luxmc`, and
   open the submission PR (or use the newer submission flow at
   flathub.org → "Publish"). Review typically iterates on permissions
   (`--filesystem=home` above) and the offline build.
