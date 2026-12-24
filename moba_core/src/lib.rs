#![forbid(unsafe_code)]

pub mod sim {
    /// Fixed-timestep accumulator with spiral-of-death clamping.
    #[derive(Clone, Copy, Debug)]
    pub struct FixedTimestep {
        dt_sec: f64,
        dt_ms: u32,
        accumulator_sec: f64,
        max_steps_per_frame: u32,
        tick: u32,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct StepResult {
        pub steps_to_run: u32,
        pub alpha: f32,
        pub current_tick: u32,
    }

    impl FixedTimestep {
        /// Default 60 Hz for offline Android play (lower touch-to-photon latency).
        pub fn new_60hz() -> Self {
            Self::with_hz(60, 4)
        }

        /// 30 Hz preset for fast headless MLOps simulation.
        pub fn new_30hz() -> Self {
            Self::with_hz(30, 4)
        }

        pub fn with_hz(hz: u32, max_steps_per_frame: u32) -> Self {
            assert!(hz > 0, "tick rate must be positive");
            assert!(
                max_steps_per_frame > 0,
                "max_steps_per_frame must be positive"
            );
            Self {
                dt_sec: 1.0 / f64::from(hz),
                dt_ms: (1000 / hz).max(1),
                accumulator_sec: 0.0,
                max_steps_per_frame,
                tick: 0,
            }
        }

        pub fn dt_sec(&self) -> f64 {
            self.dt_sec
        }

        pub fn dt_ms(&self) -> u32 {
            self.dt_ms
        }

        pub fn tick(&self) -> u32 {
            self.tick
        }

        pub fn match_time_ms(&self) -> u32 {
            self.tick.saturating_mul(self.dt_ms)
        }

        /// Advances the accumulator using frame delta time in seconds.
        /// Clamps large frame spikes to avoid spiral-of-death catch-up loops.
        pub fn advance(&mut self, frame_dt_sec: f64) -> StepResult {
            let clamped_dt = if frame_dt_sec.is_finite() && frame_dt_sec > 0.0 {
                frame_dt_sec.min(self.dt_sec * f64::from(self.max_steps_per_frame))
            } else {
                0.0
            };

            self.accumulator_sec += clamped_dt;

            let mut steps = 0_u32;
            while self.accumulator_sec >= self.dt_sec && steps < self.max_steps_per_frame {
                self.accumulator_sec -= self.dt_sec;
                self.tick = self.tick.saturating_add(1);
                steps += 1;
            }

            let alpha = (self.accumulator_sec / self.dt_sec).clamp(0.0, 1.0) as f32;
            StepResult {
                steps_to_run: steps,
                alpha,
                current_tick: self.tick,
            }
        }
    }
}

pub mod save {
    pub const SAVE_MAGIC: [u8; 4] = *b"MVB2";
    pub const SAVE_VERSION: u16 = 2;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum SaveError {
        BufferTooShort,
        InvalidMagic,
        UnsupportedVersion(u16),
        SchemaMismatch { expected: u64, found: u64 },
        ChecksumMismatch { expected: u32, found: u32 },
    }

    /// Snapshot metadata fields grouped to keep constructors concise.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct SaveMetadata {
        pub core_schema_hash: u64,
        pub tick: u32,
        pub match_time_ms: u32,
        pub prng_state: [u8; 32],
        pub entity_count: u16,
        pub bot_count: u8,
        pub flags: u8,
    }

