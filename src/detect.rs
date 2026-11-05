//! Finds every supported device on this PC.

use crate::bus::{nvapi, pawnio::Piix4, SmBus};
use crate::devices::ene::{self, Ene, SharedBus};
use crate::devices::{falchion::Falchion, gladius::Gladius, DeviceKind, RgbDevice};
use std::sync::Arc;

pub struct Detected {
    pub devices: Vec<Box<dyn RgbDevice>>,
    /// Human-readable notes (what was found, what failed and why).
    pub log: Vec<String>,
}

pub fn board_name() -> String {
    use windows_sys::Win32::System::Registry::{RegGetValueA, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let mut buf = [0u8; 256];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        RegGetValueA(
            HKEY_LOCAL_MACHINE,
            b"HARDWARE\\DESCRIPTION\\System\\BIOS\0".as_ptr(),
            b"BaseBoardProduct\0".as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut _,
            &mut len,
        )
    } == 0;
    if ok {
        let s: String = buf.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
        if !s.is_empty() {
            return s;
        }
    }
    "Motherboard".into()
}

pub fn detect_all() -> Detected {
    let mut devices: Vec<Box<dyn RgbDevice>> = Vec::new();
    let mut log = Vec::new();

    crate::engine::log_line("detect: usb");
    match hidapi::HidApi::new() {
        Ok(api) => {
            match Falchion::open(&api) {
                Ok(d) => devices.push(Box::new(d)),
                Err(e) => log.push(format!("Keyboard: {e}")),
            }
            match Gladius::open(&api) {
                Ok(d) => devices.push(Box::new(d)),
                Err(e) => log.push(format!("Mouse: {e}")),
            }
        }
        Err(e) => log.push(format!("USB HID unavailable: {e}")),
    }

    // Motherboard + RAM on the AMD chipset SMBus (needs PawnIO + admin).
    let board = board_name();
    let mut ram_index = 0;
    for port in 0..2u8 {
        crate::engine::log_line(&format!("detect: smbus port {port}"));
        let piix4 = match Piix4::open(port) {
            Ok(p) => p,
            Err(e) => {
                log.push(format!("SMBus port {port}: {e}"));
                continue;
            }
        };
        let is_amd = piix4.pci_vendor == 0x1022;
        let asus_board = matches!(piix4.pci_sub_vendor, 0x1043 | 0 | 0xFFFF);
        let bus: SharedBus = Arc::new(parking_lot::FairMutex::new(Box::new(piix4) as Box<dyn SmBus>));
        let mut used: Vec<u8> = Vec::new();

        crate::engine::log_line("detect: ram");
        if is_amd {
            {
                let mut b = bus.lock();
                ene::remap_ram(b.as_mut());
            }
            for addr in ene::RAM_ADDRESSES {
                let found = ene::probe(bus.lock().as_mut(), addr);
                if !found {
                    continue;
                }
                ram_index += 1;
                match Ene::open(bus.clone(), addr, DeviceKind::Ram, format!("RAM stick {ram_index}")) {
                    Ok(d) => {
                        used.push(addr);
                        devices.push(Box::new(d));
                    }
                    Err(e) => {
                        ram_index -= 1;
                        log.push(format!("RAM at 0x{addr:02X}: {e}"));
                    }
                }
            }
        }
        crate::engine::log_line("detect: motherboard");
        if asus_board {
            for addr in ene::MOBO_ADDRESSES {
                if used.contains(&addr) || !ene::probe(bus.lock().as_mut(), addr) {
                    continue;
                }
                match Ene::open(bus.clone(), addr, DeviceKind::Motherboard, board.clone()) {
                    Ok(d) => {
                        used.push(addr);
                        devices.push(Box::new(d));
                    }
                    Err(e) => log.push(format!("Motherboard at 0x{addr:02X}: {e}")),
                }
            }
        }
    }

    // ASUS NVIDIA graphics cards: ENE controller at 0x67 on the GPU's I2C bus.
    crate::engine::log_line("detect: gpu");
    match nvapi::gpus() {
        Ok(gpus) => {
            for gpu in gpus {
                let (ven, _dev, sub_ven, _sub_dev) = gpu.pci;
                if ven != 0x10DE || sub_ven != 0x1043 {
                    continue;
                }
                let bus: SharedBus = Arc::new(parking_lot::FairMutex::new(Box::new(gpu) as Box<dyn SmBus>));
                if !ene::probe(bus.lock().as_mut(), 0x67) {
                    log.push("GPU: no ENE lighting controller at 0x67".into());
                    continue;
                }
                match Ene::open(bus, 0x67, DeviceKind::Gpu, "ROG Strix RTX 3060".into()) {
                    Ok(d) => devices.push(Box::new(d)),
                    Err(e) => log.push(format!("GPU: {e}")),
                }
            }
        }
        Err(e) => log.push(format!("NVIDIA API: {e}")),
    }

    for d in &devices {
        log.push(format!("Found {} ({} LEDs)", d.name(), d.led_count()));
        for header in d.rgb_headers() {
            log.push(format!("RGB Header {}: 12V RGB output (connected lights cannot be detected)", header.number));
        }
    }
    Detected { devices, log }
}
