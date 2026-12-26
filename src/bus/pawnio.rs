//! PawnIO (signed kernel driver) access: SMBus via SmbusPIIX4.bin / SmbusI801.bin,
//! Super I/O via LpcIO.bin. PawnIOLib.dll and the .bin modules are loaded from the
//! app's own folder.

use super::{SmBus, SmbusData};
use anyhow::{anyhow, bail, Context, Result};
use libloading::Library;
use std::ffi::{c_void, CString};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

type Handle = *mut c_void;
type FnOpen = unsafe extern "system" fn(*mut Handle) -> i32;
type FnLoad = unsafe extern "system" fn(Handle, *const u8, usize) -> i32;
type FnExec =
    unsafe extern "system" fn(Handle, *const i8, *const u64, usize, *mut u64, usize, *mut usize) -> i32;
type FnClose = unsafe extern "system" fn(Handle) -> i32;

/// Shared with OpenRGB, HWiNFO, etc. so tools don't talk over each other on the SMBus.
const SMBUS_MUTEX: &[u8] = b"Global\\Access_SMBUS.HTP.Method\0";

pub fn app_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_default()
}

fn dir_is_writable(dir: &std::path::Path) -> bool {
    let probe = dir.join(format!(".rgbit-write-test-{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Writable user-data directory for config, logs, and custom device images.
/// Keeps portable data next to the executable when `config.json` already exists or the folder is
/// writable, and falls back to `%APPDATA%\RGBit` when launched non-elevated from a read-only
/// directory such as `Program Files`.
pub fn data_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let exe_dir = app_dir();
        if exe_dir.join("config.json").exists() || dir_is_writable(&exe_dir) {
            return exe_dir;
        }
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let dir = PathBuf::from(appdata).join("RGBit");
            if std::fs::create_dir_all(&dir).is_ok() {
                return dir;
            }
        }
        exe_dir
    })
    .clone()
}

struct Lib {
    _lib: Library,
    open: FnOpen,
    load: FnLoad,
    exec: FnExec,
    close: FnClose,
}

fn lib() -> Result<&'static Lib> {
    static LIB: OnceLock<std::result::Result<Lib, String>> = OnceLock::new();
    LIB.get_or_init(|| unsafe {
        let lib = Library::new(app_dir().join("PawnIOLib.dll")).map_err(|e| e.to_string())?;
        let open = *lib.get::<FnOpen>(b"pawnio_open").map_err(|e| e.to_string())?;
        let load = *lib.get::<FnLoad>(b"pawnio_load").map_err(|e| e.to_string())?;
        let exec = *lib.get::<FnExec>(b"pawnio_execute").map_err(|e| e.to_string())?;
        let close = *lib.get::<FnClose>(b"pawnio_close").map_err(|e| e.to_string())?;
        Ok(Lib { _lib: lib, open, load, exec, close })
    })
    .as_ref()
    .map_err(|e| anyhow!("PawnIOLib.dll: {e}"))
}

/// One loaded PawnIO module instance.
pub struct Module {
    handle: Handle,
}

unsafe impl Send for Module {}
unsafe impl Sync for Module {}

impl Module {
    pub fn load(file: &str) -> Result<Self> {
        let l = lib()?;
        let blob = std::fs::read(app_dir().join(file)).with_context(|| format!("reading {file}"))?;
        let mut handle: Handle = std::ptr::null_mut();
        let hr = unsafe { (l.open)(&mut handle) };
        if hr != 0 {
            // E_ACCESSDENIED = 0x80070005: not running as administrator.
            if hr as u32 == 0x8007_0005 {
                bail!("PawnIO: access denied (run as administrator)");
            }
            bail!("PawnIO not available (0x{:08X}); is the driver installed?", hr as u32);
        }
        let hr = unsafe { (l.load)(handle, blob.as_ptr(), blob.len()) };
        if hr != 0 {
            unsafe { (l.close)(handle) };
            bail!("PawnIO module {file} not supported on this PC (0x{:08X})", hr as u32);
        }
        Ok(Self { handle })
    }

