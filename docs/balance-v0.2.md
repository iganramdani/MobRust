# Balance and Draft Specification (v0.2)

This specification defines the v0.2 guardrails for the 10-hero offline 2.5D Rust MOBA:

1. **Zero-Mirror Damage Split**: Rebalances the 10-hero roster so every zero-mirror 5v5 draft maintains 28%-45% Magic damage share per side instead of collapsing into a 93%+ Physical team.
2. **Buy Anywhere Guardrails**: Replaces unrestricted field purchasing with an out-of-combat + cooldown rule to prevent unrecoverable 4-minute snowball states.
3. **Versioned Save-State Schema (`moba_save_v2`)**: Defines an atomic, little-endian binary snapshot header with schema hash and IEEE 802.3 CRC32 verification to survive Android `lmkd` background kills.

## 1. Roster Balance (10 Heroes, 5 Classes)

| Hero | Class | Primary / Flex | v0.2 Damage Profile | Key v0.2 Adjustment |
| :--- | :--- | :--- | :--- | :--- |
| Balgor | Tank (Warden) | Bot Sup / Top | Magic / Mixed | Shield scales with bonus HP and Armor. |
| Kragos | Tank (Vanguard) | Top / Jg / Sup | Magic / Mixed | Ultimate seismic wall uses dynamic obstacle layer. |
| Valen | Fighter (Bruiser) | Top / Jg | Physical + True | Execution remains True; armor shred capped at 20% at 4 stacks. |
| Kaelen | Fighter (Diver) | Jungle / Top | Physical + Hybrid | Third-hit passive adds minor Magic proc on jungle monsters. |
| Zyr | Assassin (Burst) | Mid / Jg | AP / Hybrid Burst | Shifts Q/R scaling to AP/Hybrid for Mid/Jg Magic threat. |
| Nyx | Assassin (Hunter) | Jungle / Mid | Hybrid (AD + AP) | E and R gain AP ratios to balance zero-mirror Red drafts. |
| Oris | Mage (Control) | Mid / Sup | Magic | Retains zone-control and gravitational ultimate. |
| Lyra | Mage (Enchanter) | Bot Sup / Mid | Magic / Utility | Q poke ratio buffed modestly for meaningful support Magic output. |
| Vexia | Ranged (Hyper-Carry) | Bot ADC | Physical + Crit | Preserves late-game attack-speed ramp. |
| Dax | Ranged (Caster ADC) | Bot ADC / Mid / Jg | Hybrid (AD + AP) | Spellblade passive converts part of burst to Magic damage. |

### Combat Targets

- **Target Magic Share per Side**: `28%-45%` of total team damage in zero-mirror 5v5 drafts.
- **Late-Game Burst Window**: `1.7-2.4s` TTK against Ranged carries to preserve mobile touch reaction windows for Stasis/Flash/dash cancels.
- **4-Step Penetration Order**: Flat Reduction (only step allowed below 0) -> % Reduction -> % Penetration -> Flat Penetration/Lethality (floored at 0).

## 2. Buy Anywhere Cooldowns & Anti-Snowball Economy

- **Out-of-Combat Gate**: Remote purchasing unlocks after `5.0s` without dealing or taking champion/turret damage.
- **Components & Boots**: Allowed remotely on a `35s` cooldown.
- **Completed Core Items & Enchants**: Restricted to Fountain recall, or allowed remotely once every `120s` with a `4.0s` channel lock.
- **Permanent Turret Plating**:
  - Outer Turret: `5` plates (`100g` each; `500g` total cap), armor bonus tapers after `6:00`.
  - Inner Turret: `3` plates (`90g` each), paired with Graceful Charity (`+2.0 g/s` from `3:00` for lowest-gold ally) and shutdown bounty scaling.

## 3. Versioned Save-State Schema (`moba_save_v2`)

- **Magic**: `MVB2` (4 bytes)
- **Version**: `2` (`u16`, little-endian)
- **Header Size**: `62` bytes explicit little-endian encoding (no struct padding UB)
- **Integrity**: `core_schema_hash` (`u64`) rejects mismatched patch layouts cleanly; `payload_crc32` (`u32`) validates ECS + Fog/Nav + 9-bot `GRU-128` payload integrity.
- **Atomic Write Protocol**: Write to `<cache>/save_v2.tmp` -> `fsync` -> atomic rename to `save_v2.bin` on `onPause()` / `onStop()`.

## 4. Verification Gates

- **Determinism & Resume Gate**: Serialize/reload mid-match at ticks `300`, `1800`, and `5400` on `arm64-v8a` with zero panic.
- **Balance Gate (Headless CI / Kaggle)**: `1,000` smoke matches per PR and `5,000` release matches targeting `48%-52%` hero win rates, `11.5-13.5 min` median duration, and `<2%` timeouts.
