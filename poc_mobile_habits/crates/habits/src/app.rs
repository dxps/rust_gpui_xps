//! Application bootstrap and the top-level `AppState` entity.

#[cfg(any(target_os = "ios", target_os = "android"))]
use std::path::PathBuf;

#[cfg(any(target_os = "ios", target_os = "android"))]
use gpui::{prelude::*, App, Context, Window, WindowOptions};
#[cfg(any(target_os = "ios", target_os = "android"))]
use time::{Date, OffsetDateTime};

#[cfg(any(target_os = "ios", target_os = "android"))]
use crate::{
    model::{HabitId, State},
    store,
};

/// Top-level entity carrying everything the UI needs.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub struct AppState {
    pub state:      State,
    pub store_path: PathBuf,
    pub today:      Date,
}

#[cfg(any(target_os = "ios", target_os = "android"))]
impl AppState {
    pub fn load() -> Self {
        let store_path = default_store_path();
        let state = store::load_or_seed(&store_path).unwrap_or_else(|e| {
            log_warn(&format!("store load failed, starting with preset: {e}"));
            State::with_preset(OffsetDateTime::now_utc().date())
        });
        Self {
            state,
            store_path,
            today: OffsetDateTime::now_utc().date(),
        }
    }

    /// Toggle today's completion for a habit and persist.
    pub fn toggle_today(&mut self, habit_id: HabitId) {
        if let Some(c) = self.state.completions.get_mut(&habit_id) {
            c.toggle(self.today);
            if let Err(e) = store::save(&self.store_path, &self.state) {
                log_warn(&format!("store save failed: {e}"));
            }
        }
    }
}

#[cfg(any(target_os = "ios", target_os = "android"))]
impl Render for AppState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::ui::root::render(self, window, cx)
    }
}

#[cfg(any(target_os = "ios", target_os = "android"))]
fn default_store_path() -> PathBuf {
    // std::env::temp_dir on iOS points inside the app container's tmp dir,
    // which survives across launches of the same install. Fine for a PoC —
    // use the Documents dir for durability later.
    std::env::temp_dir().join("poc_mobile_habits.json")
}

#[cfg(any(target_os = "ios", target_os = "android"))]
fn setup_window(cx: &mut App) {
    cx.open_window(WindowOptions::default(), |_window, cx| {
        cx.new(|_cx| AppState::load())
    })
    .expect("open main window");
    cx.activate(true);
}

// ── iOS entry ────────────────────────────────────────────────────────────────

#[cfg(target_os = "ios")]
pub fn run_ios() {
    // The Swift AppDelegate calls `gpui_ios_register_app` then
    // `gpui_ios_run_demo` (provided by gpui-mobile). That path uses the
    // callback registered below. `run_ios` itself is kept for symmetry and
    // for a future pure-Rust binary entry point — the Swift host does not
    // call it.
    gpui_mobile::ios::ffi::run_app();
}

#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn gpui_ios_register_app() {
    // Route Rust panics to NSLog so they're visible in the simulator console.
    std::panic::set_hook(Box::new(|info| {
        eprintln!("POC PANIC: {info}");
    }));

    gpui_mobile::ios::ffi::set_app_callback(Box::new(|cx: &mut App| {
        setup_window(cx);
    }));
}

// ── Android entry ────────────────────────────────────────────────────────────

#[cfg(target_os = "android")]
pub fn run_android(app: android_activity::AndroidApp) {
    use gpui::Application;
    use gpui_mobile::android::jni;

    jni::install_panic_hook();
    let _platform = jni::init_platform(&app);
    let shared = jni::shared_platform().expect("shared_platform");

    Application::with_platform(shared.into_rc()).run(|cx: &mut App| {
        setup_window(cx);
    });
}

#[cfg(any(target_os = "ios", target_os = "android"))]
fn log_warn(msg: &str) {
    // Deliberately minimal — the PoC isn't about log plumbing.
    eprintln!("{msg}");
}
