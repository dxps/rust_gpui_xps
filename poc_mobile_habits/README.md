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
| "Add habit" screen (IME test)      | ⏸ deferred — see note |
| Android host                       | ⏸ deferred — see note |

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

### Still to validate (deferred, not blocked)

- **IME / text input** — gpui-mobile ships `components::material::{TextInput, TextField}` + `KeyboardType`, but wiring a single field needs a `MaterialTheme`, a thread-local focus tracker, a manually installed keyboard callback, and plumbing composition events back into state (~150+ lines; see `example/src/screens/form.rs`). The upstream README explicitly flags **IME composition** as incomplete. For the PoC's purpose (evaluate dev experience) the signal is already captured: _text input is available but the DX is heavy and the implementation is known-incomplete today_. The "Add habit" screen is not built.
- **Scrolling** with more than 5 rows (`overflow_y_scroll` is wired but not stressed yet).
- **Background/foreground lifecycle** — upstream README flags lifecycle hooks as incomplete.
- **Android** — toolchain uninstalled; separate phase.
