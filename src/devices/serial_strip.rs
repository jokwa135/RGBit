//! Serial COM port enumeration and Adalight LED strip driver (Arduino, ESP32, RP2040).
//! Uses Win32 Registry + native serial file I/O directly with zero extra crates.

use super::{ColourOrder, DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone};
use crate::color::Rgb;
use anyhow::{bail, Result};
use std::ptr;
use windows_sys::Win32::Devices::Communication::{
    GetCommState, SetCommState, SetCommTimeouts, COMMTIMEOUTS, DCB,
};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, WriteFile, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ,
};

#[derive(Clone, Debug)]
pub struct SerialPortInfo {
    pub port: String,
    #[allow(dead_code)]
    pub device_path: String,
}

/// Enumerate active Windows serial COM ports from HKLM\HARDWARE\DEVICEMAP\SERIALCOMM.
pub fn list_ports() -> Vec<SerialPortInfo> {
    let mut out = Vec::new();
    let subkey: Vec<u16> = "HARDWARE\\DEVICEMAP\\SERIALCOMM\0".encode_utf16().collect();
    let mut hkey: HKEY = ptr::null_mut();
    let st = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut hkey) };
    if st != 0 {
        return out;
    }
    let mut idx = 0u32;
    loop {
        let mut name_buf = [0u16; 256];
        let mut name_len = name_buf.len() as u32;
        let mut data_buf = [0u16; 256];
        let mut data_bytes = (data_buf.len() * 2) as u32;
        let mut kind = 0u32;
        let r = unsafe {
            RegEnumValueW(
                hkey,
                idx,
                name_buf.as_mut_ptr(),
                &mut name_len,
                ptr::null_mut(),
                &mut kind,
                data_buf.as_mut_ptr() as *mut u8,
                &mut data_bytes,
            )
        };
        if r != 0 {
            break;
        }
        idx += 1;
        if kind != REG_SZ {
            continue;
        }
        let dev_path = String::from_utf16_lossy(&name_buf[..name_len as usize]);
        let chars = (data_bytes as usize / 2).min(data_buf.len());
        let port = String::from_utf16_lossy(&data_buf[..chars])
            .trim_end_matches('\0')
            .to_string();
        if !port.is_empty() {
            out.push(SerialPortInfo {
                port,
                device_path: dev_path,
            });
        }
    }
    unsafe { RegCloseKey(hkey) };
    out.sort_by(|a, b| a.port.cmp(&b.port));
    out
}

/// Build an Adalight frame: `"Ada"`, count_hi, count_lo, checksum, followed by RGB triplets.
pub fn build_adalight_frame(colors: &[Rgb], leds: usize, order: ColourOrder) -> Vec<u8> {
    let count = leds.clamp(1, 2048);
    let last = (count - 1) as u16;
    let hi = (last >> 8) as u8;
    let lo = (last & 0xFF) as u8;
    let chk = hi ^ lo ^ 0x55;
    let mut buf = Vec::with_capacity(6 + count * 3);
    buf.extend_from_slice(&[b'A', b'd', b'a', hi, lo, chk]);
    for i in 0..count {
        let c = colors
            .get(i)
            .copied()
            .or_else(|| colors.last().copied())
            .unwrap_or(Rgb::BLACK);
        buf.extend_from_slice(&order.bytes(c));
    }
    buf
}

struct ComHandle(HANDLE);
unsafe impl Send for ComHandle {}

impl ComHandle {
    fn open(port: &str, baud: u32) -> Result<Self> {
        let full = if port.starts_with(r"\\.\") {
            port.to_string()
        } else {
            format!(r"\\.\{port}")
        };
        let wide: Vec<u16> = full.encode_utf16().chain(Some(0)).collect();
        let h = unsafe {
            CreateFileW(
                wide.as_ptr(),
                FILE_GENERIC_WRITE,
                0,
                ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                ptr::null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE || h.is_null() {
            bail!("Could not open serial port {port}");
        }
        unsafe {
            let mut dcb: DCB = std::mem::zeroed();
            dcb.DCBlength = std::mem::size_of::<DCB>() as u32;
            if GetCommState(h, &mut dcb) != 0 {
                dcb.BaudRate = baud;
                dcb.ByteSize = 8;
                dcb.Parity = 0; // NOPARITY
                dcb.StopBits = 0; // ONESTOPBIT
                let _ = SetCommState(h, &dcb);
            }
            let timeouts = COMMTIMEOUTS {
                ReadIntervalTimeout: 50,
                ReadTotalTimeoutMultiplier: 0,
                ReadTotalTimeoutConstant: 50,
                WriteTotalTimeoutMultiplier: 0,
                WriteTotalTimeoutConstant: 200,
            };
            let _ = SetCommTimeouts(h, &timeouts);
        }
        Ok(Self(h))
    }

    fn write_all(&self, data: &[u8]) -> Result<()> {
        let mut written = 0u32;
        let ok = unsafe {
            WriteFile(
                self.0,
                data.as_ptr(),
                data.len() as u32,
                &mut written,
                ptr::null_mut(),
            )
        };
        if ok == 0 || written as usize != data.len() {
            bail!("Serial write failed");
        }
        Ok(())
    }
}

impl Drop for ComHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(self.0) };
        }
    }
}

pub struct SerialStrip {
    id: String,
    name: String,
    brand: String,
    kind: DeviceKind,
    port: String,
    baud: u32,
    leds: usize,
    order: ColourOrder,
    handle: Option<ComHandle>,
}

impl SerialStrip {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: String,
        name: String,
        brand: String,
        kind: DeviceKind,
        port: String,
        baud: u32,
        leds: usize,
        order: ColourOrder,
    ) -> Self {
        Self {
            id,
            name,
            brand,
            kind,
            port,
            baud: if baud == 0 { 115_200 } else { baud },
            leds: leds.clamp(1, 2048),
            order,
            handle: None,
        }
    }

    fn send(&mut self, frame: &[u8]) -> Result<()> {
        if self.handle.is_none() {
            self.handle = Some(ComHandle::open(&self.port, self.baud)?);
        }
        let res = self.handle.as_ref().unwrap().write_all(frame);
        if res.is_err() {
            self.handle = None;
        }
        res
    }
}

impl RgbDevice for SerialStrip {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn brand(&self) -> String {
        self.brand.clone()
    }
    fn transport(&self) -> Transport {
        Transport::Serial
    }
    fn kind(&self) -> DeviceKind {
        self.kind
    }
    fn capabilities(&self) -> DeviceCapabilities {
        DeviceCapabilities {
            direct_rgb: true,
            colour_order: true,
            custom_wired: true,
            identify_blink: true,
            ..Default::default()
        }
    }
    fn zones(&self) -> Vec<Zone> {
        vec![Zone {
            name: format!("{} Strip", self.port),
            leds: self.leds,
        }]
    }
    fn supports_colour_order(&self) -> bool {
        true
    }
    fn set_colour_order(&mut self, order: ColourOrder) {
        self.order = order;
    }
    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        let frame = build_adalight_frame(colors, self.leds, self.order);
        self.send(&frame)
    }
    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        let colors = crate::engine::frame(effect, speed, 0.0, &self.led_positions());
        self.set_leds(&colors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adalight_frame_computes_magic_count_and_checksum() {
        let frame = build_adalight_frame(&[Rgb::new(1, 2, 3)], 10, ColourOrder::Rgb);
        assert_eq!(&frame[..6], &[b'A', b'd', b'a', 0x00, 0x09, 0x09 ^ 0x55]);
        assert_eq!(frame.len(), 6 + 30);
        assert_eq!(&frame[6..9], &[1, 2, 3]);
    }
}
