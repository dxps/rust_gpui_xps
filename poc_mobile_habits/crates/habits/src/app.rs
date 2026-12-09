//! Application bootstrap and the top-level `AppState` entity.

#[cfg(any(target_os = "ios", target_os = "android"))]
use std::path::PathBuf;

#[cfg(any(target_os = "ios", target_os = "android"))]
use gpui::{prelude::*, App, Context, Window, WindowOptions};
#[cfg(any(target_os = "ios", target_os = "android"))]
use gpui_mobile::components::material::TextField;
#[cfg(any(target_os = "ios", target_os = "android"))]
use time::{Date, OffsetDateTime};

#[cfg(any(target_os = "ios", target_os = "android"))]
use crate::{
    model::{HabitId, State},
    store,
};

/// Which screen is showing.
#[cfg(any(target_os = "ios", target_os = "android"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    List,
    AddHabit,
}

/// Top-level entity carrying everything the UI needs.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub struct AppState {
    pub state:      State,
    pub store_path: PathBuf,
    pub today:      Date,
    pub screen:     Screen,
    pub draft:      TextField,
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
            screen: Screen::List,
            draft: TextField::new(""),
        }
    }

    /// Toggle today's completion for a habit and persist.
    pub fn toggle_today(&mut self, habit_id: HabitId) {
        if let Some(c) = self.state.completions.get_mut(&habit_id) {
            c.toggle(self.today);
            self.persist();
        }
    }

    /// Add a new habit and persist.
    pub fn add_new(&mut self, name: String) {
        self.state.add_habit(name, self.today);
        self.persist();
    }

    fn persist(&self) {
        if let Err(e) = store::save(&self.store_path, &self.state) {
            log_warn(&format!("store save failed: {e}"));
        }
    }
}

#[cfg(any(target_os = "ios", target_os = "android"))]
impl Render for AppState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Feed any text the keyboard emitted since the last frame into the draft
        // while the Add-Habit screen is visible. Must happen BEFORE the view
        // borrows anything from `self`. A returned `submit = true` means Enter
        // was pressed — commit the habit (if non-empty) and navigate back.
        if self.screen == Screen::AddHabit {
            let submit = crate::ui::add_habit::drain_into(&mut self.draft);
            if submit {
                let name = self.draft.text.trim().to_string();
                if !name.is_empty() {
                    self.add_new(name);
                    self.draft = TextField::new("");
                    self.screen = Screen::List;
                    crate::ui::add_habit::clear_callback_and_hide();
                }
                // else: ignore Enter on an empty field — stay on the screen.
            }
        }

        match self.screen {
            Screen::List => crate::ui::root::render(self, window, cx).into_any_element(),
            Screen::AddHabit => crate::ui::add_habit::render(self, window, cx).into_any_element(),
        }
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
    eprintln!("{msg}");
}
