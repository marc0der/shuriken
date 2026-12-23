# Rust Conventions for Shuriken

Language-level conventions for Shuriken: a single-threaded UI application driven by Slint's event loop, with a small FFI boundary to libmpv. Based on the SDKMAN prompt library's Rust rules, adapted to this project.

## Context

*Applies to:* all Rust code in this repository, including the `xtask` crate
*Level:* Tactical/Operational
*Audience:* Developers and coding agents

## Core Principles

1. *Explicit errors:* failures are visible in types (`Result`, `Option`) and handled where they make sense.
2. *Never crash during playback:* a failure while watching is logged and survived, not fatal.
3. *Safety at the boundary:* `unsafe` code is rare, isolated and justified in writing.
4. *Boring code:* the obvious solution with the standard library beats a clever one with a new crate.

## Rules

### Must Have (Critical)

- *RULE-001:* Format with `cargo fmt --all` using default settings. `cargo clippy --workspace --all-targets -- -D warnings` must pass.
- *RULE-002:* No `.unwrap()`, `.expect()` or `panic!` in non-test code, except during startup before the window opens, where the message must say what is missing. After startup, propagate with `?` or handle the error and log it to the session report.
- *RULE-003:* Every `unsafe` block carries a `// SAFETY:` comment stating the invariant it relies on. `unsafe` is allowed only where `rules/architecture.md`, RULE-006 permits.
- *RULE-004:* Module errors are `thiserror` enums. `anyhow` may be used only in `main.rs`.
- *RULE-005:* Silence a lint only on the item that needs it, with `#[expect(<lint>, reason = "...")]`. Never at file or crate level.
- *RULE-006:* Global mutable state is limited to the diagnostic counters, as atomics. No `static mut`.
- *RULE-007:* Pin the toolchain in `rust-toolchain.toml` (Rust 1.96 or newer, required by Slint's dependencies). Commit `Cargo.lock`.
- *RULE-008:* Use these crates, each at its latest stable release when first added:

  | Crate | Concern |
  |---|---|
  | `slint` | UI, on the femtovg renderer and winit backend |
  | `libmpv2`, `libmpv2-sys` | Playback; the `-sys` crate for the raw render API |
  | `gilrs` | Gamepads |
  | `glow` | OpenGL calls in `video` |
  | `thiserror` | Module errors |
  | `anyhow` | `main.rs` only (RULE-004) |
  | `tempfile` | Test fixtures, as a dev-dependency |

  Any other crate needs a reason under RULE-106.

### Should Have (Important)

- *RULE-101:* No async runtime. Slint's event loop drives the app; background work runs on `std::thread` and returns its result with `slint::invoke_from_event_loop` or `Weak::upgrade_in_event_loop`.
- *RULE-102:* Take the most general borrowed type in parameters: `&str`, `&[T]`, `&Path`.
- *RULE-103:* `#[derive(Debug)]` on every type unless it holds a raw pointer; implement `Display` for text shown to the user.
- *RULE-104:* `Box::leak` and other intentional leaks are allowed only for objects that live as long as the process (such as the mpv handle), with a comment saying so.
- *RULE-105:* Add `#[must_use]` to functions whose result must not be ignored.
- *RULE-106:* Add a crate only when it removes meaningful code or risk. Prefer the standard library.

### Could Have (Preferred)

- *RULE-201:* Prefer `let else` and `if let` for single-pattern matches; `match` when exhaustiveness helps.
- *RULE-202:* Prefer a clear name over a comment. Comments explain *why*, never *what*.
- *RULE-203:* Implement `From` / `TryFrom` for conversions instead of ad-hoc `to_x` functions. A lossy conversion is a named helper instead (`rules/code-quality.md`, RULE-003).

## Patterns & Anti-Patterns

### ✅ Do This

```rust
// During playback: log and carry on
if let Err(e) = player.seek(10.0) {
    report.error(&format!("seek failed: {e}"));
}

// SAFETY comment on every unsafe block
// SAFETY: `ctx` was created by mpv_render_context_create and is freed only in Drop.
unsafe { sys::mpv_render_context_report_swap(self.ctx) };
```

### ❌ Don't Do This

```rust
player.seek(10.0).unwrap();          // one bad file crashes the session
#![allow(clippy::all)]               // hides the next real warning
static mut LAST_INPUT: String = ...; // unsynchronised global state
```

## Decision Framework

*When rules conflict:*
1. Not crashing during playback wins over brevity.
2. Safety wins over performance unless the session report proves a problem.
3. The standard library wins over a new dependency when both are equally clear.

*When facing edge cases:*
- An FFI call that can fail: check its return code and turn it into a typed error.
- Code that runs once at startup may exit with a clear message instead of propagating.

## Exceptions & Waivers

*Valid reasons for exceptions:*
- FFI with libmpv or OpenGL, confined to the modules named in `rules/architecture.md`.
- Test code may use `unwrap` and `expect` freely.

*Process for exceptions:*
1. Put the reason on the same line or item (`reason = "..."` or `// SAFETY:`).
2. Mention the exception in the progress log entry.

## Quality Gates

- *Automated checks:* `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- *Code review focus:* `unwrap`/`expect` outside startup and tests; `unsafe` without `SAFETY:`; new crates without a reason.
- *Testing requirements:* error paths of the testable core have tests (see `rules/testing.md`).

## Related Rules

- rules/architecture.md - where `unsafe` and FFI are allowed
- rules/diagnostics.md - where handled errors are recorded
- rules/code-quality.md - the lint table, numeric conversions and size limits on top of these conventions

## References

- [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/) - API design conventions
- [Clippy lints](https://rust-lang.github.io/rust-clippy/) - lint reference

---

## TL;DR

*Key Principles:*
- Errors are explicit, and playback survives them.
- `unsafe` is isolated and justified.
- Standard library first, no async runtime.

*Critical Rules:*
- Must pass `cargo fmt --all --check` and Clippy with warnings as errors
- Must not `unwrap`, `expect` or `panic!` after startup outside tests
- Must write a `SAFETY:` comment on every `unsafe` block

*Quick Decision Guide:*
When in doubt: handle the error, log it to the report, and keep playing.
