use libloading::Library;
use pokebrute::{Result, game::Platform};
use std::{
    ffi::{CStr, c_char, c_void},
    marker::PhantomData,
    path::Path,
    ptr::NonNull,
    rc::Rc,
};

pub const ABI_VERSION: u32 = 7;
use pokebrute::protocol::KEY_MASK;

/// ABI and engine string from a bridge library, without loading a ROM.
pub struct BridgeInfo {
    pub abi: u32,
    pub engine: String,
}

/// Load the bridge and read its identity. Does not create an emulator core.
pub fn describe(path: &Path) -> Result<BridgeInfo> {
    // SAFETY: The path is the developer-built bridge. Only the version and
    // engine symbols are called; both return plain values with no handle.
    let library = unsafe { Library::new(path) }
        .map_err(|error| format!("Cannot load native bridge {}: {error}", path.display()))?;
    // SAFETY: pb_abi_version and pb_engine match native/bridge.c. The engine
    // pointer is a static NUL-terminated string. No emulator core is created.
    unsafe {
        let version = library
            .get::<unsafe extern "C" fn() -> u32>(b"pb_abi_version\0")
            .map_err(|error| format!("Cannot load native bridge {}: {error}", path.display()))?;
        let engine = library
            .get::<unsafe extern "C" fn() -> *const c_char>(b"pb_engine\0")
            .map_err(|error| format!("Cannot load native bridge {}: {error}", path.display()))?;
        let abi = version();
        let engine = CStr::from_ptr(engine())
            .to_str()
            .map_err(|error| format!("Native bridge engine string is not UTF-8: {error}"))?
            .to_owned();
        Ok(BridgeInfo { abi, engine })
    }
}

const HEADLESS: u32 = 1;
const GBA: u32 = 2;
pub const MAX_RUN_FRAMES: usize = pokebrute::protocol::MAX_RUN_FRAMES as usize;

type Create = unsafe extern "C" fn(*const u8, usize, *const u8, usize, u32) -> *mut c_void;
type Destroy = unsafe extern "C" fn(*mut c_void);
type Run = unsafe extern "C" fn(*mut c_void, *const u16, u32, *mut u8, usize) -> i32;
type AudioConfigure = unsafe extern "C" fn(*mut c_void, u32) -> i32;
type AudioRead = unsafe extern "C" fn(*mut c_void, *mut i16, usize) -> usize;
type ReadMemory = unsafe extern "C" fn(*mut c_void, *mut u8, usize) -> i32;
type Read8 = unsafe extern "C" fn(*mut c_void, u32) -> u32;
type Buffer = unsafe extern "C" fn(*mut c_void, *mut u8, usize) -> i32;
type StateLoad = unsafe extern "C" fn(*mut c_void, *const u8, usize, *const u8, usize) -> i32;

type ClockOpen = unsafe extern "C" fn(
    *const u8,
    usize,
    *const u8,
    usize,
    u32,
    *const u8,
    usize,
    u32,
) -> *mut c_void;
type ClockCapture = unsafe extern "C" fn(*mut c_void, *mut u8, usize, *mut u8, usize) -> i32;
type ClockLoad = unsafe extern "C" fn(
    *mut c_void,
    *const u8,
    usize,
    *const u8,
    usize,
    *const u8,
    usize,
    u32,
) -> i32;

struct FrameClock {
    capture: ClockCapture,
    load: ClockLoad,
    rom: String,
}

/// Only capture_state creates a clock record with a checkpoint binding.
/// Keep save bytes separate from the 25-byte RTC1 record. No wire or disk
/// decoder until the session can bind all of these fields to a revision.
pub struct ClockRecord {
    meta: [u8; 25],
    total: u32,
    rom: String,
    engine: String,
    state_hash: Option<String>,
    save: Vec<u8>,
}

impl ClockRecord {
    /// Pure cartridge SRAM captured alongside this clock, without an emulator footer.
    pub fn sram(&self) -> &[u8] {
        &self.save
    }

    fn check(&self, engine: &str, rom: &str, save: &[u8]) -> Result<()> {
        if self.engine != engine || self.rom != rom || self.sram() != save {
            return Err("Clock origin does not belong to this engine, ROM and save".into());
        }
        Ok(())
    }
}