    /// Versioned binary header for atomic mid-match snapshots (moba_save_v2).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct SaveHeader {
        pub magic: [u8; 4],
        pub version: u16,
        pub core_schema_hash: u64,
        pub tick: u32,
        pub match_time_ms: u32,
        pub prng_state: [u8; 32],
        pub entity_count: u16,
        pub bot_count: u8,
        pub flags: u8,
        pub payload_crc32: u32,
    }

    impl SaveHeader {
        pub const BYTE_LEN: usize = 62;
        pub const FLAG_PAUSED: u8 = 1 << 0;
        pub const FLAG_MIRROR_CAMERA: u8 = 1 << 1;

        pub fn new(meta: SaveMetadata, payload: &[u8]) -> Self {
            Self {
                magic: SAVE_MAGIC,
                version: SAVE_VERSION,
                core_schema_hash: meta.core_schema_hash,
                tick: meta.tick,
                match_time_ms: meta.match_time_ms,
                prng_state: meta.prng_state,
                entity_count: meta.entity_count,
                bot_count: meta.bot_count,
                flags: meta.flags,
                payload_crc32: crc32_ieee(payload),
            }
        }

        pub fn to_le_bytes(&self) -> [u8; Self::BYTE_LEN] {
            let mut out = [0_u8; Self::BYTE_LEN];
            out[0..4].copy_from_slice(&self.magic);
            out[4..6].copy_from_slice(&self.version.to_le_bytes());
            out[6..14].copy_from_slice(&self.core_schema_hash.to_le_bytes());
            out[14..18].copy_from_slice(&self.tick.to_le_bytes());
            out[18..22].copy_from_slice(&self.match_time_ms.to_le_bytes());
            out[22..54].copy_from_slice(&self.prng_state);
            out[54..56].copy_from_slice(&self.entity_count.to_le_bytes());
            out[56] = self.bot_count;
            out[57] = self.flags;
            out[58..62].copy_from_slice(&self.payload_crc32.to_le_bytes());
            out
        }

        pub fn from_le_bytes(bytes: &[u8]) -> Result<Self, SaveError> {
            if bytes.len() < Self::BYTE_LEN {
                return Err(SaveError::BufferTooShort);
            }

            let mut magic = [0_u8; 4];
            magic.copy_from_slice(&bytes[0..4]);
            if magic != SAVE_MAGIC {
                return Err(SaveError::InvalidMagic);
            }

            let version = u16::from_le_bytes([bytes[4], bytes[5]]);
            if version != SAVE_VERSION {
                return Err(SaveError::UnsupportedVersion(version));
            }

            let core_schema_hash = u64::from_le_bytes(bytes[6..14].try_into().unwrap());
            let tick = u32::from_le_bytes(bytes[14..18].try_into().unwrap());
            let match_time_ms = u32::from_le_bytes(bytes[18..22].try_into().unwrap());

            let mut prng_state = [0_u8; 32];
            prng_state.copy_from_slice(&bytes[22..54]);

            let entity_count = u16::from_le_bytes([bytes[54], bytes[55]]);
            let bot_count = bytes[56];
            let flags = bytes[57];
            let payload_crc32 = u32::from_le_bytes(bytes[58..62].try_into().unwrap());

            Ok(Self {
                magic,
                version,
                core_schema_hash,
                tick,
                match_time_ms,
                prng_state,
                entity_count,
                bot_count,
                flags,
                payload_crc32,
            })
        }

        pub fn validate(&self, expected_schema_hash: u64, payload: &[u8]) -> Result<(), SaveError> {
            if self.core_schema_hash != expected_schema_hash {
                return Err(SaveError::SchemaMismatch {
                    expected: expected_schema_hash,
                    found: self.core_schema_hash,
                });
            }
            let actual_crc = crc32_ieee(payload);
            if self.payload_crc32 != actual_crc {
                return Err(SaveError::ChecksumMismatch {
                    expected: self.payload_crc32,
                    found: actual_crc,
                });
            }
            Ok(())
        }
    }

    /// Zero-dependency IEEE 802.3 CRC32 for snapshot payload integrity.
    pub fn crc32_ieee(data: &[u8]) -> u32 {
        let mut crc: u32 = 0xFFFF_FFFF;
        for &byte in data {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }
}

pub mod combat {
    /// Four-step penetration profile for physical or magic damage.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Penetration {
        /// Step 1: Flat resistance reduction (can push effective resistance below 0).
        pub flat_reduction: f32,
        /// Step 2: Percentage resistance reduction in [0.0, 1.0] (applies only if resist > 0).
        pub pct_reduction: f32,
        /// Step 3: Percentage penetration in [0.0, 1.0] (applies only if resist > 0).
        pub pct_penetration: f32,
        /// Step 4: Flat penetration / lethality (applies only if resist > 0, floored at 0).
        pub flat_penetration: f32,
    }

    /// Computes effective resistance following the strict 4-step MOBA penetration order.
    pub fn effective_resistance(base_resist: f32, pen: Penetration) -> f32 {
        let flat_red = pen.flat_reduction.max(0.0);
        let pct_red = pen.pct_reduction.clamp(0.0, 1.0);
        let pct_pen = pen.pct_penetration.clamp(0.0, 1.0);
        let flat_pen = pen.flat_penetration.max(0.0);

        // Step 1: Flat reduction (only step allowed to go below zero).
        let mut r = base_resist - flat_red;

        // Steps 2-4 only apply when resistance is still positive.
        if r > 0.0 {
            r *= 1.0 - pct_red;
            r *= 1.0 - pct_pen;
            r = (r - flat_pen).max(0.0);
        }

        r
    }

    /// Hyperbolic damage multiplier: +1 resistance = +1% effective HP linearly.
    pub fn damage_multiplier(effective_resist: f32) -> f32 {
        if effective_resist >= 0.0 {
            100.0 / (100.0 + effective_resist)
        } else {
            2.0 - (100.0 / (100.0 - effective_resist))
        }
    }

    /// Applies 4-step penetration and hyperbolic mitigation to raw damage.
    pub fn apply_mitigated_damage(raw_damage: f32, base_resist: f32, pen: Penetration) -> f32 {
        if raw_damage <= 0.0 {
            return 0.0;
        }
        let r_eff = effective_resistance(base_resist, pen);
        raw_damage * damage_multiplier(r_eff)
    }
}

