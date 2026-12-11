# 3rio desktop app (Windows + Mac)

The app opens https://3rio.app/app in its own window. No server code is inside it.

## What it does
- Opening animation (3 circles), then 3rio. No internet = "3rio will open when you are back online".
- The X button hides 3rio to the tray (near the clock / Mac menu bar). It keeps running.
- Tray menu: Open 3rio, Start 3rio when the computer starts, Check for updates, Quit 3rio.
- Real computer notifications (messages, mentions, payments…) when 3rio is hidden or behind other windows. Checks every 15 s.
- Opening 3rio again only brings the open window to the front.
- Links to other websites (WhatsApp, Gmail, Zoom, Dodo…) open in the normal browser.
- Updates itself: checks 20 s after start and every 6 hours, installs, opens again.

## Files
- `src/index.html` = opening animation page
- `src-tauri/src/lib.rs` = window, tray, background, updates
- `src-tauri/src/desktop.js` = notifications + links (runs inside 3rio pages)
- `src-tauri/tauri.conf.json` = name, version, icons, update address
- `.github/workflows/release.yml` = GitHub builds the .exe and .dmg
- `keys/3rio-updater.key` = SECRET update key. Never share it, never upload it to GitHub (the .gitignore blocks it). If you lose it, old apps can't update.

## Make a new version
1. Change `"version"` in `src-tauri/tauri.conf.json` (e.g. 1.0.0 -> 1.0.1).
2. Push to GitHub, then GitHub > Actions > "Build 3rio desktop" > Run workflow.
3. All installed apps update themselves.

## Not done yet / limits
- Not signed: Windows shows "Windows protected your PC" (click More info > Run anyway). Mac: right-click the app > Open the first time. Signing later (Apple $99/yr).
- Website download buttons not added yet.
- Must test on a real PC/Mac: Google sign-in inside the app, file downloads, notifications.