/// A single-thread owner of our pinned C bridge. The library outlives its handle.
pub struct Runtime {
    platform: Platform,
    handle: NonNull<c_void>,
    destroy: Destroy,
    run: Run,
    audio_configure: AudioConfigure,
    audio_read: AudioRead,
    read_memory: ReadMemory,
    read8: Read8,
    save: Buffer,
    state_save: Buffer,
    state_load: StateLoad,
    engine: String,
    clock: Option<FrameClock>,
    _library: Library,
    _thread_bound: PhantomData<Rc<()>>,
}

impl Runtime {
    /// The console this handle emulates.
    pub fn platform(&self) -> Platform {
        self.platform
    }

    /// Open the bridge. Headless runtimes use mGBA's dummy renderer and cannot
    /// return pixels; emulated state is identical.
    pub fn open(
        path: &Path,
        platform: Platform,
        rom: &[u8],
        save: &[u8],
        headless: bool,
    ) -> Result<Self> {
        Self::open_with_clock(path, platform, rom, save, headless, false, None)
    }

    /// Explicit opt-in only. A new clock without a record starts at the fixed
    /// epoch. It cannot reconstruct elapsed time for an imported save.
    pub fn open_with_clock(
        path: &Path,
        platform: Platform,
        rom: &[u8],
        save: &[u8],
        headless: bool,
        enable_clock: bool,
        record: Option<&ClockRecord>,
    ) -> Result<Self> {
        if (!enable_clock && record.is_some()) || (enable_clock && platform != Platform::GameBoy) {
            return Err("Invalid clock mode for this cartridge".into());
        }
        // SAFETY: This developer-selected path must be the trusted bridge built from
        // native/CMakeLists.txt. ROMs never select executable libraries.
        let library = unsafe { Library::new(path)? };
        // SAFETY: Each signature below matches native/bridge.c for ABI version 7,
        // which is verified first. Copied function pointers stay valid because
        // the Library is stored in the returned Runtime and dropped after the handle.
        let runtime = unsafe {
            let version = library.get::<unsafe extern "C" fn() -> u32>(b"pb_abi_version\0")?;
            let found = version();
            if found != ABI_VERSION {
                return Err(format!(
                    "Unsupported native bridge ABI: this one is {found} and this program needs {ABI_VERSION}. Build the bridge again from the same source."
                )
                .into());
            }
            let mut flags = if headless { HEADLESS } else { 0 };
            if platform == Platform::GameBoyAdvance {
                flags |= GBA;
            }
            let state_size =
                library.get::<unsafe extern "C" fn(u32) -> usize>(b"pb_state_size\0")?;
            if state_size(flags) != platform.state_bytes() {
                return Err("Native bridge reports an unexpected checkpoint size".into());
            }
            let engine = library.get::<unsafe extern "C" fn() -> *const c_char>(b"pb_engine\0")?;
            // The bridge returns a static NUL-terminated string literal.
            let mut engine = CStr::from_ptr(engine()).to_str()?.to_owned();
            let create = *library.get::<Create>(b"pb_create\0")?;
            let destroy = *library.get::<Destroy>(b"pb_destroy\0")?;
            let run = *library.get::<Run>(b"pb_run\0")?;
            let audio_configure = *library.get::<AudioConfigure>(b"pb_audio_configure\0")?;
            let audio_read = *library.get::<AudioRead>(b"pb_audio_read\0")?;
            let read_memory = *library.get::<ReadMemory>(b"pb_read_memory\0")?;
            let read8 = *library.get::<Read8>(b"pb_read8\0")?;
            let save_fn = *library.get::<Buffer>(b"pb_save\0")?;
            let state_save = *library.get::<Buffer>(b"pb_state_save\0")?;
            let state_load = *library.get::<StateLoad>(b"pb_state_load\0")?;
            // Create last so no fallible lookup can leak the native handle.
            // pb_create copies both live slices into native memory and returns an
            // exclusively owned handle or null.
            let (pointer, clock) = if enable_clock {
                // These optional versioned symbols leave ABI 7 callers and older
                // libraries untouched. Missing symbols must fail before creation.
                let open = *library.get::<ClockOpen>(b"pb_clock_open_v1\0")?;
                let clock = FrameClock {
                    capture: *library.get::<ClockCapture>(b"pb_clock_capture_v1\0")?,
                    load: *library.get::<ClockLoad>(b"pb_clock_load_v1\0")?,
                    rom: pokebrute::game::sha256(rom),
                };
                engine.push_str("+mbc3-frame-v1");
                let (meta, len, total) = if let Some(record) = record {
                    record.check(&engine, &clock.rom, save)?;
                    (record.meta.as_ptr(), record.meta.len(), record.total)
                } else {
                    (std::ptr::null(), 0, 0)
                };
                (
                    open(
                        rom.as_ptr(),
                        rom.len(),
                        save.as_ptr(),
                        save.len(),
                        flags,
                        meta,
                        len,
                        total,
                    ),
                    Some(clock),
                )
            } else {
                (
                    create(rom.as_ptr(), rom.len(), save.as_ptr(), save.len(), flags),
                    None,
                )
            };
            let handle =
                NonNull::new(pointer).ok_or("The native core could not load this session")?;
            Self {
                platform,
                handle,
                destroy,
                run,
                audio_configure,
                audio_read,
                read_memory,
                read8,
                save: save_fn,
                state_save,
                state_load,
                engine,
                clock,
                _library: library,
                _thread_bound: PhantomData,
            }
        };
        Ok(runtime)
    }

