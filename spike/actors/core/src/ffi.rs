//! The C API: an opaque core, plain data, no callbacks, main thread only (D-WAITJHUJJGGWCIPM). Every call
//! returns an `ActorsResult`; misuse the core can see (null pointers, a destroyed core, stale handles, numbers
//! out of range) is refused with one. Views stay valid until the next pump; meshes until the core is destroyed.

use std::ffi::{CStr, CString, c_char};
use std::path::Path;

use crate::panic_hook;
use crate::position::ActorsPosition;
use crate::table::{ActorsHandle, ActorsLocomotion, ActorsMeshView, ActorsResult, ActorsView, Table};

/// The API version a client is built against; `actors_core_create` refuses any other.
pub const ACTORS_API_VERSION: u32 = 1;
/// The most actors, kinds and bones per kind a core may be sized for.
pub const ACTORS_MAX_CAPACITY: u32 = 1 << 16;
pub const ACTORS_MAX_KINDS: u32 = 64;
pub const ACTORS_MAX_BONES: u32 = 256;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ActorsConfig {
    pub api_version: u32,
    /// Actors alive at once.
    pub capacity: u32,
    pub max_kinds: u32,
    /// Bones of the largest kind; it sets the palette's row length.
    pub max_bones: u32,
}

pub struct ActorsCore {
    table: Table,
    error: CString,
}

/// # Safety
/// `ptr` is null or valid for reads.
unsafe fn read<T: Copy>(ptr: *const T) -> Result<T, ActorsResult> {
    // SAFETY: the caller guarantees validity when non-null.
    unsafe { ptr.as_ref() }.copied().ok_or(ActorsResult::NullArgument)
}

/// # Safety
/// `ptr` is null or valid for writes.
unsafe fn write<T>(ptr: *mut T, value: T) -> Result<(), ActorsResult> {
    if ptr.is_null() {
        return Err(ActorsResult::NullArgument);
    }
    // SAFETY: non-null, and the caller guarantees validity.
    unsafe { ptr.write(value) };
    Ok(())
}

fn result(outcome: Result<(), ActorsResult>) -> ActorsResult {
    outcome.err().unwrap_or(ActorsResult::Ok)
}

/// # Safety
/// `core` is null or a live core from `actors_core_create`.
unsafe fn with_core(core: *mut ActorsCore, f: impl FnOnce(&mut ActorsCore) -> Result<(), ActorsResult>) -> ActorsResult {
    // SAFETY: the caller guarantees validity when non-null.
    match unsafe { core.as_mut() } {
        Some(core) => result(f(core)),
        None => ActorsResult::NullArgument,
    }
}

/// Creates a core sized by `config` into `*out`.
///
/// # Safety
/// `config` and `out` are null or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_core_create(config: *const ActorsConfig, out: *mut *mut ActorsCore) -> ActorsResult {
    panic_hook::install();
    let create = || {
        // SAFETY: the caller's guarantee.
        let config = unsafe { read(config) }?;
        if out.is_null() {
            return Err(ActorsResult::NullArgument);
        }
        if config.api_version != ACTORS_API_VERSION {
            return Err(ActorsResult::VersionMismatch);
        }
        let within = |value: u32, max: u32| (1..=max).contains(&value);
        if !within(config.capacity, ACTORS_MAX_CAPACITY)
            || !within(config.max_kinds, ACTORS_MAX_KINDS)
            || !within(config.max_bones, ACTORS_MAX_BONES)
        {
            return Err(ActorsResult::InvalidArgument);
        }
        let table = Table::new(config.capacity as usize, config.max_kinds as usize, config.max_bones as usize);
        let core = Box::new(ActorsCore { table, error: CString::default() });
        // SAFETY: checked non-null above.
        unsafe { write(out, Box::into_raw(core)) }
    };
    result(create())
}

/// Destroys the core and nulls `*core`, so later calls through it are refused.
///
/// # Safety
/// `core` is null or points to null or to a live core.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_core_destroy(core: *mut *mut ActorsCore) {
    // SAFETY: the caller's guarantee.
    if let Some(slot) = unsafe { core.as_mut() } {
        if !slot.is_null() {
            // SAFETY: a live core came from Box::into_raw in actors_core_create.
            drop(unsafe { Box::from_raw(*slot) });
            *slot = std::ptr::null_mut();
        }
    }
}

/// Why the last `ActorsResult_LoadFailed` happened; empty before any. Valid until the next load.
///
/// # Safety
/// `core` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_last_error(core: *const ActorsCore) -> *const c_char {
    // SAFETY: the caller's guarantee.
    match unsafe { core.as_ref() } {
        Some(core) => core.error.as_ptr(),
        None => c"no core".as_ptr(),
    }
}

/// Loads the kind `name` from `<dir>/<name>.body.json`, `.clips.json` and `.glb`; its index goes to `*out_kind`.
///
/// # Safety
/// `core` is null or live; `dir` and `name` are null or NUL-terminated; `out_kind` is null or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_load_kind(
    core: *mut ActorsCore,
    dir: *const c_char,
    name: *const c_char,
    out_kind: *mut u32,
) -> ActorsResult {
    // SAFETY: the caller's guarantee.
    unsafe {
        with_core(core, |core| {
            if dir.is_null() || name.is_null() || out_kind.is_null() {
                return Err(ActorsResult::NullArgument);
            }
            let (Ok(dir), Ok(name)) = (CStr::from_ptr(dir).to_str(), CStr::from_ptr(name).to_str()) else {
                return Err(ActorsResult::InvalidArgument);
            };
            match core.table.load_kind(Path::new(dir), name) {
                Ok(kind) => write(out_kind, kind),
                Err((code, error)) => {
                    if let Some(error) = error {
                        core.error = CString::new(error.0.replace('\0', " ")).unwrap_or_default();
                    }
                    Err(code)
                }
            }
        })
    }
}

