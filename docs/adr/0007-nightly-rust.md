# 7. Nightly Rust

Status: accepted

## Context

The user interface is built with GPUI, Zed's UI framework. The current release, `gpui` 0.3.0, uses `str::trim_prefix`, which is an unstable library feature in the current stable compiler (1.99.1), so it does not build there. The previous release, 0.2.2, builds on stable but has a different and older interface, and lacks the system notification API and the menu-bar-only mode that the application needs.

A Rust toolchain applies to a whole workspace. The core, which is platform independent, builds and passes its tests on both stable and nightly.

## Decision

**The whole repository builds with nightly Rust.** `rust-toolchain.toml` at the root selects the `nightly` channel, so every cargo command in the repository uses it, for the core as well as the application.

**The core is kept free of nightly-only features.** It does not use unstable features, so it still builds on stable. Going back to stable, once GPUI builds there, then only means changing `rust-toolchain.toml`.

## Alternatives considered

- **Stable Rust with `gpui` 0.2.2.** Rejected. It is the older interface, and would have to be rewritten against 0.3 later, and it has no notification API or menu-bar-only mode.
- **Nightly for the application only, stable for the core.** Rejected. One workspace uses one compiler, so it would need separate workspaces or toolchain overrides for each crate, for no real gain since the core builds on both.
- **A fork of GPUI.** Rejected. It would tie the project to someone else's maintenance for a problem that goes away when the compiler feature stabilises.

## Consequences

- Contributors need nightly Rust, with `rustfmt` and `clippy`, as the README says.
- Builds follow the latest nightly, so a nightly regression can break them. Pinning a dated nightly, and the `gpui` version exactly, would avoid that, and should be done when the application crate is added.
- Formatting and lints are checked with whichever toolchain has the components, until nightly has them.
- When GPUI builds on stable, the core is already ready to move back.
