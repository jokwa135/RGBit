//! NVIDIA GPU I2C through nvapi64.dll (port 1 is where board-partner RGB chips sit).
//! Function IDs and struct layout from OpenRGB dependencies/NVFC.

use super::{SmBus, SmbusData, BLOCK_DATA, BYTE, BYTE_DATA, READ, WORD_DATA, WRITE};
use anyhow::{anyhow, bail, Result};
use libloading::Library;
use std::ffi::c_void;
use std::sync::OnceLock;

type GpuHandle = *mut c_void;
type QueryInterface = unsafe extern "C" fn(u32) -> *mut c_void;
type FnInit = unsafe extern "C" fn() -> i32;
type FnEnum = unsafe extern "C" fn(*mut GpuHandle, *mut i32) -> i32;
type FnPciIds = unsafe extern "C" fn(GpuHandle, *mut u32, *mut u32, *mut u32, *mut u32) -> i32;
type FnFullName = unsafe extern "C" fn(GpuHandle, *mut u8) -> i32;
type FnI2c = unsafe extern "C" fn(GpuHandle, *mut I2cInfoV3, *mut u32) -> i32;
type FnThermal = unsafe extern "C" fn(GpuHandle, u32, *mut ThermalSettingsV2) -> i32;
type FnFanStatus = unsafe extern "C" fn(GpuHandle, *mut FanCoolersStatusV1) -> i32;
type FnFanControl = unsafe extern "C" fn(GpuHandle, *mut FanCoolersControlV1) -> i32;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ThermalSensor {
    controller: u32,
    default_min_temp: i32,
    default_max_temp: i32,
    current_temp: i32,
    target: u32,
}

