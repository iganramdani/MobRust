#![allow(unsafe_code)]

use crate::save::SaveHeader;
use crate::snapshot::{MobaSession, PlayerInput, TickMeta, TICK_BULK_BYTES};

pub const FFI_OK: i32 = 0;
pub const FFI_ERR_NULL_PTR: i32 = -1;
pub const FFI_ERR_BUFFER_TOO_SMALL: i32 = -2;

/// Returns the exact required byte length of the per-tick bulk buffer (5,632 bytes = 5.50 KiB).
#[no_mangle]
pub extern "C" fn moba_tick_bulk_byte_len() -> usize {
    TICK_BULK_BYTES
}

/// Allocates a new simulation session at the requested tick rate (e.g., 60 for Android, 30 for MLOps).
/// Returns null if `hz == 0`.
#[no_mangle]
pub extern "C" fn moba_session_create(hz: u32) -> *mut MobaSession {
    match MobaSession::new(hz) {
        Some(session) => Box::into_raw(Box::new(session)),
        None => core::ptr::null_mut(),
    }
}

/// Frees a session created by `moba_session_create`. Passing null is a safe no-op.
///
/// # Safety
/// `session` must either be null or a valid pointer previously returned by `moba_session_create`
/// that has not already been destroyed.
#[no_mangle]
pub unsafe extern "C" fn moba_session_destroy(session: *mut MobaSession) {
    if !session.is_null() {
        drop(Box::from_raw(session));
    }
}

/// Steps the simulation once per frame and writes the 5,632-byte little-endian bulk snapshot
/// into `out_buf`, along with frame metadata into `out_meta`.
///
/// # Safety
/// - `session` must be a valid, uniquely-accessed pointer from `moba_session_create`.
/// - `input` must point to a valid `PlayerInput`.
/// - `out_buf` must be valid for writes of at least `out_buf_len` bytes (`>= 5632`).
/// - `out_meta` must point to a valid writable `TickMeta`.
#[no_mangle]
pub unsafe extern "C" fn moba_step_frame(
    session: *mut MobaSession,
    frame_dt_sec: f64,
    input: *const PlayerInput,
    out_buf: *mut u8,
    out_buf_len: usize,
    out_meta: *mut TickMeta,
) -> i32 {
    if session.is_null() || input.is_null() || out_buf.is_null() || out_meta.is_null() {
        return FFI_ERR_NULL_PTR;
    }
    if out_buf_len < TICK_BULK_BYTES {
        return FFI_ERR_BUFFER_TOO_SMALL;
    }

    let sess = &mut *session;
    let inp = &*input;
    let meta = sess.step_frame(frame_dt_sec, inp);
    let dst = core::slice::from_raw_parts_mut(out_buf, out_buf_len);

    if !sess.write_bulk_le_bytes(dst) {
        return FFI_ERR_BUFFER_TOO_SMALL;
    }

    *out_meta = meta;
    FFI_OK
}

/// Serializes the 62-byte `moba_save_v2` `SaveHeader` for Android `onPause`/`onStop` persistence.
///
/// # Safety
/// - `session` must be a valid pointer from `moba_session_create`.
/// - `prng_state` must point to 32 readable bytes.
/// - `payload` must point to `payload_len` readable bytes when `payload_len > 0`.
/// - `out_header` must be valid for writes of at least `out_header_len` bytes (`>= 62`).
#[no_mangle]
pub unsafe extern "C" fn moba_write_save_header(
    session: *const MobaSession,
    prng_state: *const u8,
    payload: *const u8,
    payload_len: usize,
    flags: u8,
    out_header: *mut u8,
    out_header_len: usize,
) -> i32 {
    if session.is_null() || prng_state.is_null() || out_header.is_null() {
        return FFI_ERR_NULL_PTR;
    }
    if payload_len > 0 && payload.is_null() {
        return FFI_ERR_NULL_PTR;
    }
    if out_header_len < SaveHeader::BYTE_LEN {
        return FFI_ERR_BUFFER_TOO_SMALL;
    }

    let sess = &*session;
    let mut prng = [0_u8; 32];
    prng.copy_from_slice(core::slice::from_raw_parts(prng_state, 32));

    let payload_slice = if payload_len == 0 {
        &[]
    } else {
        core::slice::from_raw_parts(payload, payload_len)
    };

    let header = sess.build_save_header(prng, payload_slice, flags);
    let raw = header.to_le_bytes();
    let dst = core::slice::from_raw_parts_mut(out_header, SaveHeader::BYTE_LEN);
    dst.copy_from_slice(&raw);

    FFI_OK
}