/// The kind's static mesh into `*out`.
///
/// # Safety
/// `core` is null or live; `out` is null or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_kind_mesh(core: *const ActorsCore, kind: u32, out: *mut ActorsMeshView) -> ActorsResult {
    // SAFETY: the caller's guarantee.
    let Some(core) = (unsafe { core.as_ref() }) else { return ActorsResult::NullArgument };
    // SAFETY: the caller's guarantee.
    result(core.table.mesh(kind).and_then(|mesh| unsafe { write(out, mesh) }))
}

/// Spawns an actor of `kind` at `position`, facing `heading`. `seed` drives its idle and flinch side, so the
/// same seed poses the same on every machine.
///
/// # Safety
/// `core` is null or live; `position` and `out` are null or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_spawn(
    core: *mut ActorsCore,
    kind: u32,
    seed: u32,
    position: *const ActorsPosition,
    heading: f32,
    out: *mut ActorsHandle,
) -> ActorsResult {
    // SAFETY: the caller's guarantee.
    unsafe {
        with_core(core, |core| {
            if out.is_null() {
                return Err(ActorsResult::NullArgument);
            }
            let handle = core.table.spawn(kind, seed, read(position)?, heading)?;
            write(out, handle)
        })
    }
}

/// # Safety
/// `core` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_despawn(core: *mut ActorsCore, handle: ActorsHandle) -> ActorsResult {
    // SAFETY: the caller's guarantee.
    unsafe { with_core(core, |core| core.table.despawn(handle)) }
}

/// # Safety
/// `core` is null or live; `locomotion` is null or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_set_locomotion(
    core: *mut ActorsCore,
    handle: ActorsHandle,
    locomotion: *const ActorsLocomotion,
) -> ActorsResult {
    // SAFETY: the caller's guarantee.
    unsafe { with_core(core, |core| core.table.set_locomotion(handle, read(locomotion)?)) }
}

/// Starts an attack that lands after `windup_seconds`, from 0 to `ACTORS_MAX_WINDUP_SECONDS`.
///
/// # Safety
/// `core` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_start_attack(core: *mut ActorsCore, handle: ActorsHandle, windup_seconds: f32) -> ActorsResult {
    // SAFETY: the caller's guarantee.
    unsafe { with_core(core, |core| core.table.start_attack(handle, windup_seconds)) }
}

/// # Safety
/// `core` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_start_flinch(core: *mut ActorsCore, handle: ActorsHandle) -> ActorsResult {
    // SAFETY: the caller's guarantee.
    unsafe { with_core(core, |core| core.table.start_flinch(handle)) }
}

/// Where the head should look, in radians from the heading toward +x; it turns there at the body's rate and
/// as far as the body allows.
///
/// # Safety
/// `core` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_set_head_yaw(core: *mut ActorsCore, handle: ActorsHandle, radians: f32) -> ActorsResult {
    // SAFETY: the caller's guarantee.
    unsafe { with_core(core, |core| core.table.set_head_yaw(handle, radians)) }
}

/// Advances every actor by `dt` seconds and composes the frame seen from `camera`. Ends the previous view.
///
/// # Safety
/// `core` is null or live; `camera` is null or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_pump(core: *mut ActorsCore, dt: f32, camera: *const ActorsPosition) -> ActorsResult {
    // SAFETY: the caller's guarantee.
    unsafe { with_core(core, |core| core.table.pump(dt, read(camera)?)) }
}

/// The last pumped frame into `*out`; its arrays are borrowed until the next pump.
///
/// # Safety
/// `core` is null or live; `out` is null or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_view(core: *const ActorsCore, out: *mut ActorsView) -> ActorsResult {
    // SAFETY: the caller's guarantee.
    let Some(core) = (unsafe { core.as_ref() }) else { return ActorsResult::NullArgument };
    // SAFETY: the caller's guarantee.
    result(unsafe { write(out, core.table.view()) })
}

/// `from` moved by `delta` (3 floats, metres) into `*out`.
///
/// # Safety
/// Each pointer is null or valid; `delta` for three floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_position_moved(
    from: *const ActorsPosition,
    delta: *const f32,
    out: *mut ActorsPosition,
) -> ActorsResult {
    // SAFETY: the caller's guarantee.
    let moved = || unsafe {
        let from = read(from)?;
        let delta = read(delta.cast::<[f32; 3]>())?;
        if !from.is_valid() || !delta.iter().all(|d| d.is_finite()) {
            return Err(ActorsResult::InvalidArgument);
        }
        write(out, from.moved(delta))
    };
    result(moved())
}

/// Metres from `from` to `to` into `out` (3 floats).
///
/// # Safety
/// Each pointer is null or valid; `out` for three floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actors_position_between(
    from: *const ActorsPosition,
    to: *const ActorsPosition,
    out: *mut f32,
) -> ActorsResult {
    // SAFETY: the caller's guarantee.
    let between = || unsafe {
        let (from, to) = (read(from)?, read(to)?);
        write(out.cast::<[f32; 3]>(), from.to(&to))
    };
    result(between())
}