    pub fn engine(&self) -> &str {
        &self.engine
    }

    /// Run one frame per key mask (A=0..Down=7, R=8, L=9). Returns RGBA pixels only when requested.
    pub fn run(&mut self, keys: &[u16], video: bool) -> Result<Option<Vec<u8>>> {
        if keys.is_empty() || keys.len() > MAX_RUN_FRAMES {
            return Err("Frame schedule is empty or exceeds the run budget".into());
        }
        if keys.iter().any(|&mask| mask & !KEY_MASK != 0) {
            return Err("Frame schedule contains unsupported button bits".into());
        }
        let mut rgba = if video {
            vec![0; self.platform.frame_bytes()]
        } else {
            Vec::new()
        };
        let (pointer, length) = if video {
            (rgba.as_mut_ptr(), rgba.len())
        } else {
            (std::ptr::null_mut(), 0)
        };
        let frames = u32::try_from(keys.len())?;
        // SAFETY: The live handle is exclusively borrowed. `keys` holds exactly
        // the requested frame count; output is null or exactly one RGBA frame.
        if unsafe { (self.run)(self.handle.as_ptr(), keys.as_ptr(), frames, pointer, length) } != 1
        {
            return Err("Native frame execution failed".into());
        }
        Ok(video.then_some(rgba))
    }

    /// Zero disables capture; otherwise audio is resampled to this output rate.
    pub fn configure_audio(&mut self, rate: u32) -> Result<()> {
        // SAFETY: The handle is live and exclusively borrowed; the bridge validates rate.
        if unsafe { (self.audio_configure)(self.handle.as_ptr(), rate) } != 1 {
            return Err("Unsupported audio output rate".into());
        }
        Ok(())
    }

    /// Drain interleaved stereo samples, bounded by `max_frames`.
    pub fn read_audio(&mut self, max_frames: usize) -> Vec<i16> {
        let mut samples = vec![0; max_frames * 2];
        // SAFETY: The buffer has room for max_frames stereo frames; the bridge
        // writes at most that many and returns the count written.
        let frames =
            unsafe { (self.audio_read)(self.handle.as_ptr(), samples.as_mut_ptr(), max_frames) };
        samples.truncate(frames.min(max_frames) * 2);
        samples
    }

    /// Side-effect-free copy of WRAM then HRAM, or of EWRAM then IWRAM.
    pub fn read_memory(&mut self) -> Result<Vec<u8>> {
        let mut bytes = vec![0; self.platform.snapshot_bytes()];
        // SAFETY: The output buffer has exactly the size the bridge requires.
        if unsafe { (self.read_memory)(self.handle.as_ptr(), bytes.as_mut_ptr(), bytes.len()) } != 1
        {
            return Err("Native memory snapshot failed".into());
        }
        Ok(bytes)
    }

    /// First letter of the title in the cartridge header, read from the ROM
    /// the core has mapped, without bus side effects.
    pub fn title_byte(&mut self) -> u8 {
        let offset = self.platform.title_offset();
        // SAFETY: The handle is live and exclusively borrowed; the bridge bounds the address.
        unsafe { (self.read8)(self.handle.as_ptr(), offset.into()) as u8 }
    }

