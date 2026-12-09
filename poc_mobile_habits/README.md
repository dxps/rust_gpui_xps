# poc_mobile_habits

A small PoC built to answer one question: **what is it like to build a
mobile app with [`gpui-mobile`](https://github.com/longbridge/gpui-mobile)
today?** Three dimensions: setup friction, dev loop, and what the result
looks and feels like.

The app itself is a tiny habit tracker — five preset habits, tap the dot
to mark today complete, see a 7-day strip and a streak count per habit.
Deliberately small so the evaluation signal isn't drowned out by product
work.

## Status

| Phase                              | Status |
| ---------------------------------- | ------ |
| Workspace scaffold                 | ✅     |
| Shared Rust model + store + tests  | ✅     |
| UI code (habit list, tap-to-toggle)| ✅     |
| iOS host (XcodeGen + Swift bridge) | ✅     |
| iOS build and run on simulator     | ✅     |
| End-to-end: tap-to-toggle persists | ✅     |
| "Add habit" screen (IME test)      | ✅     |
| Android host                       | ⏸ deferred — NDK not installed |

## Layout

```
poc_mobile_habits/
├── Cargo.toml              # workspace, pins gpui-pre + gpui-mobile
├── rust-toolchain.toml     # stable, with iOS targets
├── .cargo/config.toml      # RUST_FONTCONFIG_DLOPEN=on (Android parity)
├── crates/habits/          # shared Rust: model, store, app, ui
└── ios/                    # XcodeGen project + Swift bridge
```

See [plan](/Users/dxps/.claude/plans/validated-splashing-snowflake.md) for
the full design.

## Build

### iOS simulator

```bash
# one-time
brew install xcodegen
rustup target add aarch64-apple-ios aarch64-apple-ios-sim

# every time
cd ios && xcodegen generate && cd ..
# then build via Xcode, or:
xcodebuild -project ios/PocMobileHabits.xcodeproj -scheme PocMobileHabits \
  -destination 'platform=iOS Simulator,name=iPhone 16 Pro' build
```

The Xcode `preBuildScripts` phase runs `cargo build --lib --target
aarch64-apple-ios-sim`, so the Rust side rebuilds automatically on every
Xcode build.

### Host sanity (no simulator needed)

```bash
cargo test -p poc_mobile_habits
```

Runs the pure-logic tests for `model.rs` and `store.rs`.

## Evaluation notes

Appended as each phase completes — honest, including things that didn't
work.

### Setup

- **`gpui-pre` version pinning is strict.** Latest `gpui-pre` on crates.io
  is `0.3.16`. But `gpui-pre-mobile 0.1.0` (the only version published)
  pins `gpui-pre = "=0.3.5"` internally. So the newest usable combination
  is **git HEAD of `longbridge/gpui-mobile` (commit `7548ebc4`, 2026-11-03)
  which uses `gpui-pre 0.3.10`**. The 0.3.5 → 0.3.16 gap is unreachable
  from `gpui-mobile` today.
- **All direct dependencies pinned with `=X.Y.Z`** for predictable builds.
  Cargo.lock already locks the full tree, but the explicit `=` pins in
  Cargo.toml make the intent obvious and stop `cargo update` from
  silently shifting us.
- **Two copies of `jni` in the Android build.** We pin `jni = "=0.22.4"`
  (upstream's root uses `"0.22"`, compatible). But `accesskit_android
  0.7.5` — pulled in transitively by `gpui-pre-mobile` for accessibility
  — still pins `jni 0.21`, so both versions end up in the lockfile.
  Harmless for correctness (jni types don't cross the accesskit→app
  boundary) but worth knowing: it's extra compile time and a bit of
  binary bloat, and not fixable without patching `accesskit_android`.
- Upstream README documents `=0.3.4`; actual pin in `0.1.0` Cargo.toml is
  `=0.3.5`. Minor doc drift.
- `xcodegen` is a single `brew install`, fast and painless.
- Rust iOS targets install in seconds via `rustup target add`.
- **Xcode pre-build script needs `PATH` extended.** Xcode strips the
  user's PATH; the script fails with `cargo: command not found` unless
  you `export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"` at the
  top. Documented in `ios/project.yml`.
- First `cargo check` for iOS simulator target: ~24s cold (compiles ~450
  crates incl. wgpu, cosmic-text, etc.).

### Dev experience

- **gpui is tailwind-ish.** `div().flex().flex_col().gap_3().px_4().bg(rgb(0x1E1E2E))` reads like SwiftUI/Jetpack Compose crossed with Tailwind. Low friction once you've seen it.
- **Interactive methods have a trait trap.** `.on_mouse_down(...)` works on a plain `div()`, but `.overflow_y_scroll()` doesn't compile until you first upgrade the element to stateful with `.id("some-id")` (`StatefulInteractiveElement` trait). The error message is specific, so it's solvable in ~30s once you've hit it.
- **Rust iteration is fast with gpui-mobile cached.** First `cargo check` cold: ~24s. After that, trivial edits recompile in **<1s**. First `cargo build --target aarch64-apple-ios-sim --lib` cold: ~42s. Incremental Rust rebuilds from an Xcode build: ~5s.
- **Xcode pre-build script is fragile.** Two gotchas on first try:
  1. `cargo: command not found` — Xcode strips `PATH`. Fix: `export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"` at the top of the script.
  2. "Build input file cannot be found: libpoc_mobile_habits.a" — need `outputFiles:` on the preBuildScript entry so Xcode's dependency graph waits for cargo.
- **Linker needs many frameworks.** gpui-mobile pulls in packages (`vibration`, `deeplink`, `document_picker`, `webview`, …) each of which drags an iOS framework (AudioToolbox, WebKit, Contacts, EventKit, StoreKit, CoreMotion …). You either link them all up-front from the upstream example, or play whack-a-mole with "Undefined symbols". **Up-front is faster.**
- **Swift host isn't optional.** `gpui_ios_run_demo()` sounds like it owns the screen, but it returns immediately: Swift has to host the gpui `UIViewController` and drive frames with `CADisplayLink`. ~60 lines of Swift, borrowed almost verbatim from the upstream example.

### Result

- Habit list renders at 60 fps (CADisplayLink @ common mode, no visible jank).
- Dark Catppuccin palette, flex layout, tap targets large enough on a phone — zero rough edges on first paint.
- Tap-to-toggle: single frame of latency, dot and week strip update together, JSON written to disk atomically via a `.tmp` + `rename` dance in `store.rs`.
- Persistence survives app relaunch (JSON lives in the iOS sandbox tmp dir — PoC-level, Documents is the right place for a real app).
- Streak badge turns from grey `—` to peach `1d` on first completion.

![First frame](docs/screenshot-initial.png) &nbsp; ![After tap](docs/screenshot-after-tap.png)

### IME / text input (now exercised)

Add-Habit screen built and running. Verified: tap `+` → navigate → iOS keyboard pops up automatically → type `Journal` → field updates live, char counter updates, Save button goes from disabled (grey) to active (green) → tap Save → keyboard dismisses → list re-renders with 6 habits, new one persisted to JSON.

Findings:

- **The IME path works** for plain ASCII typing, backspace, left/right arrows, Return/Enter, and keyboard dismissal. Autocorrect candidates show above the keyboard. Good enough for a basic form.
- **Placeholder is rendered as if it were real text.** In `components::material::text_input.rs` the focused-empty branch calls `.text_color(rgb(text_color))` on the placeholder — the same color as typed content — so a focused empty field looks indistinguishable from a field already filled with that placeholder string. Worked around by omitting `.placeholder(...)` and rendering a muted "e.g. ..." hint below the input ourselves. Upstream bug worth filing.
- **Enter / Return is delivered as a plain `"\n"` text event**, so the default `TextField::insert_at_cursor` happily puts a newline into what is meant to be a single-line field. There is no "on submit" hook on `TextInput` either. Worked around in [`ui/add_habit.rs`](crates/habits/src/ui/add_habit.rs) by matching `"\n" | "\r"` in `drain_into` and returning a `submit: bool`; [`app.rs`](crates/habits/src/app.rs) treats it as Submit (save non-empty + navigate back). A real framework would want `.on_submit(...)` on single-line inputs and an explicit multi-line variant.
- **DX is heavy.** Wiring a single field required:
  - a `thread_local! { static PENDING_TEXT: RefCell<Vec<String>> }` buffer because the callback runs outside the gpui context,
  - `gpui_mobile::set_text_input_callback(...)` to install / tear down the hook,
  - setting the global atomic `gpui_mobile::TEXT_INPUT_DIRTY` so gpui pumps the callback,
  - a `drain_into(&mut TextField)` function called at the top of `render` *before* the view borrows anything,
  - manual decoding of the control bytes gpui-mobile forwards (`\x08` backspace, `\x1b[D/C/H/F` cursor moves),
  - a separate `gpui_mobile::show_keyboard_with_type(KeyboardType::X)` call on tap,
  - and `clear_callback_and_hide()` on every navigation path that leaves the screen.
  See [`ui/add_habit.rs`](crates/habits/src/ui/add_habit.rs) for a minimal end-to-end version; the upstream `example/src/screens/form.rs` shows the full multi-field pattern with focus tracking.
- **The Material button's `on_click` signature is `Fn(&MouseDownEvent, &mut Window, &mut App)`** — no `&mut MyState`. So you cannot use `cx.listener(...)` with the Material buttons; you have to route button clicks through another thread-local. For Save / Cancel I dodged that by using plain styled `div().on_mouse_down(cx.listener(...))` instead.
- **Not tested here:** IME *composition* (CJK, deadkeys), paste, autofill, selection by drag, virtual-key events from a hardware keyboard — the upstream README's known-incomplete list.

### Still to validate

- **Scrolling** with many rows (`overflow_y_scroll` is wired but not stressed).
- **Background / foreground lifecycle** — upstream README flags these as incomplete.
- **Android** — toolchain uninstalled; separate phase.