#[cfg(test)]
mod tests {
    use super::combat::{
        apply_mitigated_damage, damage_multiplier, effective_resistance, Penetration,
    };
    use super::save::{SaveError, SaveHeader, SaveMetadata};
    use super::sim::FixedTimestep;

    #[test]
    fn fixed_timestep_clamps_spike_and_tracks_alpha() {
        let mut clock = FixedTimestep::new_60hz();
        // Simulate a 1-second stutter; must clamp to max 4 steps.
        let res = clock.advance(1.0);
        assert_eq!(res.steps_to_run, 4);
        assert_eq!(res.current_tick, 4);
        assert!((0.0..=1.0).contains(&res.alpha));
    }

    #[test]
    fn save_header_roundtrip_and_integrity_checks() {
        let schema_hash = 0xCAFE_BABE_1234_5678_u64;
        let payload = b"ecs_snapshot_bytes_v2";
        let header = SaveHeader::new(
            SaveMetadata {
                core_schema_hash: schema_hash,
                tick: 1800,
                match_time_ms: 30_000,
                prng_state: [7_u8; 32],
                entity_count: 128,
                bot_count: 9,
                flags: SaveHeader::FLAG_PAUSED,
            },
            payload,
        );

        let raw = header.to_le_bytes();
        let decoded = SaveHeader::from_le_bytes(&raw).expect("header decode should succeed");
        assert_eq!(decoded, header);
        assert!(decoded.validate(schema_hash, payload).is_ok());

        let corrupt = b"ecs_snapshot_bytes_vX";
        assert!(matches!(
            decoded.validate(schema_hash, corrupt),
            Err(SaveError::ChecksumMismatch { .. })
        ));
        assert!(matches!(
            decoded.validate(schema_hash ^ 1, payload),
            Err(SaveError::SchemaMismatch { .. })
        ));
    }

    #[test]
    fn four_step_penetration_matches_carry_and_tank_crossover() {
        let flat_pen = Penetration {
            flat_penetration: 30.0,
            ..Default::default()
        };
        let pct_pen = Penetration {
            pct_penetration: 0.35,
            ..Default::default()
        };

        // Against 65 Armor Carry: Flat Pen (74.07%) beats % Pen (70.30%).
        let carry_flat = damage_multiplier(effective_resistance(65.0, flat_pen));
        let carry_pct = damage_multiplier(effective_resistance(65.0, pct_pen));
        assert!((carry_flat - 0.7407407).abs() < 1e-4);
        assert!((carry_pct - 0.7029877).abs() < 1e-4);
        assert!(carry_flat > carry_pct);

        // Against 220 Armor Tank: % Pen (41.15%) beats Flat Pen (34.48%).
        let tank_pct = damage_multiplier(effective_resistance(220.0, pct_pen));
        let tank_flat = damage_multiplier(effective_resistance(220.0, flat_pen));
        assert!((tank_pct - 0.4115226).abs() < 1e-4);
        assert!((tank_flat - 0.3448276).abs() < 1e-4);
        assert!(tank_pct > tank_flat);
    }

    #[test]
    fn negative_armor_only_from_flat_reduction() {
        let pen = Penetration {
            flat_reduction: 30.0,
            pct_penetration: 0.35,
            flat_penetration: 20.0,
            ..Default::default()
        };
        // 10 - 30 = -20; % pen and flat pen must not push it further below -20.
        let r_eff = effective_resistance(10.0, pen);
        assert!((r_eff + 20.0).abs() < 1e-5);

        let dmg = apply_mitigated_damage(100.0, 10.0, pen);
        assert!((dmg - 116.66666).abs() < 1e-3);
    }
}
