use crate::save::SaveHeader;
use crate::sim::FixedTimestep;

pub const MAX_ENTITIES: usize = 128;
pub const MAX_EVENTS: usize = 64;
pub const ENTITY_SNAPSHOT_BYTES: usize = 32;
pub const COMBAT_EVENT_BYTES: usize = 24;
/// Exact 5.50 KiB (5,632 bytes) bulk payload per tick:
/// 128 * 32B EntitySnapshot (4,096 B) + 64 * 24B CombatEvent (1,536 B).
pub const TICK_BULK_BYTES: usize =
    (MAX_ENTITIES * ENTITY_SNAPSHOT_BYTES) + (MAX_EVENTS * COMBAT_EVENT_BYTES);

pub const CORE_SCHEMA_HASH: u64 = 0x4D4F_4241_0002_0001;
pub const DEFAULT_BOT_COUNT: u8 = 9;
const HERO_MOVE_SPEED_UNITS_PER_SEC: f32 = 3.5;

/// Single entity state in the flat 2.5D logic plane (y = 0).
/// Strictly 32 bytes, naturally aligned, zero implicit padding.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EntitySnapshot {
    pub entity_id: u32,
    pub x: f32,
    pub z: f32,
    pub facing_rad: f32,
    pub hp: u16,
    pub max_hp: u16,
    pub resource: u16,
    pub max_resource: u16,
    pub kind: u8,
    pub team: u8,
    pub anim_state: u8,
    pub flags: u8,
    pub status_bits: u32,
}

impl EntitySnapshot {
    pub const BYTE_LEN: usize = ENTITY_SNAPSHOT_BYTES;
    pub const FLAG_ALIVE: u8 = 1 << 0;
    pub const FLAG_TELEPORTED: u8 = 1 << 1;
    pub const FLAG_VISIBLE: u8 = 1 << 2;
    pub const FLAG_CC_IMMUNE: u8 = 1 << 3;

    pub const KIND_HERO: u8 = 0;
    pub const KIND_MINION: u8 = 1;
    pub const KIND_MONSTER: u8 = 2;
    pub const KIND_STRUCTURE: u8 = 3;
    pub const KIND_PROJECTILE: u8 = 4;

    pub const TEAM_NEUTRAL: u8 = 0;
    pub const TEAM_BLUE: u8 = 1;
    pub const TEAM_RED: u8 = 2;

    pub fn write_le_bytes(&self, out: &mut [u8]) {
        debug_assert!(out.len() >= Self::BYTE_LEN);
        out[0..4].copy_from_slice(&self.entity_id.to_le_bytes());
        out[4..8].copy_from_slice(&self.x.to_le_bytes());
        out[8..12].copy_from_slice(&self.z.to_le_bytes());
        out[12..16].copy_from_slice(&self.facing_rad.to_le_bytes());
        out[16..18].copy_from_slice(&self.hp.to_le_bytes());
        out[18..20].copy_from_slice(&self.max_hp.to_le_bytes());
        out[20..22].copy_from_slice(&self.resource.to_le_bytes());
        out[22..24].copy_from_slice(&self.max_resource.to_le_bytes());
        out[24] = self.kind;
        out[25] = self.team;
        out[26] = self.anim_state;
        out[27] = self.flags;
        out[28..32].copy_from_slice(&self.status_bits.to_le_bytes());
    }

    pub fn from_le_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < Self::BYTE_LEN {
            return None;
        }
        Some(Self {
            entity_id: u32::from_le_bytes(bytes[0..4].try_into().unwrap()),
            x: f32::from_le_bytes(bytes[4..8].try_into().unwrap()),
            z: f32::from_le_bytes(bytes[8..12].try_into().unwrap()),
            facing_rad: f32::from_le_bytes(bytes[12..16].try_into().unwrap()),
            hp: u16::from_le_bytes([bytes[16], bytes[17]]),
            max_hp: u16::from_le_bytes([bytes[18], bytes[19]]),
            resource: u16::from_le_bytes([bytes[20], bytes[21]]),
            max_resource: u16::from_le_bytes([bytes[22], bytes[23]]),
            kind: bytes[24],
            team: bytes[25],
            anim_state: bytes[26],
            flags: bytes[27],
            status_bits: u32::from_le_bytes(bytes[28..32].try_into().unwrap()),
        })
    }
}

