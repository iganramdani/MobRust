# MobRust

Deterministic headless Rust simulation core (`moba_core`) for an offline 2.5D Android MOBA targeting 10-15 minute matches, 10 distinct heroes across 5 classes, and hybrid AI/MLOps pipelines.

## Architecture Principles

- **Decoupled Simulation Core (`moba_core`)**: Pure Rust headless simulation with fixed-timestep execution (60 Hz default for offline Android touch responsiveness; 30 Hz preset for headless MLOps rollouts).
- **Android 16 KB & Memory Guardrails**: Designed for `arm64-v8a` 16 KB ELF page alignment (NDK r28+), low-RAM resilience (<850 MB target on 4 GB RAM devices), and atomic `moba_save_v2` snapshots against Android `lmkd` eviction.
- **Deterministic Replay & Hybrid AI**: Separate deterministic simulation ticks from neural inference; record bot action decisions per tick for bit-exact replays while training policies offline on Kaggle.

## Repository Layout

- `moba_core/`: Headless Rust crate (`rlib` + `cdylib`) containing fixed timestep, `moba_save_v2` binary header + CRC32 validation, and 4-step penetration combat math.
- `docs/balance-v0.2.md`: Revised v0.2 10-hero roster balance, zero-mirror Physical/Magic split, Buy Anywhere guardrails, and save-state specification.

## Quick Verification

```bash
cargo test --manifest-path moba_core/Cargo.toml -- --nocapture
cargo clippy --manifest-path moba_core/Cargo.toml --all-targets -- -D warnings
```
