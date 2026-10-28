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
type FnI2c = unsafe extern "C" fn(GpuHandle, *mut I2cInfoV3, *mut u32) -> i32;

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
    write: FnI2c,
    read: FnI2c,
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
        let init: FnInit = std::mem::transmute(get(0x0150_E828)?);
        if init() != 0 {
            return Err("NvAPI_Initialize failed".into());
        }
        Ok(Api {
            enum_gpus: std::mem::transmute(get(0xE5AC_921F)?),
            pci_ids: std::mem::transmute(get(0x2DDF_B66E)?),
            write: std::mem::transmute(get(0x283A_C65A)?),
            read: std::mem::transmute(get(0x4D7B_0709)?),
            _lib: lib,
        })
    })
    .as_ref()
    .map_err(|e| anyhow!("{e}"))
}

pub struct NvI2c {
    gpu: GpuHandle,
    index: usize,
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
        out.push(NvI2c {
            gpu,
            index,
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