/// Combat / VFX / audio event entry in the tick ring buffer.
/// Strictly 24 bytes, naturally aligned, zero implicit padding.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CombatEvent {
    pub tick: u32,
    pub source_id: u32,
    pub target_id: u32,
    pub value: f32,
    pub x: f32,
    pub event_kind: u8,
    pub damage_type: u8,
    pub flags: u16,
}

impl CombatEvent {
    pub const BYTE_LEN: usize = COMBAT_EVENT_BYTES;
    pub const KIND_NONE: u8 = 0;
    pub const KIND_DAMAGE: u8 = 1;
    pub const KIND_HEAL: u8 = 2;
    pub const KIND_KILL: u8 = 3;
    pub const KIND_SKILL_CAST: u8 = 4;
    pub const KIND_GOLD_GAIN: u8 = 5;
    pub const KIND_OBJECTIVE_TAKEN: u8 = 6;

    pub const FLAG_CRIT: u16 = 1 << 0;
    pub const FLAG_LAST_HIT: u16 = 1 << 1;
    pub const FLAG_HAPTIC: u16 = 1 << 2;

    pub fn write_le_bytes(&self, out: &mut [u8]) {
        debug_assert!(out.len() >= Self::BYTE_LEN);
        out[0..4].copy_from_slice(&self.tick.to_le_bytes());
        out[4..8].copy_from_slice(&self.source_id.to_le_bytes());
        out[8..12].copy_from_slice(&self.target_id.to_le_bytes());
        out[12..16].copy_from_slice(&self.value.to_le_bytes());
        out[16..20].copy_from_slice(&self.x.to_le_bytes());
        out[20] = self.event_kind;
        out[21] = self.damage_type;
        out[22..24].copy_from_slice(&self.flags.to_le_bytes());
    }

    pub fn from_le_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < Self::BYTE_LEN {
            return None;
        }
        Some(Self {
            tick: u32::from_le_bytes(bytes[0..4].try_into().unwrap()),
            source_id: u32::from_le_bytes(bytes[4..8].try_into().unwrap()),
            target_id: u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
            value: f32::from_le_bytes(bytes[12..16].try_into().unwrap()),
            x: f32::from_le_bytes(bytes[16..20].try_into().unwrap()),
            event_kind: bytes[20],
            damage_type: bytes[21],
            flags: u16::from_le_bytes([bytes[22], bytes[23]]),
        })
    }
}

/// Bulk render/event buffer transferred once per tick across FFI (5,632 bytes = 5.50 KiB).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct TickBulkBuffer {
    pub entities: [EntitySnapshot; MAX_ENTITIES],
    pub events: [CombatEvent; MAX_EVENTS],
}

impl Default for TickBulkBuffer {
    fn default() -> Self {
        Self {
            entities: [EntitySnapshot::default(); MAX_ENTITIES],
            events: [CombatEvent::default(); MAX_EVENTS],
        }
    }
}

impl TickBulkBuffer {
    pub fn write_le_bytes(&self, out: &mut [u8]) -> bool {
        if out.len() < TICK_BULK_BYTES {
            return false;
        }
        let mut offset = 0;
        for entity in &self.entities {
            entity.write_le_bytes(&mut out[offset..offset + ENTITY_SNAPSHOT_BYTES]);
            offset += ENTITY_SNAPSHOT_BYTES;
        }
        for event in &self.events {
            event.write_le_bytes(&mut out[offset..offset + COMBAT_EVENT_BYTES]);
            offset += COMBAT_EVENT_BYTES;
        }
        true
    }
}

