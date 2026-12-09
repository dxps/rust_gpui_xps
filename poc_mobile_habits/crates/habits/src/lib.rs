//! poc_mobile_habits — gpui-mobile PoC.
//!
//! The library is the shared code between the iOS and Android hosts.
//! Platform entry points live here; the rest of the app is in sibling
//! modules so this file stays short.

pub mod model;
pub mod store;
pub mod app;
pub mod ui;

// iOS entry point — called from Swift via Embedding.h.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn poc_mobile_habits_run() {
    crate::app::run_ios();
}

// Android entry point — invoked by the android-activity native-activity
// bootstrap after it has created the AndroidApp.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    crate::app::run_android(app);
}