#[cfg(test)]
mod tests {
    use super::{
        moba_session_create, moba_session_destroy, moba_step_frame, moba_tick_bulk_byte_len,
        moba_write_save_header, FFI_ERR_BUFFER_TOO_SMALL, FFI_ERR_NULL_PTR, FFI_OK,
    };
    use crate::save::SaveHeader;
    use crate::snapshot::{
        CombatEvent, EntitySnapshot, PlayerInput, TickMeta, CORE_SCHEMA_HASH, TICK_BULK_BYTES,
    };

    #[test]
    fn ffi_rejects_invalid_args_cleanly() {
        assert_eq!(moba_tick_bulk_byte_len(), 5_632);
        assert!(moba_session_create(0).is_null());

        let session = moba_session_create(60);
        assert!(!session.is_null());

        let input = PlayerInput::default();
        let mut small_buf = [0_u8; 64];
        let mut meta = TickMeta::default();

        unsafe {
            assert_eq!(
                moba_step_frame(
                    core::ptr::null_mut(),
                    1.0 / 60.0,
                    &input,
                    small_buf.as_mut_ptr(),
                    small_buf.len(),
                    &mut meta,
                ),
                FFI_ERR_NULL_PTR
            );

            assert_eq!(
                moba_step_frame(
                    session,
                    1.0 / 60.0,
                    &input,
                    small_buf.as_mut_ptr(),
                    small_buf.len(),
                    &mut meta,
                ),
                FFI_ERR_BUFFER_TOO_SMALL
            );

            moba_session_destroy(session);
            moba_session_destroy(core::ptr::null_mut());
        }
    }

    #[test]
    fn ffi_step_and_save_header_end_to_end() {
        let session = moba_session_create(60);
        assert!(!session.is_null());

        let input = PlayerInput {
            move_x: 0.0,
            move_z: 1.0,
            locked_target_id: 42,
            buttons_latched: PlayerInput::BTN_ATTACK,
            ..Default::default()
        };
        let mut bulk = [0_u8; TICK_BULK_BYTES];
        let mut meta = TickMeta::default();

        unsafe {
            // Advance 2 ticks in one frame; latched button must fire only once.
            let rc = moba_step_frame(
                session,
                2.0 / 60.0,
                &input,
                bulk.as_mut_ptr(),
                bulk.len(),
                &mut meta,
            );
            assert_eq!(rc, FFI_OK);
            assert_eq!(meta.steps_ran, 2);
            assert_eq!(meta.tick, 2);
            assert_eq!(meta.entity_count, 1);
            assert_eq!(meta.event_count, 1);

            let hero = EntitySnapshot::from_le_bytes(&bulk[0..32]).unwrap();
            assert_eq!(hero.entity_id, 1);
            assert!(hero.z > 0.1);

            let ev = CombatEvent::from_le_bytes(&bulk[128 * 32..128 * 32 + 24]).unwrap();
            assert_eq!(ev.event_kind, CombatEvent::KIND_SKILL_CAST);
            assert_eq!(ev.target_id, 42);

            let prng = [3_u8; 32];
            let payload = b"mid_match_state_bytes";
            let mut hdr_bytes = [0_u8; SaveHeader::BYTE_LEN];
            let save_rc = moba_write_save_header(
                session,
                prng.as_ptr(),
                payload.as_ptr(),
                payload.len(),
                SaveHeader::FLAG_PAUSED,
                hdr_bytes.as_mut_ptr(),
                hdr_bytes.len(),
            );
            assert_eq!(save_rc, FFI_OK);

            let decoded = SaveHeader::from_le_bytes(&hdr_bytes).unwrap();
            assert_eq!(decoded.tick, 2);
            assert_eq!(decoded.entity_count, 1);
            assert!(decoded.validate(CORE_SCHEMA_HASH, payload).is_ok());

            moba_session_destroy(session);
        }
    }
}
