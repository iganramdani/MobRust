# Revised v0.2 Balance and Draft Specification (Offline 2.5D Rust MOBA)

This v0.2 specification closes three production blockers identified during initial architecture review while preserving the 10-15 minute match cadence, 5-class / 4-sector roster, and `moba_core` determinism contract:

1. **Zero-Mirror Damage Split**: Rebalances the 10-hero roster so every zero-mirror 5v5 draft carries meaningful Magic DPS and counter-itemization pressure.
2. **Buy Anywhere Guardrails**: Replaces unrestricted field purchasing with an out-of-combat and cooldown rule plus permanent-plating caps to prevent 4-minute snowball lockouts.
3. **Versioned Save-State Schema**: Defines an atomic binary snapshot header (`moba_save_v2`) covering ECS state, `GRU-128` hidden states, RNG seeds, and schema version validation against Android `lmkd` kills.

## 1. Roster Balance and Zero-Mirror Magic/Physical Split

| Hero | Class | Primary / Flex | v0.2 Damage Profile | Key v0.2 Adjustment |
| :--- | :--- | :--- | :--- | :--- |
| Balgor | Tank (Warden) | Bot Sup / Top | Magic / Mixed | Shield scales with bonus HP + Armor |
| Kragos | Tank (Vanguard) | Top / Jg / Sup | Magic / Mixed | R seismic wall uses dynamic obstacle layer |
| Valen | Fighter (Bruiser) | Top / Jg | Physical + True | R execution remains True; armor shred capped at 20% at 4 stacks |
| Kaelen | Fighter (Diver) | Jungle / Top | Physical + Hybrid | Third-hit passive adds minor bonus Magic proc on jungle monsters |
| Zyr | Assassin (Burst) | Mid / Jg | AP / Hybrid Burst | Shifts Q/R scaling to AP/Hybrid for Mid/Jg Magic threat |
| Nyx | Assassin (Hunter) | Jungle / Mid | Hybrid (AD + AP) | E and R gain AP ratios to balance Red-side damage types |
| Oris | Mage (Control) | Mid / Sup | Magic | Retains zone control and gravitational R |
| Lyra | Mage (Enchanter) | Bot Sup / Mid | Magic / Utility | Q poke ratio buffed modestly for meaningful AP contribution |
| Vexia | Ranged (Hyper-Carry) | Bot ADC | Physical + Crit | Preserves late-game attack-speed ramp |
| Dax | Ranged (Caster ADC) | Bot ADC / Mid / Jg | Hybrid (AD + AP) | Spellblade passive converts part of burst to Magic |

### Draft Parity Targets
- **Target Magic Share per Side**: `28%-45%` of total team damage.
- **Late-Game Burst Window**: `1.7-2.4s` TTK on Ranged targets to preserve mobile touch counterplay.
- **4-Step Penetration Order**: Flat Reduction -> Percentage Reduction -> Percentage Penetration -> Flat Penetration/Lethality (floor `0` except Flat Reduction).

## 2. Buy Anywhere Cooldowns and Anti-Snowball Economy

- **Out-of-Combat Gate**: Remote buying allowed only after `5.0s` without dealing or taking champion/turret damage.
- **Cooldown & Tier Split**:
  - **Components & Boots**: Remote buy allowed on a `35s` cooldown.
  - **Completed Core Items & Enchants**: Restricted to Fountain recall, or allowed remotely once every `120s` with a `4.0s` channel lock.
- **Permanent Plating Guardrails**:
  - Outer Turret: `5` plates (`100g` each; `500g` cap), armor bonus tapers after `6:00`.
  - Inner Turret: `3` plates (`90g` each), paired with Graceful Charity (`+2.0 g/s` from `3:00` for lowest-gold ally) and shutdown bounty scaling.

## 3. Versioned Save-State Schema (`moba_save_v2`)

- **Magic / Version**: `"MVB2"`, `u16 = 2`, explicit 62-byte little-endian header (`SaveHeader`).
- **Safety Checks**: Validates `core_schema_hash` (rejects incompatible ECS layouts cleanly) and IEEE 802.3 `CRC32` over the payload.
- **Atomic Write Protocol**: Write to `<cache>/save_v2.tmp`, `fsync`, rename to `save_v2.bin`; clear only on explicit match end or surrender.

## 4. Verification Gates

- **Determinism & Resume Gate**: Serialize and reload mid-fight at ticks `300`, `1800`, and `5400` on `arm64-v8a`.
- **Balance Gate (Headless CI / Kaggle)**: `1,000` smoke matches per PR and `5,000` release matches targeting `48%-52%` hero win rates, `11.5-13.5 min` median duration, and `<2%` timeouts.