/// Single-struct player input sent across FFI once per frame (32 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerInput {
    pub move_x: f32,
    pub move_z: f32,
    pub aim_x: f32,
    pub aim_z: f32,
    pub locked_target_id: u32,
    pub buttons_latched: u32,
    pub ping_kind: u8,
    pub target_filter: u8,
    pub reserved: u16,
    pub client_seq: u32,
}

impl PlayerInput {
    pub const BTN_ATTACK: u32 = 1 << 0;
    pub const BTN_MINION_LOCK: u32 = 1 << 1;
    pub const BTN_TURRET_LOCK: u32 = 1 << 2;
    pub const BTN_SKILL_Q: u32 = 1 << 3;
    pub const BTN_SKILL_W: u32 = 1 << 4;
    pub const BTN_SKILL_E: u32 = 1 << 5;
    pub const BTN_SKILL_R: u32 = 1 << 6;
}

/// Per-frame metadata returned alongside the 5.50 KiB bulk buffer (24 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TickMeta {
    pub tick: u32,
    pub match_time_ms: u32,
    pub steps_ran: u32,
    pub alpha: f32,
    pub entity_count: u16,
    pub event_count: u16,
    pub status_code: i32,
}

/// Stateful deterministic simulation session held behind an opaque pointer across FFI.
#[derive(Debug)]
pub struct MobaSession {
    clock: FixedTimestep,
    bulk: TickBulkBuffer,
    entity_count: u16,
    event_count: u16,
    schema_hash: u64,
}

impl MobaSession {
    pub fn new(hz: u32) -> Option<Self> {
        if hz == 0 {
            return None;
        }
        let mut bulk = TickBulkBuffer::default();
        // Spawn default player hero in slot 0 for Milestone 1 vertical-slice verification.
        bulk.entities[0] = EntitySnapshot {
            entity_id: 1,
            x: 0.0,
            z: 0.0,
            facing_rad: 0.0,
            hp: 600,
            max_hp: 600,
            resource: 300,
            max_resource: 300,
            kind: EntitySnapshot::KIND_HERO,
            team: EntitySnapshot::TEAM_BLUE,
            anim_state: 0,
            flags: EntitySnapshot::FLAG_ALIVE | EntitySnapshot::FLAG_VISIBLE,
            status_bits: 0,
        };

        Some(Self {
            clock: FixedTimestep::with_hz(hz, 4),
            bulk,
            entity_count: 1,
            event_count: 0,
            schema_hash: CORE_SCHEMA_HASH,
        })
    }

    pub fn step_frame(&mut self, frame_dt_sec: f64, input: &PlayerInput) -> TickMeta {
        let step_res = self.clock.advance(frame_dt_sec);
        let dt_sec = self.clock.dt_sec() as f32;

        if step_res.steps_to_run > 0 {
            self.event_count = 0;
            self.bulk.events = [CombatEvent::default(); MAX_EVENTS];

            let mut latched = input.buttons_latched;
            let raw_x = if input.move_x.is_finite() { input.move_x } else { 0.0 };
            let raw_z = if input.move_z.is_finite() { input.move_z } else { 0.0 };
            let mag = (raw_x * raw_x + raw_z * raw_z).sqrt();
            let (dir_x, dir_z) = if mag > 1.0 {
                (raw_x / mag, raw_z / mag)
            } else {
                (raw_x, raw_z)
            };

            for step_idx in 0..step_res.steps_to_run {
                let hero = &mut self.bulk.entities[0];
                hero.flags &= !EntitySnapshot::FLAG_TELEPORTED;

                if mag > 1e-4 {
                    hero.x += dir_x * HERO_MOVE_SPEED_UNITS_PER_SEC * dt_sec;
                    hero.z += dir_z * HERO_MOVE_SPEED_UNITS_PER_SEC * dt_sec;
                    hero.facing_rad = dir_z.atan2(dir_x);
                    hero.anim_state = 1; // moving
                } else {
                    hero.anim_state = 0; // idle
                }

                // Consume latched input exactly once on the first simulation step.
                if step_idx == 0 && latched != 0 {
                    let event_slot = usize::from(self.event_count);
                    if event_slot < MAX_EVENTS {
                        self.bulk.events[event_slot] = CombatEvent {
                            tick: self.clock.tick(),
                            source_id: hero.entity_id,
                            target_id: input.locked_target_id,
                            value: 0.0,
                            x: hero.x,
                            event_kind: CombatEvent::KIND_SKILL_CAST,
                            damage_type: 0,
                            flags: CombatEvent::FLAG_HAPTIC,
                        };
                        self.event_count += 1;
                    }
                    latched = 0;
                }
            }
        }

        TickMeta {
            tick: step_res.current_tick,
            match_time_ms: self.clock.match_time_ms(),
            steps_ran: step_res.steps_to_run,
            alpha: step_res.alpha,
            entity_count: self.entity_count,
            event_count: self.event_count,
            status_code: 0,
        }
    }