    pub fn exec(&self, func: &str, input: &[u64], out_len: usize) -> Result<Vec<u64>> {
        let l = lib()?;
        let name = CString::new(func)?;
        let mut out = vec![0u64; out_len.max(1)];
        let mut ret = 0usize;
        let hr = unsafe {
            (l.exec)(
                self.handle,
                name.as_ptr(),
                input.as_ptr(),
                input.len(),
                out.as_mut_ptr(),
                out_len,
                &mut ret,
            )
        };
        if hr != 0 {
            bail!("{func} failed (0x{:08X})", hr as u32);
        }
        out.truncate(out_len);
        Ok(out)
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        if let Ok(l) = lib() {
            unsafe { (l.close)(self.handle) };
        }
    }
}

struct Mutex(windows_sys::Win32::Foundation::HANDLE);
unsafe impl Send for Mutex {}
unsafe impl Sync for Mutex {}

impl Mutex {
    fn new() -> Self {
        use windows_sys::Win32::System::Threading::CreateMutexA;
        Self(unsafe { CreateMutexA(std::ptr::null(), 0, SMBUS_MUTEX.as_ptr()) })
    }
    fn lock(&self) -> MutexGuard<'_> {
        use windows_sys::Win32::System::Threading::{WaitForSingleObject, INFINITE};
        if !self.0.is_null() {
            unsafe { WaitForSingleObject(self.0, INFINITE) };
        }
        MutexGuard(self)
    }
}
struct MutexGuard<'a>(&'a Mutex);
impl Drop for MutexGuard<'_> {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Threading::ReleaseMutex;
        if !self.0 .0.is_null() {
            unsafe { ReleaseMutex(self.0 .0) };
        }
    }
}
impl Drop for Mutex {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
        }
    }
}

/// AMD PIIX4 SMBus (FCH 1022:790B on this board), one port per instance.
pub struct Piix4 {
    module: Module,
    port: u8,
    mutex: Arc<Mutex>,
    pub pci_vendor: u16,
    #[allow(dead_code)]
    pub pci_device: u16,
    pub pci_sub_vendor: u16,
}

impl Piix4 {
    pub fn open(port: u8) -> Result<Self> {
        let module = Module::load("SmbusPIIX4.bin")?;
        let mutex = Arc::new(Mutex::new());
        {
            let _g = mutex.lock();
            module.exec("ioctl_piix4_port_sel", &[port as u64], 1)?;
        }
        // Sleep mode 1 = short busy-wait, then sleep: transfers finish much sooner than
        // mode 2 (always sleep), which matters for animated effects on the RAM.
        let _ = module.exec("ioctl_set_sleep_mode", &[1], 0);
        let id = module.exec("ioctl_identity", &[0], 3)?;
        Ok(Self {
            module,
            port,
            mutex,
            pci_vendor: (id[2] & 0xFFFF) as u16,
            pci_device: ((id[2] >> 16) & 0xFFFF) as u16,
            pci_sub_vendor: ((id[2] >> 32) & 0xFFFF) as u16,
        })
    }
}

impl SmBus for Piix4 {
    fn name(&self) -> String {
        format!("PIIX4 port {}", self.port)
    }

    fn xfer(&mut self, addr: u8, rw: u8, cmd: u8, size: u8, data: &mut SmbusData) -> Result<()> {
        let mut input = [0u64; 9];
        input[0] = addr as u64;
        input[1] = rw as u64;
        input[2] = cmd as u64;
        input[3] = size as u64;
        let mut packed = [0u8; 40];
        packed[..34].copy_from_slice(data);
        for i in 0..5 {
            input[4 + i] = u64::from_le_bytes(packed[i * 8..i * 8 + 8].try_into().unwrap());
        }
        let out = {
            let _g = self.mutex.lock();
            self.module.exec("ioctl_smbus_xfer", &input, 5)?
        };
        let mut unpacked = [0u8; 40];
        for (i, v) in out.iter().enumerate() {
            unpacked[i * 8..i * 8 + 8].copy_from_slice(&v.to_le_bytes());
        }
        data.copy_from_slice(&unpacked[..34]);
        Ok(())
    }
}

