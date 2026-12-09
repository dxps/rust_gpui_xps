#import <UIKit/UIKit.h>
#include <stdbool.h>

/// Our Rust-side setup — registers the gpui app callback that opens the
/// habit list window. Must be called BEFORE `gpui_ios_run_demo()`.
void gpui_ios_register_app(void);

// ── Provided by gpui-mobile ──────────────────────────────────────────────────

/// Opt into embedded mode: gpui-mobile hands back a UIViewController to
/// attach to the Swift UI hierarchy instead of taking over the screen.
/// Must be called before `gpui_ios_run_demo()`.
void gpui_ios_set_embedded(void);

/// Initialise gpui's iOS platform and invoke the previously registered
/// app callback. Returns immediately — Swift owns the run loop from here.
void gpui_ios_run_demo(void);

/// Opaque handle to the gpui-managed Window.
void *gpui_ios_get_window(void);

/// UIViewController that renders the gpui window's content.
void *gpui_ios_view_controller(void *window);

/// Tell gpui the hosting view's bounds have changed; it will re-measure
/// before the next frame.
void gpui_ios_layout_view(void *window);

/// Ask gpui to render a frame into its UIViewController. Returns false
/// when nothing changed and no draw was issued.
bool gpui_ios_request_frame(void *window);

// ── UIApplicationDelegate lifecycle forwards ─────────────────────────────────
void gpui_ios_did_become_active(void *app);
void gpui_ios_will_resign_active(void *app);
