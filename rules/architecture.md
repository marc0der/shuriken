# Shuriken Architecture

How Shuriken's code is divided into modules, where application state lives, how every input reaches behaviour, and how the core stays testable without a display, GPU, gamepad or mpv.

## Context

*Applies to:* all code under `src/` and `ui/`
*Level:* Strategic
*Audience:* Developers and coding agents building Shuriken

## Core Principles

1. *Thin shell, testable core:* everything that can be decided without a screen lives in plain Rust with no UI, mpv, gamepad or OpenGL types, so it can be tested anywhere.
2. *One way in:* gamepad, touch and keyboard all become the same actions. This is what keeps the three inputs equal.
3. *One owner of state:* application state has a single owner. The UI shows it; it never stores a second copy.
4. *Contain the dangerous parts:* FFI, `unsafe` code and platform workarounds live behind small, named boundaries.

## Rules

### Must Have (Critical)

- *RULE-001:* Keep one concern per module:
  - `app`: application state and action handling
  - `input`: gamepad, keyboard and touch events to `Action`
  - `library`: finding media files
  - `shows`: grouping videos into shelves, series, seasons, episodes and films, with their labels
  - `player`: mpv commands, properties and events
  - `tracks`: choosing the audio and subtitle tracks a file plays
  - `segments`: a file's chapters, the chapters Up and Down move between, and the recap, intro and credits found from them
  - `progress`: where each episode stopped and whether it counts as watched, kept in `progress.json`
  - `volume`: the player's volume level, kept in `player.json`
  - `video`: drawing mpv frames into the window
  - `platform`: Gamescope detection, display connection, window sizing, keeping the screen awake
  - `diag`: session report and metrics
  - `ui`: Slint bindings

  `main.rs` only creates and wires the modules.
- *RULE-002:* Every input source converts its events into the shared `Action` enum. Behaviour matches on `Action` only, never on the device that produced it.
- *RULE-003:* Application state lives in one struct owned by `app`. Slint properties are written from that state; never read a Slint property back as the source of truth.
- *RULE-004:* `app`, `library`, `shows`, `tracks`, `segments`, `progress`, `volume` and the action mapping in `input` must not import Slint, libmpv, gilrs or OpenGL types. They reach the outside world through small traits (for example a `Player` trait) that the outer modules implement.
- *RULE-005:* `.slint` files hold layout and presentation only. A Slint callback forwards an action to Rust and does nothing else.
- *RULE-006:* `unsafe` code and raw mpv or OpenGL FFI appear only in `video` and `player`. One exception: `platform` may call `env::set_var` for the Gamescope Wayland switch (`rules/platform.md`, RULE-004), run as the first statement of `main`, before any thread exists.

### Should Have (Important)

- *RULE-101:* Dependencies point inward: `ui`, `video`, `player`, `input` and `platform` may depend on `app`; `app` depends on none of them.
- *RULE-102:* Keep each module's public surface small. Helpers stay private.
- *RULE-103:* Blocking or slow work (scanning folders, network) runs on a background thread and hands its result back through the Slint event loop. See `rules/platform.md`, RULE-001.
- *RULE-104:* Side effects leave `app` as returned values (for example a list of player commands), not as direct calls into mpv, so tests can assert them.

### Could Have (Preferred)

- *RULE-201:* When a module's file must split (`rules/code-quality.md`, RULE-101), turn the module into a folder with one sub-module per concern.
- *RULE-202:* Name actions after intent (`Play`, `Back`, `SeekForward`, `ToggleInfo`), never after keys (`ButtonA`).

## Patterns & Anti-Patterns

### ✅ Do This

```rust
// input: device events become intent
fn map_button(b: gilrs::Button) -> Option<Action> {
    match b {
        gilrs::Button::South => Some(Action::Confirm),
        gilrs::Button::East => Some(Action::Back),
        _ => None,
    }
}

// app: pure state transition, testable without a screen
impl App {
    pub fn handle(&mut self, action: Action) -> Vec<PlayerCommand> { /* ... */ }
}
```

### ❌ Don't Do This

```rust
// Behaviour keyed on the device: touch and gamepad drift apart
if source == "gamepad" && action == "a" { mpv.command("loadfile", &[path]); }

// Slint property used as state
let current = window.get_current(); // the UI is not the owner
```

## Decision Framework

*When rules conflict:*
1. Testability without a display wins: move the logic inward.
2. Keep the boundary that contains `unsafe` code intact.
3. Prefer the simpler structure when both options keep 1 and 2.

*When facing edge cases:*
- Ask: "Can this be tested without a screen?" If not, can it be split so most of it can?
- New platform behaviour goes in `platform`, not in `main.rs` or `app`.
- When unsure where code belongs, put it in the module whose concern it serves, not where it is called from.

## Exceptions & Waivers

*Valid reasons for exceptions:*
- `main.rs` may touch every module while wiring them.
- Glue in `video` may hold Slint and OpenGL types together, because embedding the video needs both.

*Process for exceptions:*
1. Add a one-line comment at the exception stating which rule it waives and why.
2. Record it in the progress log.

## Quality Gates

- *Automated checks:* `cargo clippy --workspace --all-targets -- -D warnings`. `rg -n "slint|libmpv2|gilrs|glow" src/app* src/library* src/tracks* src/segments* src/shows* src/progress* src/volume*` returns nothing.
- *Code review focus:* behaviour keyed on input devices; state read back from Slint; `unsafe` outside `video` and `player`.
- *Testing requirements:* every `Action` has a test through `App::handle` (see `rules/testing.md`).

## Related Rules

- rules/platform.md - how the outer modules must behave on real hardware
- rules/rust.md - language-level conventions
- rules/testing.md - how the testable core is tested
- rules/code-quality.md - the size limits and lints that keep each module readable

---

## TL;DR

*Key Principles:*
- Logic that needs no screen lives in plain Rust and is tested without one.
- All input becomes an `Action`; behaviour depends on the action only.
- One owner of state; the UI only displays it.

*Critical Rules:*
- Must keep one concern per module, with `main.rs` only wiring them
- Must not import Slint, libmpv, gilrs or OpenGL in `app`, `library`, `shows`, `tracks`, `segments`, `progress` or `volume`
- Must keep `unsafe` and FFI inside `video` and `player`

*Quick Decision Guide:*
When in doubt: put the logic where it can be tested without a display.