    pub fn save(&mut self) -> Result<Vec<u8>> {
        let mut save = vec![0; self.platform.save_bytes()];
        // SAFETY: The bridge copies SRAM into this exactly sized output buffer.
        if unsafe { (self.save)(self.handle.as_ptr(), save.as_mut_ptr(), save.len()) } != 1 {
            return Err("Native SRAM size is incompatible with the session game".into());
        }
        Ok(save)
    }

    /// Raw engine state without SRAM. Pair it with `save()` for a checkpoint.
    pub fn save_state(&mut self) -> Result<Vec<u8>> {
        if self.clock.is_some() {
            return Err("Clocked checkpoints require capture_state".into());
        }
        Ok(self.capture_state()?.0)
    }

    /// Capture all clock-bound bytes under one exclusive borrow. A caller
    /// opening the legacy mode still obtains just its ordinary raw state.
    pub fn capture_state(&mut self) -> Result<(Vec<u8>, Option<ClockRecord>)> {
        let mut state = vec![0; self.platform.state_bytes()];
        if let Some(clock) = &self.clock {
            let mut meta = [0u8; 25];
            // SAFETY: The versioned capture symbol takes disjoint, writable
            // state and metadata slices of the exact lengths passed.
            if unsafe {
                (clock.capture)(
                    self.handle.as_ptr(),
                    state.as_mut_ptr(),
                    state.len(),
                    meta.as_mut_ptr(),
                    meta.len(),
                )
            } != 1
            {
                return Err("Clocked checkpoint capture failed".into());
            }
            let record = ClockRecord {
                total: u32::from_le_bytes(meta[4..8].try_into()?),
                meta,
                rom: clock.rom.clone(),
                engine: self.engine.clone(),
                state_hash: Some(pokebrute::game::sha256(&state)),
                save: self.save()?,
            };
            return Ok((state, Some(record)));
        }
        // SAFETY: The buffer has exactly the fixed state size checked at open.
        if unsafe { (self.state_save)(self.handle.as_ptr(), state.as_mut_ptr(), state.len()) } != 1
        {
            return Err("Native checkpoint capture failed".into());
        }
        Ok((state, None))
    }

    /// Legacy engine state and SRAM only. A clocked handle refuses this path.
    pub fn load_state(&mut self, state: &[u8], save: &[u8]) -> Result<()> {
        self.load_with_clock(state, save, None)
    }

    /// A clocked handle always needs its matching record. Raw state alone
    /// has no mode marker, so a session must also enforce its engine and
    /// clock policy before opening or restoring an unclocked handle.
    pub fn load_with_clock(
        &mut self,
        state: &[u8],
        save: &[u8],
        record: Option<&ClockRecord>,
    ) -> Result<()> {
        if state.len() != self.platform.state_bytes() || save.len() != self.platform.save_bytes() {
            return Err("Checkpoint has the wrong size".into());
        }
        if let (Some(clock), Some(record)) = (&self.clock, record) {
            record.check(&self.engine, &clock.rom, save)?;
            if record.state_hash.as_ref() != Some(&pokebrute::game::sha256(state)) {
                return Err("Clock record does not match the checkpoint".into());
            }
            // SAFETY: This versioned load borrows all three slices read-only.
            // The bridge validates their sizes and retains no pointers.
            if unsafe {
                (clock.load)(
                    self.handle.as_ptr(),
                    state.as_ptr(),
                    state.len(),
                    save.as_ptr(),
                    save.len(),
                    record.meta.as_ptr(),
                    record.meta.len(),
                    record.total,
                )
            } != 1
            {
                return Err("Clocked restore failed. Stop this worker and reopen the last verified revision".into());
            }
            return Ok(());
        }
        if self.clock.is_some() || record.is_some() {
            return Err("Checkpoint clock mode mismatch".into());
        }
        // SAFETY: Both slices are live, exactly sized, and only read by the bridge.
        let loaded = unsafe {
            (self.state_load)(
                self.handle.as_ptr(),
                state.as_ptr(),
                state.len(),
                save.as_ptr(),
                save.len(),
            )
        };
        if loaded != 1 {
            return Err("Native checkpoint restore failed".into());
        }
        Ok(())
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        // SAFETY: This owner destroys its unique handle once while the library
        // is still loaded. Native deinitialization releases ROM/save allocations.
        unsafe { (self.destroy)(self.handle.as_ptr()) }
    }
}
