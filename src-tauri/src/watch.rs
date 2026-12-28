// The guard: 3rio must never stay frozen on the screen.
// Every 5 seconds, only while 3rio is the window in front, the page is asked to draw one picture and answer.
// No answer for 15 seconds: the page inside the window is woken up. No answer for 35 seconds: 3rio starts again by itself.
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Listener, Manager};
use tauri_plugin_notification::NotificationExt;

const TICK: u64 = 5;
const WAKE: u32 = 3;
const AGAIN: u32 = 7;
const NEVER: u32 = 18;
const REST: u64 = 300;
const PING: &str = "requestAnimationFrame(()=>{try{window.__TAURI__.event.emit('rio-pong')}catch(e){}})";

static MISSED: AtomicU32 = AtomicU32::new(0);
static ARMED: AtomicBool = AtomicBool::new(false);
static OURS: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Do {
    Nothing,
    Wake,
    StartAgain,
    TellPerson,
}

/// What to do after this many questions without an answer.
pub fn decide(missed: u32, since_last_start: Option<u64>) -> Do {
    match missed {
        WAKE => Do::Wake,
        AGAIN => match since_last_start {
            // it started again a moment ago and is stuck once more: do not go round in circles
            Some(s) if s < REST => Do::TellPerson,
            _ => Do::StartAgain,
        },
        _ => Do::Nothing,
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
fn note(app: &AppHandle, name: &str) -> Option<PathBuf> {
    let d = app.path().app_local_data_dir().ok()?;
    let _ = fs::create_dir_all(&d);
    Some(d.join(name))
}
fn read(app: &AppHandle, name: &str) -> Option<u64> {
    fs::read_to_string(note(app, name)?).ok()?.trim().parse().ok()
}
fn write(app: &AppHandle, name: &str, t: u64) {
    if let Some(p) = note(app, name) {
        let _ = fs::write(p, t.to_string());
    }
}

/// A page of 3rio that never answered at all, not even one time (90 seconds in front). It can be stuck from the start.
pub fn decide_new(missed: u32, since_last_start: Option<u64>) -> Do {
    match missed {
        NEVER => decide(AGAIN, since_last_start),
        _ => Do::Nothing,
    }
}

/// A new page is opening. Pages of others (Google) can not answer, so only pages of 3rio count.
pub fn new_page(ours: bool) {
    OURS.store(ours, Relaxed);
    ARMED.store(false, Relaxed);
    MISSED.store(0, Relaxed);
}

/// True one time after 3rio had to start again by itself: then the window is shown, also when it started hidden.
pub fn came_back(app: &AppHandle) -> bool {
    let Some(p) = note(app, "frozen-show") else { return false };
    let yes = p.exists();
    let _ = fs::remove_file(p);
    yes
}

/// Start 3rio again. Used by the guard and by "Restart 3rio" in the menu near the clock.
pub fn start_again(app: &AppHandle) {
    write(app, "frozen-show", now());
    let a = app.clone();
    // the normal way first. If even that is stuck, the hard way
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(8));
        tauri_plugin_single_instance::destroy(&a);
        tauri::process::restart(&a.env());
    });
    let b = app.clone();
    std::thread::spawn(move || b.restart());
}

#[cfg(windows)]
fn in_front(hwnd: isize) -> bool {
    // asked directly from Windows, so a stuck window can not block the guard
    (unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }) as isize == hwnd
}

pub fn start(app: &AppHandle) {
    app.listen("rio-pong", |_| {
        MISSED.store(0, Relaxed);
        ARMED.store(true, Relaxed);
    });
    // a question box or the print window holds the page on purpose
    app.listen("rio-busy", |e| BUSY.store(e.payload().contains("true"), Relaxed));

    let Some(win) = app.get_webview_window("main") else { return };
    #[cfg(windows)]
    let hwnd = win.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    let app = app.clone();
    std::thread::spawn(move || {
        let mut told = read(&app, "frozen-tell").is_none();
        loop {
            std::thread::sleep(Duration::from_secs(TICK));
            #[cfg(windows)]
            let front = in_front(hwnd);
            #[cfg(not(windows))]
            let front = win.is_focused().unwrap_or(false);
            if !front || BUSY.load(Relaxed) {
                MISSED.store(0, Relaxed);
                continue;
            }
            let _ = win.eval(PING);
            let armed = ARMED.load(Relaxed);
            if !armed && !OURS.load(Relaxed) {
                continue;
            }
            // tell the Reports page of 3rio one time that this happened
            if armed && !told {
                told = true;
                if let Some(p) = note(&app, "frozen-tell") {
                    let _ = fs::remove_file(p);
                }
                let _ = win.eval(format!(
                    "fetch('/api/err',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify({{msg:'The computer app was frozen and started again by itself (app {})'}})}}).catch(()=>0)",
                    app.package_info().version
                ));
            }
            let missed = MISSED.fetch_add(1, Relaxed) + 1;
            let since = read(&app, "frozen-at").map(|t| now().saturating_sub(t));
            match if armed { decide(missed, since) } else { decide_new(missed, since) } {
                Do::Nothing => {}
                Do::Wake => {
                    let _ = win.as_ref().hide();
                    let _ = win.as_ref().show();
                    let _ = win.as_ref().set_focus();
                }
                Do::StartAgain => {
                    write(&app, "frozen-at", now());
                    write(&app, "frozen-tell", now());
                    start_again(&app);
                    return;
                }
                Do::TellPerson => {
                    let _ = app
                        .notification()
                        .builder()
                        .title("3rio does not answer")
                        .body("Right-click the 3rio icon near the clock and choose Restart 3rio.")
                        .show();
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_healthy_page_is_left_alone() {
        for n in 0..WAKE {
            assert_eq!(decide(n, None), Do::Nothing);
        }
    }
    #[test]
    fn first_wake_then_start_again() {
        assert_eq!(decide(WAKE, None), Do::Wake);
        for n in WAKE + 1..AGAIN {
            assert_eq!(decide(n, None), Do::Nothing);
        }
        assert_eq!(decide(AGAIN, None), Do::StartAgain);
        assert_eq!(decide(AGAIN, Some(3600)), Do::StartAgain);
    }
    #[test]
    fn never_in_circles() {
        assert_eq!(decide(AGAIN, Some(60)), Do::TellPerson);
        assert_eq!(decide(AGAIN + 1, Some(60)), Do::Nothing);
    }
    #[test]
    fn a_page_that_never_answered() {
        for n in 0..NEVER {
            assert_eq!(decide_new(n, None), Do::Nothing);
        }
        assert_eq!(decide_new(NEVER, None), Do::StartAgain);
        assert_eq!(decide_new(NEVER, Some(60)), Do::TellPerson);
    }
}
