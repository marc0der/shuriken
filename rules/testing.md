# Testing

How Shuriken is tested: what automated tests must cover, how they stay runnable on any machine, and what can only be proven on a real device.

## Context

*Applies to:* unit tests in `src/`, integration tests in `tests/`, and test fixtures
*Level:* Tactical
*Audience:* Developers and coding agents

## Core Principles

1. *Runs anywhere:* the test suite needs no display, GPU, gamepad, audio device, network or media files, so it runs in any sandbox or CI.
2. *Test behaviour, not wiring:* tests drive the testable core through actions and check the resulting state and commands.
3. *Hardware proves hardware:* decoding, Gamescope and frame timing are proven by the session report on a real device, never by a test that fakes them.

## Rules

### Must Have (Critical)

- *RULE-001:* `cargo test` must pass with no display, GPU, gamepad, audio device or network available.
- *RULE-002:* Every `Action` handled by `App` has at least one test that sends it through `App::handle` and asserts the resulting state and player commands.
- *RULE-003:* Library scanning is tested against fixture folders created inside the test (empty files with video extensions, nested folders, non-video files). Never commit real media files.
- *RULE-004:* A test's name states one behaviour, and its assertions fail when that behaviour is removed.
- *RULE-005:* Never write a test that claims to verify hardware decoding, Gamescope or desktop compositor behaviour, whether the screen stays awake, or frame timing. Those are verified on a device with the session report (see `rules/platform.md`, Quality Gates). Screenshots from headless Gamescope show how a screen looks, nothing more (`rules/ui-testing.md`, RULE-006).

### Should Have (Important)

- *RULE-101:* Unit tests live with the module they test, in `#[cfg(test)] mod tests`, inline or in the module's own `tests.rs` once they outgrow it (`rules/code-quality.md`, RULE-105). Tests that cross modules live in `tests/`.
- *RULE-102:* Use hand-written fakes that implement the outer traits (for example a `FakePlayer` that records commands) rather than mocking libraries.
- *RULE-103:* Tests are fast and deterministic: no `sleep`, no wall clock. Time-based logic, such as stick auto-repeat, takes an injected clock or timestamp.
- *RULE-104:* Use the `tempfile` crate for fixture folders, so they are removed after each test.

### Could Have (Preferred)

- *RULE-201:* Use property-based tests (`proptest`) for parsing logic, such as episode names, once it exists.
- *RULE-202:* Run the suite with `cargo nextest` when it is available.

## Patterns & Anti-Patterns

### ✅ Do This

```rust
#[test]
fn back_while_playing_stops_playback_and_returns_to_list() {
    let mut app = App::playing("Gantz - S02E22.mkv");
    let cmds = app.handle(Action::Back);
    assert_eq!(app.screen(), Screen::Browse);
    assert_eq!(cmds, vec![PlayerCommand::Stop]);
}
```

### ❌ Don't Do This

```rust
#[test]
fn hardware_decoding_works() {
    let player = FakePlayer::with_hwdec("vaapi");
    assert_eq!(player.hwdec(), "vaapi"); // proves nothing about hardware
}
```

## Decision Framework

*When rules conflict:*
1. A test that runs anywhere beats a fuller test that needs hardware.
2. If behaviour cannot be tested without hardware, move its logic inward until most of it can (`rules/architecture.md`).

*When facing edge cases:*
- Code in `video`, `player` and `platform` that only wraps FFI or the environment may go without unit tests; its pure helpers (such as parsing a display handle into a report line) still get them.
- A bug found on a device gets a test in the testable core when its cause lives there.

## Exceptions & Waivers

*Valid reasons for exceptions:*
- FFI wrappers in `video` and `player` that cannot run without a GPU or mpv.

*Process for exceptions:*
1. Name the untested wrapper and why in the progress log.
2. Verify it on a device with the session report.

## Quality Gates

- *Automated checks:* `cargo test` in a container with no display passes.
- *Code review focus:* new actions without tests; tests whose names claim more than they assert; committed media files.
- *Testing requirements:* the device checks listed in `rules/platform.md` after any change to `video`, `player` or `platform`.

## Related Rules

- rules/architecture.md - the testable core these tests drive
- rules/platform.md - the device checks that replace unit tests for hardware
- rules/diagnostics.md - the session report used on devices
- rules/ui-testing.md - UI renders, pixel hashes and screenshot evidence
- rules/code-quality.md - shared test support, and when tests move out of a module's file

---

## TL;DR

*Key Principles:*
- The suite runs anywhere: no display, GPU, gamepad or media.
- Tests drive actions and assert state and commands.
- Hardware behaviour is proven on hardware.

*Critical Rules:*
- Must test every `Action` through `App::handle`
- Must build scan fixtures inside the test, never commit media
- Must not fake hardware results in tests

*Quick Decision Guide:*
When in doubt: if it needs a screen to test, split it until the logic does not.
