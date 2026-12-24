# MobRust

Deterministic, headless Rust simulation core (`moba_core`) for an offline 2.5D Android MOBA targeting 10-15 minute matches, 10 distinct heroes across 5 classes, and hybrid AI/MLOps bot training.

## Architecture Overview

- **`moba_core/`**: Pure Rust simulation library (`rlib` + `cdylib`) with zero external dependencies for Milestone 0.
  - Fixed-timestep simulation clock (`60 Hz` Android default, `30 Hz` headless MLOps preset).
  - Strict 4-step resistance penetration and hyperbolic mitigation math.
  - Versioned binary save-state header (`moba_save_v2`) with schema hash and IEEE CRC32 validation for Android `lmkd` resilience.
- **`docs/balance-v0.2.md`**: Revised v0.2 hero roster balance, zero-mirror Physical/Magic split, Buy Anywhere cooldown guardrails, and save-state specification.
- **`.github/workflows/core-ci.yml`**: Lightweight CI running `cargo test` and `cargo clippy`.

## Android Compliance Guardrails (Target)

- Target API 36 (Android 16), 16 KB ELF page alignment (`arm64-v8a`), and strict memory headroom (<850 MB target on 4 GB RAM devices).
- Atomic mid-match snapshot persistence on `onPause()` / `onStop()`.

## Local Verification

```bash
cargo test --manifest-path moba_core/Cargo.toml -- --nocapture
cargo clippy --manifest-path moba_core/Cargo.toml --all-targets -- -D warnings
```