    pub fn write_bulk_le_bytes(&self, out: &mut [u8]) -> bool {
        self.bulk.write_le_bytes(out)
    }

    pub fn build_save_header(
        &self,
        prng_state: [u8; 32],
        payload: &[u8],
        flags: u8,
    ) -> SaveHeader {
        SaveHeader::new(
            self.schema_hash,
            self.clock.tick(),
            self.clock.match_time_ms(),
            prng_state,
            self.entity_count,
            DEFAULT_BOT_COUNT,
            flags,
            payload,
        )
    }
}

#[cfg(test)]
mod tests {
    use core::mem::{align_of, size_of};

    use super::{
        CombatEvent, EntitySnapshot, MobaSession, PlayerInput, TickBulkBuffer, TickMeta,
        COMBAT_EVENT_BYTES, ENTITY_SNAPSHOT_BYTES, TICK_BULK_BYTES,
    };

    #[test]
    fn c_abi_struct_sizes_match_exact_contract() {
        assert_eq!(size_of::<EntitySnapshot>(), ENTITY_SNAPSHOT_BYTES);
        assert_eq!(size_of::<EntitySnapshot>(), 32);
        assert_eq!(align_of::<EntitySnapshot>(), 4);

        assert_eq!(size_of::<CombatEvent>(), COMBAT_EVENT_BYTES);
        assert_eq!(size_of::<CombatEvent>(), 24);
        assert_eq!(align_of::<CombatEvent>(), 4);

        assert_eq!(size_of::<TickBulkBuffer>(), TICK_BULK_BYTES);
        assert_eq!(size_of::<TickBulkBuffer>(), 5_632);

        assert_eq!(size_of::<PlayerInput>(), 32);
        assert_eq!(size_of::<TickMeta>(), 24);
    }

    #[test]
    fn snapshot_and_event_le_roundtrip() {
        let mut session = MobaSession::new(60).expect("60 Hz session must succeed");
        let input = PlayerInput {
            move_x: 1.0,
            move_z: 0.0,
            locked_target_id: 99,
            buttons_latched: PlayerInput::BTN_SKILL_Q,
            ..Default::default()
        };

        let meta = session.step_frame(1.0 / 60.0, &input);
        assert_eq!(meta.steps_ran, 1);
        assert_eq!(meta.entity_count, 1);
        assert_eq!(meta.event_count, 1);

        let mut bytes = [0_u8; TICK_BULK_BYTES];
        assert!(session.write_bulk_le_bytes(&mut bytes));

        let decoded_hero = EntitySnapshot::from_le_bytes(&bytes[0..32]).unwrap();
        assert_eq!(decoded_hero.entity_id, 1);
        assert!(decoded_hero.x > 0.0);
        assert_eq!(decoded_hero.anim_state, 1);

        let ev_offset = 128 * 32;
        let decoded_ev = CombatEvent::from_le_bytes(&bytes[ev_offset..ev_offset + 24]).unwrap();
        assert_eq!(decoded_ev.event_kind, CombatEvent::KIND_SKILL_CAST);
        assert_eq!(decoded_ev.target_id, 99);
    }
}
