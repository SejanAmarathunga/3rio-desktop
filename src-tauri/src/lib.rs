// 3rio desktop app: opens 3rio.app in its own window, lives in the tray,
// keeps running in the background, shows real notifications and updates itself.
use std::time::Duration;
#[cfg(target_os = "macos")]
use tauri::RunEvent;
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    webview::NewWindowResponse,
    AppHandle, Listener, Manager, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as _};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::UpdaterExt;

const DESKTOP_JS: &str = include_str!("desktop.js");

// Pages that may open inside the app. Everything else opens in the normal browser.
fn inside_app(url: &Url) -> bool {
    match url.scheme() {
        "tauri" | "about" | "data" | "blob" => return true,
        "http" | "https" => {}
        _ => return false,
    }
    let host = url.host_str().unwrap_or("");
    host == "3rio.app"
        || host == "tauri.localhost"
        || host == "localhost"
        || host == "accounts.google.com"
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

// The small always-on-top widget (approvals waiting, tasks due). Tray menu: "Mini widget" opens or closes it.
fn toggle_mini(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("mini") {
        let _ = w.close();
        return;
    }
    let Ok(url) = "https://3rio.app/app?mini=1".parse::<Url>() else { return };
    let (mut x, mut y) = (60.0, 60.0);
    if let Some(m) = app.get_webview_window("main").and_then(|w| w.primary_monitor().ok().flatten()) {
        let sc = m.scale_factor();
        x = m.size().width as f64 / sc - 330.0;
        y = m.size().height as f64 / sc - 380.0;
    }
    let _ = WebviewWindowBuilder::new(app, "mini", WebviewUrl::External(url))
        .title("3rio mini")
        .inner_size(310.0, 300.0)
        .position(x, y)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .background_color(tauri::window::Color(11, 12, 10, 255))
        .build();
}

async fn update(app: AppHandle, by_hand: bool) {
    let Ok(updater) = app.updater() else { return };
    match updater.check().await {
        Ok(Some(u)) => {
            let _ = app
                .notification()
                .builder()
                .title("Updating 3rio")
                .body(format!("Installing version {}. 3rio will open again in a moment.", u.version))
                .show();
            if u.download_and_install(|_, _| {}, || {}).await.is_ok() {
                app.restart();
            }
        }
        Ok(None) => {
            if by_hand {
                let _ = app
                    .notification()
                    .builder()
                    .title("3rio is up to date")
                    .body(format!("You have the newest version ({}).", app.package_info().version))
                    .show();
            }
        }
        Err(e) => {
            if by_hand {
                let _ = app
                    .notification()
                    .builder()
                    .title("Could not check for updates")
                    .body(format!("Please try again later. ({e})"))
                    .show();
            }
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // Opening 3rio a second time just brings the open window to the front.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .setup(|app| {
            let handle = app.handle().clone();
            let started_hidden = std::env::args().any(|a| a == "--hidden");

            // ---- the main window ----
            let nav = handle.clone();
            let pop = handle.clone();
            let pop_n = std::sync::atomic::AtomicU32::new(0);
            #[allow(unused_mut)]
            let mut win = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("3rio")
                .inner_size(1440.0, 900.0)
                .min_inner_size(380.0, 600.0)
                .center()
                // first open fills the whole screen
                .maximized(true)
                .visible(false)
                // See-through window: the desktop behind 3rio shows softly blurred (Windows blur / Mac vibrancy).
                .transparent(true)
                .background_color(tauri::window::Color(0, 0, 0, 0))
                .initialization_script(DESKTOP_JS)
                .on_navigation(move |url| {
                    if inside_app(url) {
                        return true;
                    }
                    let _ = nav.opener().open_url(url.as_str(), None::<&str>);
                    false
                })
                // window.open: Google sign-in and print previews open as a small 3rio window,
                // other websites open in the normal browser.
                .on_new_window(move |url, features| {
                    let blank = url.as_str() == "about:blank" || url.as_str().is_empty();
                    if !blank && !inside_app(&url) {
                        let _ = pop.opener().open_url(url.as_str(), None::<&str>);
                        return NewWindowResponse::Deny;
                    }
                    let n = pop_n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    match WebviewWindowBuilder::new(&pop, format!("pop{n}"), WebviewUrl::External("about:blank".parse().unwrap()))
                        .window_features(features)
                        .title("3rio")
                        .build()
                    {
                        Ok(window) => NewWindowResponse::Create { window },
                        Err(_) => NewWindowResponse::Deny,
                    }
                });
            // Google sign-in works best when a Mac looks like normal Safari.
            #[cfg(target_os = "macos")]
            {
                win = win.user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15");
            }
            // Windows and Linux: no grey/blue system title bar. 3rio draws its own - / square / x buttons (see desktop.js).
            #[cfg(not(target_os = "macos"))]
            {
                win = win.decorations(false);
            }
            #[cfg(target_os = "windows")]
            {
                // Acrylic can fall back to a solid fill when another monitor takes focus.
                // Keep the transparent surface and use blur-behind without an activation state.
                win = win.effects(
                    tauri::window::EffectsBuilder::new()
                        .effect(tauri::window::Effect::Blur)
                        .build(),
                );
            }
            #[cfg(target_os = "macos")]
            {
                win = win.effects(
                    tauri::window::EffectsBuilder::new()
                        .effect(tauri::window::Effect::UnderWindowBackground)
                        .state(tauri::window::EffectState::Active)
                        .build(),
                );
            }
            let win = win.build()?;
            // The mini widget's "Open 3rio" button asks the main window to come back.
            let ev = handle.clone();
            handle.listen("show-main", move |_| show_main(&ev));
            if !started_hidden {
                let _ = win.show();
            }

            // ---- tray icon ----
            let open_i = MenuItem::with_id(app, "open", "Open 3rio", true, None::<&str>)?;
            let start_i = CheckMenuItem::with_id(
                app,
                "autostart",
                "Start 3rio when the computer starts",
                true,
                app.autolaunch().is_enabled().unwrap_or(false),
                None::<&str>,
            )?;
            let mini_i = MenuItem::with_id(app, "mini", "Mini widget (always on top)", true, None::<&str>)?;
            let upd_i = MenuItem::with_id(app, "update", "Check for updates", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit 3rio", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&open_i, &mini_i, &sep1, &start_i, &upd_i, &sep2, &quit_i])?;
            let start_c = start_i.clone();
            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("3rio")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, e| match e.id().as_ref() {
                    "open" => show_main(app),
                    "mini" => toggle_mini(app),
                    "autostart" => {
                        let al = app.autolaunch();
                        let on = al.is_enabled().unwrap_or(false);
                        let _ = if on { al.disable() } else { al.enable() };
                        let _ = start_c.set_checked(al.is_enabled().unwrap_or(!on));
                    }
                    "update" => {
                        let h = app.clone();
                        tauri::async_runtime::spawn(update(h, true));
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = e
                    {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;

            // ---- updates: on start, then every 6 hours ----
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_secs(20)).await;
                loop {
                    update(handle.clone(), false).await;
                    tokio::time::sleep(Duration::from_secs(6 * 60 * 60)).await;
                }
            });
            Ok(())
        })
        // The X button hides 3rio to the tray so it keeps running in the background.
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                if w.label() == "main" {
                    api.prevent_close();
                    let _ = w.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("3rio could not start");

    app.run(|_app, _e| {
        // Mac: clicking the Dock icon opens the window again.
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = _e {
            show_main(_app);
        }
    });
}