/// Intel ICH/PCH I801 SMBus host controller via PawnIO's `SmbusI801.bin`.
///
/// Shares the `Global\Access_SMBUS.HTP.Method` mutex and uses the same 9-input / 5-output
/// `ioctl_smbus_xfer` layout as `Piix4` (`addr, rw, cmd, size, data[34]`), without a
/// separate port-selection ioctl.
pub struct I801 {
    module: Module,
    mutex: Arc<Mutex>,
    #[allow(dead_code)]
    pub pci_vendor: u16,
    #[allow(dead_code)]
    pub pci_device: u16,
    #[allow(dead_code)]
    pub pci_sub_vendor: u16,
}

impl I801 {
    pub fn open() -> Result<Self> {
        let module = Module::load("SmbusI801.bin")?;
        let mutex = Arc::new(Mutex::new());
        let _ = module.exec("ioctl_set_sleep_mode", &[1], 0);
        // PawnIO's SmbusI801 exposes `ioctl_identity` with 0 inputs (some revisions accept
        // a dummy input cell like SmbusPIIX4). Treat identity lookup as optional so opening
        // does not fail if a module build omits or changes it.
        let (pci_vendor, pci_device, pci_sub_vendor) = {
            let _g = mutex.lock();
            match module
                .exec("ioctl_identity", &[], 3)
                .or_else(|_| module.exec("ioctl_identity", &[0], 3))
            {
                Ok(id) if id.len() >= 3 => (
                    (id[2] & 0xFFFF) as u16,
                    ((id[2] >> 16) & 0xFFFF) as u16,
                    ((id[2] >> 32) & 0xFFFF) as u16,
                ),
                _ => (0, 0, 0),
            }
        };
        Ok(Self {
            module,
            mutex,
            pci_vendor,
            pci_device,
            pci_sub_vendor,
        })
    }
}

impl SmBus for I801 {
    fn name(&self) -> String {
        "Intel I801".to_string()
    }

    fn xfer(&mut self, addr: u8, rw: u8, cmd: u8, size: u8, data: &mut SmbusData) -> Result<()> {
        let mut input = [0u64; 9];
        input[0] = addr as u64;
        input[1] = rw as u64;
        input[2] = cmd as u64;
        input[3] = size as u64;
        let mut packed = [0u8; 40];
        packed[..34].copy_from_slice(data);
        for i in 0..5 {
            input[4 + i] = u64::from_le_bytes(packed[i * 8..i * 8 + 8].try_into().unwrap());
        }
        let out = {
            let _g = self.mutex.lock();
            self.module.exec("ioctl_smbus_xfer", &input, 5)?
        };
        let mut unpacked = [0u8; 40];
        for (i, v) in out.iter().enumerate() {
            unpacked[i * 8..i * 8 + 8].copy_from_slice(&v.to_le_bytes());
        }
        data.copy_from_slice(&unpacked[..34]);
        Ok(())
    }
}

/// Super I/O (LPC) access for the hardware monitor chip (fans, temperatures).
pub struct LpcIo {
    module: Module,
}

impl LpcIo {
    /// slot 0 = config port 0x2E, slot 1 = 0x4E.
    pub fn open(slot: u8) -> Result<Self> {
        let module = Module::load("LpcIO.bin")?;
        module.exec("ioctl_select_slot", &[slot as u64], 1)?;
        Ok(Self { module })
    }
    pub fn sio_inb(&self, reg: u8) -> Result<u8> {
        Ok(self.module.exec("ioctl_superio_inb", &[reg as u64], 1)?[0] as u8)
    }
    pub fn sio_outb(&self, reg: u8, val: u8) -> Result<()> {
        self.module.exec("ioctl_superio_outb", &[reg as u64, val as u64], 0)?;
        Ok(())
    }
    pub fn find_bars(&self) -> Result<Vec<u64>> {
        self.module.exec("ioctl_find_bars", &[], 4)
    }
    pub fn pio_inb(&self, port: u16) -> Result<u8> {
        Ok(self.module.exec("ioctl_pio_inb", &[port as u64], 1)?[0] as u8)
    }
    pub fn pio_outb(&self, port: u16, val: u8) -> Result<()> {
        self.module.exec("ioctl_pio_outb", &[port as u64, val as u64], 0)?;
        Ok(())
    }
}