#[repr(C)]
struct ThermalSettingsV2 {
    version: u32,
    count: u32,
    sensor: [ThermalSensor; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FanCoolerStatusItem {
    cooler_id: u32,
    current_rpm: u32,
    current_min_level: u32,
    current_max_level: u32,
    current_level: u32,
    reserved: [u32; 8],
}

impl Default for FanCoolerStatusItem {
    fn default() -> Self {
        Self {
            cooler_id: 0,
            current_rpm: 0,
            current_min_level: 0,
            current_max_level: 100,
            current_level: 0,
            reserved: [0; 8],
        }
    }
}

/// Verified on live RTX 3060 nvapi64.dll: 1704 bytes, version = 1704 | (1 << 16).
#[repr(C)]
struct FanCoolersStatusV1 {
    version: u32,
    count: u32,
    reserved: [u32; 8],
    items: [FanCoolerStatusItem; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FanCoolerControlItem {
    cooler_id: u32,
    level: u32,
    control_mode: u32, // 0 = Auto (VBIOS), 1 = Manual
    reserved: [u32; 8],
}

impl Default for FanCoolerControlItem {
    fn default() -> Self {
        Self {
            cooler_id: 0,
            level: 0,
            control_mode: 0,
            reserved: [0; 8],
        }
    }
}

/// Verified on live RTX 3060 nvapi64.dll: 1452 bytes, version = 1452 | (1 << 16).
#[repr(C)]
struct FanCoolersControlV1 {
    version: u32,
    reserved: u32,
    count: u32,
    reserved2: [u32; 8],
    items: [FanCoolerControlItem; 32],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GpuFanReading {
    pub gpu_index: usize,
    pub cooler_id: u32,
    pub rpm: u32,
    pub level: u32,
    pub min_level: u32,
    pub max_level: u32,
}

#[derive(Clone, Debug, Default)]
pub struct GpuCoolingStatus {
    pub gpu_index: usize,
    pub gpu_name: Option<String>,
    pub temp_c: Option<i32>,
    pub fans: Vec<GpuFanReading>,
}

#[repr(C)]
struct I2cInfoV3 {
    version: u32,
    display_mask: u32,
    is_ddc_port: u8,
    i2c_dev_address: u8,
    i2c_reg_address: *mut u8,
    reg_addr_size: u32,
    data: *mut u8,
    size: u32,
    i2c_speed: u32,
    i2c_speed_khz: u32,
    port_id: u8,
    is_port_id_set: u32,
}

struct Api {
    _lib: Library,
    enum_gpus: FnEnum,
    pci_ids: FnPciIds,
    full_name: Option<FnFullName>,
    write: FnI2c,
    read: FnI2c,
    thermal: Option<FnThermal>,
    fan_status: Option<FnFanStatus>,
    fan_get_ctrl: Option<FnFanControl>,
    fan_set_ctrl: Option<FnFanControl>,
}

fn api() -> Result<&'static Api> {
    static API: OnceLock<std::result::Result<Api, String>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let lib = Library::new("nvapi64.dll").map_err(|e| e.to_string())?;
        let qi = *lib.get::<QueryInterface>(b"nvapi_QueryInterface").map_err(|e| e.to_string())?;
        let get = |id: u32| {
            let p = qi(id);
            if p.is_null() { Err(format!("nvapi function {id:08X} missing")) } else { Ok(p) }
        };
        let get_opt = |id: u32| {
            let p = qi(id);
            (!p.is_null()).then_some(p)
        };
        let init: FnInit = std::mem::transmute(get(0x0150_E828)?);
        if init() != 0 {
            return Err("NvAPI_Initialize failed".into());
        }
        Ok(Api {
            enum_gpus: std::mem::transmute(get(0xE5AC_921F)?),
            pci_ids: std::mem::transmute(get(0x2DDF_B66E)?),
            full_name: get_opt(0xCEEE_8E9F).map(|p| std::mem::transmute(p)),
            write: std::mem::transmute(get(0x283A_C65A)?),
            read: std::mem::transmute(get(0x4D7B_0709)?),
            thermal: get_opt(0xE364_0A56).map(|p| std::mem::transmute(p)),
            fan_status: get_opt(0x35AE_D5E8).map(|p| std::mem::transmute(p)),
            fan_get_ctrl: get_opt(0x814B_209F).map(|p| std::mem::transmute(p)),
            fan_set_ctrl: get_opt(0xA589_71A5).map(|p| std::mem::transmute(p)),
            _lib: lib,
        })
    })
    .as_ref()
    .map_err(|e| anyhow!("{e}"))
}

fn enum_gpu_handles(a: &Api) -> Result<Vec<GpuHandle>> {
    let mut handles = [std::ptr::null_mut(); 64];
    let mut count = 0i32;
    if unsafe { (a.enum_gpus)(handles.as_mut_ptr(), &mut count) } != 0 || count <= 0 {
        bail!("No NVIDIA GPU detected");
    }
    Ok(handles.iter().take((count as usize).min(64)).copied().collect())
}

#[allow(dead_code)]
fn primary_gpu() -> Result<(&'static Api, GpuHandle)> {
    gpu_at(0)
}

fn gpu_at(gpu_index: usize) -> Result<(&'static Api, GpuHandle)> {
    let a = api()?;
    let handles = enum_gpu_handles(a)?;
    let gpu = handles
        .get(gpu_index)
        .copied()
        .ok_or_else(|| anyhow!("NVIDIA GPU index {gpu_index} not found"))?;
    Ok((a, gpu))
}

fn gpu_full_name(a: &Api, gpu: GpuHandle) -> Option<String> {
    let f = a.full_name?;
    let mut buf = [0u8; 64];
    if unsafe { f(gpu, buf.as_mut_ptr()) } != 0 {
        return None;
    }
    let s: String = buf
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as char)
        .collect::<String>()
        .trim()
        .to_string();
    (!s.is_empty()).then_some(s)
}

fn cooling_status_for_handle(a: &Api, gpu_index: usize, gpu: GpuHandle) -> GpuCoolingStatus {
    let gpu_name = gpu_full_name(a, gpu);
    let mut temp_c = None;
    if let Some(f) = a.thermal {
        let mut ts = ThermalSettingsV2 {
            version: (std::mem::size_of::<ThermalSettingsV2>() as u32) | (2 << 16),
            count: 0,
            sensor: [ThermalSensor::default(); 3],
        };
        if unsafe { f(gpu, 15, &mut ts) } == 0 && ts.count > 0 {
            let t = ts.sensor[0].current_temp;
            if (0..130).contains(&t) {
                temp_c = Some(t);
            }
        }
    }
    let mut fans = Vec::new();
    if let Some(f) = a.fan_status {
        let mut fs = FanCoolersStatusV1 {
            version: (std::mem::size_of::<FanCoolersStatusV1>() as u32) | (1 << 16),
            count: 0,
            reserved: [0; 8],
            items: [FanCoolerStatusItem::default(); 32],
        };
        if unsafe { f(gpu, &mut fs) } == 0 {
            for item in fs.items.iter().take((fs.count as usize).min(32)) {
                fans.push(GpuFanReading {
                    gpu_index,
                    cooler_id: item.cooler_id,
                    rpm: item.current_rpm,
                    level: item.current_level,
                    min_level: item.current_min_level,
                    max_level: item.current_max_level.clamp(30, 100),
                });
            }
        }
    }
    GpuCoolingStatus {
        gpu_index,
        gpu_name,
        temp_c,
        fans,
    }
}

/// Enumerate every NVIDIA physical GPU and query its name, temperature, and fan coolers.
pub fn all_gpu_cooling_statuses() -> Result<Vec<GpuCoolingStatus>> {
    let a = api()?;
    let handles = enum_gpu_handles(a)?;
    Ok(handles
        .into_iter()
        .enumerate()
        .map(|(gpu_index, gpu)| cooling_status_for_handle(a, gpu_index, gpu))
        .collect())
}

/// Query cooling telemetry for the primary NVIDIA GPU (index 0).
#[allow(dead_code)]
pub fn cooling_status() -> Result<GpuCoolingStatus> {
    let (a, gpu) = primary_gpu()?;
    Ok(cooling_status_for_handle(a, 0, gpu))
}

fn set_fan_level_on_handle(a: &Api, gpu: GpuHandle, cooler_id: u32, pct: Option<u8>) -> Result<()> {
    let get_ctrl = a.fan_get_ctrl.ok_or_else(|| anyhow!("NvAPI fan control unavailable"))?;
    let set_ctrl = a.fan_set_ctrl.ok_or_else(|| anyhow!("NvAPI fan control unavailable"))?;
    let mut ctrl = FanCoolersControlV1 {
        version: (std::mem::size_of::<FanCoolersControlV1>() as u32) | (1 << 16),
        reserved: 0,
        count: 0,
        reserved2: [0; 8],
        items: [FanCoolerControlItem::default(); 32],
    };
    let st = unsafe { get_ctrl(gpu, &mut ctrl) };
    if st != 0 {
        bail!("NvAPI_GPU_ClientFanCoolersGetControl failed ({st})");
    }
    let count = (ctrl.count as usize).min(32);
    let mut found = false;
    for item in ctrl.items.iter_mut().take(count) {
        if item.cooler_id == cooler_id {
            match pct {
                Some(p) => {
                    item.control_mode = 1;
                    item.level = (p.clamp(30, 100)) as u32;
                }
                None => {
                    item.control_mode = 0;
                    item.level = 0;
                }
            }
            found = true;
        }
    }
    if !found {
        bail!("GPU cooler {cooler_id} not found");
    }
    let st = unsafe { set_ctrl(gpu, &mut ctrl) };
    if st != 0 {
        bail!("NvAPI_GPU_ClientFanCoolersSetControl failed ({st})");
    }
    Ok(())
}

/// Set manual cooler duty (`Some(pct)`) or restore VBIOS Auto (`None`) on a specific GPU index.
pub fn set_fan_level_for(gpu_index: usize, cooler_id: u32, pct: Option<u8>) -> Result<()> {
    let (a, gpu) = gpu_at(gpu_index)?;
    set_fan_level_on_handle(a, gpu, cooler_id, pct)
}

/// Set manual GPU cooler duty (`Some(pct)`) or restore VBIOS Auto (`None`) on GPU 0.
pub fn set_fan_level(cooler_id: u32, pct: Option<u8>) -> Result<()> {
    set_fan_level_for(0, cooler_id, pct)
}

/// Set a specific GPU's cooler to manual duty percentage (`30..=100`).
#[allow(dead_code)]
pub fn set_gpu_cooler_manual_for(gpu_index: usize, cooler_id: u32, pct: u8) -> Result<()> {
    set_fan_level_for(gpu_index, cooler_id, Some(pct))
}

/// Restore a specific GPU's cooler back to VBIOS automatic control.
#[allow(dead_code)]
pub fn set_gpu_cooler_auto_for(gpu_index: usize, cooler_id: u32) -> Result<()> {
    set_fan_level_for(gpu_index, cooler_id, None)
}

/// Set GPU 0's cooler to manual duty percentage (`30..=100`).
#[allow(dead_code)]
pub fn set_gpu_cooler_manual(cooler_id: u32, pct: u8) -> Result<()> {
    set_gpu_cooler_manual_for(0, cooler_id, pct)
}

/// Restore GPU 0's cooler back to VBIOS automatic control.
#[allow(dead_code)]
pub fn set_gpu_cooler_auto(cooler_id: u32) -> Result<()> {
    set_gpu_cooler_auto_for(0, cooler_id)
}

fn restore_fans_on_handle(a: &Api, gpu: GpuHandle) -> Result<()> {
    let (Some(get_ctrl), Some(set_ctrl)) = (a.fan_get_ctrl, a.fan_set_ctrl) else {
        return Ok(());
    };
    let mut ctrl = FanCoolersControlV1 {
        version: (std::mem::size_of::<FanCoolersControlV1>() as u32) | (1 << 16),
        reserved: 0,
        count: 0,
        reserved2: [0; 8],
        items: [FanCoolerControlItem::default(); 32],
    };
    if unsafe { get_ctrl(gpu, &mut ctrl) } != 0 {
        return Ok(());
    }
    let count = (ctrl.count as usize).min(32);
    let mut any_manual = false;
    for item in ctrl.items.iter_mut().take(count) {
        if item.control_mode != 0 {
            item.control_mode = 0;
            item.level = 0;
            any_manual = true;
        }
    }
    if any_manual {
        let st = unsafe { set_ctrl(gpu, &mut ctrl) };
        if st != 0 {
            bail!("Could not restore GPU VBIOS fan control ({st})");
        }
    }
    Ok(())
}

/// Restore every cooler on a specific NVIDIA GPU back to VBIOS automatic control.
#[allow(dead_code)]
pub fn restore_all_fans_for(gpu_index: usize) -> Result<()> {
    let (a, gpu) = gpu_at(gpu_index)?;
    restore_fans_on_handle(a, gpu)
}

/// Restore every cooler on every enumerated NVIDIA GPU back to VBIOS automatic control.
pub fn restore_all_fans() -> Result<()> {
    let a = api()?;
    let handles = enum_gpu_handles(a)?;
    let mut errors = Vec::new();
    for (idx, gpu) in handles.into_iter().enumerate() {
        if let Err(e) = restore_fans_on_handle(a, gpu) {
            errors.push(format!("GPU {idx}: {e}"));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        bail!("{}", errors.join("; "))
    }
}

pub struct NvI2c {
    gpu: GpuHandle,
    index: usize,
    pub gpu_name: String,
    /// (vendor, device, subsystem vendor, subsystem device)
    pub pci: (u16, u16, u16, u16),
}

unsafe impl Send for NvI2c {}

pub fn gpus() -> Result<Vec<NvI2c>> {
    let a = api()?;
    let mut handles = [std::ptr::null_mut(); 64];
    let mut count = 0i32;
    if unsafe { (a.enum_gpus)(handles.as_mut_ptr(), &mut count) } != 0 {
        bail!("NvAPI_EnumPhysicalGPUs failed");
    }
    let mut out = Vec::new();
    for (index, &gpu) in handles.iter().take(count.max(0) as usize).enumerate() {
        let (mut dev, mut sub, mut rev, mut ext) = (0u32, 0u32, 0u32, 0u32);
        if unsafe { (a.pci_ids)(gpu, &mut dev, &mut sub, &mut rev, &mut ext) } != 0 {
            continue;
        }
        let gpu_name = gpu_full_name(a, gpu).unwrap_or_else(|| format!("NVIDIA GPU {}", index + 1));
        out.push(NvI2c {
            gpu,
            index,
            gpu_name,
            pci: ((dev & 0xFFFF) as u16, (dev >> 16) as u16, (sub & 0xFFFF) as u16, (sub >> 16) as u16),
        });
    }
    Ok(out)
}

impl SmBus for NvI2c {
    fn name(&self) -> String {
        format!("NVIDIA GPU {} I2C", self.index)
    }

    fn xfer(&mut self, addr: u8, rw: u8, cmd: u8, size: u8, data: &mut SmbusData) -> Result<()> {
        let a = api()?;
        let mut reg = cmd;
        let mut buf = [0u8; 32];
        let mut info = I2cInfoV3 {
            version: (std::mem::size_of::<I2cInfoV3>() as u32) | (3 << 16),
            display_mask: 0,
            is_ddc_port: 0,
            i2c_dev_address: addr << 1,
            i2c_reg_address: &mut reg,
            reg_addr_size: 1,
            data: buf.as_mut_ptr(),
            size: 0,
            i2c_speed: 0xFFFF,
            i2c_speed_khz: 0,
            port_id: 1,
            is_port_id_set: 1,
        };
        match size {
            BYTE => {
                info.reg_addr_size = 0;
                buf[0] = cmd;
                info.size = 1;
            }
            BYTE_DATA => {
                buf[0] = data[0];
                info.size = 1;
            }
            WORD_DATA => {
                buf[..2].copy_from_slice(&data[..2]);
                info.size = 2;
            }
            BLOCK_DATA => {
                let n = (data[0] as usize).min(31);
                buf[0] = n as u8;
                buf[1..1 + n].copy_from_slice(&data[1..1 + n]);
                info.size = n as u32 + 1;
            }
            _ => bail!("unsupported SMBus size {size}"),
        }
        let mut unknown = 0u32;
        let st = unsafe {
            if rw == WRITE { (a.write)(self.gpu, &mut info, &mut unknown) } else { (a.read)(self.gpu, &mut info, &mut unknown) }
        };
        if st != 0 {
            bail!("NvAPI I2C error {st}");
        }
        if rw == READ {
            match size {
                BYTE | BYTE_DATA => data[0] = buf[0],
                WORD_DATA => data[..2].copy_from_slice(&buf[..2]),
                _ => {}
            }
        }
        Ok(())
    }
}
