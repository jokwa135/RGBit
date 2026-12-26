//! Finds every supported device on this PC across USB HID, LampArray, SMBus, GPU I2C,
//! Bluetooth LE, and user-wired custom devices.

use crate::bus::{
    nvapi,
    pawnio::{I801, Piix4},
    SmBus,
};
use crate::config::CustomDeviceSpec;
use crate::devices::ble_strip::{self, BleStrip};
use crate::devices::corsair;
use crate::devices::ene::{self, Ene, SharedBus};
use crate::devices::lamparray::LampArrayDevice;
use crate::devices::logitech;
use crate::devices::razer;
use crate::devices::{falchion::Falchion, gladius::Gladius, headset::TufH3, DeviceKind, RgbDevice};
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
            c"HARDWARE\\DESCRIPTION\\System\\BIOS".as_ptr().cast(),
            c"BaseBoardProduct".as_ptr().cast(),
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
    detect_all_with_custom(&[])
}

pub fn detect_all_with_custom(custom: &[CustomDeviceSpec]) -> Detected {
    let mut devices: Vec<Box<dyn RgbDevice>> = Vec::new();
    let mut log = Vec::new();
    let mut claimed_vid_pid: Vec<(u16, u16)> = Vec::new();

    crate::engine::log_line("detect: usb");
    match hidapi::HidApi::new() {
        Ok(api) => {
            if let Ok(d) = Falchion::open(&api) {
                claimed_vid_pid.push((crate::devices::falchion::VID, crate::devices::falchion::PID));
                devices.push(Box::new(d));
            }
            if let Ok(d) = Gladius::open(&api) {
                claimed_vid_pid.push((crate::devices::gladius::VID, crate::devices::gladius::PID));
                devices.push(Box::new(d));
            }
            if let Ok(d) = TufH3::open(&api) {
                claimed_vid_pid.push((crate::devices::headset::VID, crate::devices::headset::PID));
                devices.push(Box::new(d));
            }

            // Native multi-vendor USB HID drivers (Logitech G HID++ 2.0, Razer Chroma,
            // Corsair iCUE/Bragi, SteelSeries Prism, QMK/VIA keyboards).
            let mut add_native_hid = |found: Vec<Box<dyn RgbDevice>>| {
                for dev in found {
                    let id = dev.id();
                    if let Some((v, p)) = parse_vid_pid_from_id(&id) {
                        claimed_vid_pid.push((v, p));
                    }
                    if !devices.iter().any(|existing| existing.id() == id) {
                        devices.push(dev);
                    }
                }
            };
            add_native_hid(logitech::detect_all(&api));
            add_native_hid(razer::detect_all(&api));
            add_native_hid(corsair::detect_all(&api));

            // Standard Windows Dynamic Lighting / USB HID LampArray devices (any vendor).
            let (lamps, lamp_log) = LampArrayDevice::detect_all(&api, &claimed_vid_pid);
            log.extend(lamp_log);
            for lamp in lamps {
                devices.push(Box::new(lamp));
            }
        }
        Err(e) => log.push(format!("USB HID unavailable: {e}")),
    }

    // Motherboard + RAM on SMBus (needs PawnIO + admin; silently skipped if unavailable).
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
        let bus: SharedBus =
            Arc::new(parking_lot::FairMutex::new(Box::new(piix4) as Box<dyn SmBus>));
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
                match Ene::open(
                    bus.clone(),
                    addr,
                    DeviceKind::Ram,
                    format!("Memory Module {ram_index}"),
                ) {
                    Ok(d) => {
                        used.push(addr);
                        devices.push(Box::new(d));
                    }
                    Err(e) => {
                        ram_index -= 1;
                        log.push(format!("Memory at 0x{addr:02X}: {e}"));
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

    // Intel PCH SMBus (I801) when running on an Intel chipset with SmbusI801.bin present.
    if !devices.iter().any(|d| matches!(d.kind(), DeviceKind::Motherboard | DeviceKind::Ram)) {
        crate::engine::log_line("detect: smbus i801");
        match I801::open() {
            Ok(i801) => {
                let bus: SharedBus =
                    Arc::new(parking_lot::FairMutex::new(Box::new(i801) as Box<dyn SmBus>));
                let mut used: Vec<u8> = Vec::new();
                for addr in ene::RAM_ADDRESSES {
                    if !ene::probe(bus.lock().as_mut(), addr) {
                        continue;
                    }
                    ram_index += 1;
                    match Ene::open(
                        bus.clone(),
                        addr,
                        DeviceKind::Ram,
                        format!("Memory Module {ram_index}"),
                    ) {
                        Ok(d) => {
                            used.push(addr);
                            devices.push(Box::new(d));
                        }
                        Err(e) => {
                            ram_index -= 1;
                            log.push(format!("Intel SMBus Memory at 0x{addr:02X}: {e}"));
                        }
                    }
                }
                for addr in ene::MOBO_ADDRESSES {
                    if used.contains(&addr) || !ene::probe(bus.lock().as_mut(), addr) {
                        continue;
                    }
                    match Ene::open(bus.clone(), addr, DeviceKind::Motherboard, board.clone()) {
                        Ok(d) => {
                            used.push(addr);
                            devices.push(Box::new(d));
                        }
                        Err(e) => log.push(format!("Intel SMBus Motherboard at 0x{addr:02X}: {e}")),
                    }
                }
            }
            Err(e) => log.push(format!("SMBus I801: {e}")),
        }
    }

    // NVIDIA graphics cards with ENE lighting controller on GPU I2C.
    crate::engine::log_line("detect: gpu");
    match nvapi::gpus() {
        Ok(gpus) => {
            for gpu in gpus {
                let (ven, _dev, sub_ven, _sub_dev) = gpu.pci;
                if ven != 0x10DE || sub_ven != 0x1043 {
                    continue;
                }
                let gpu_name = gpu.gpu_name.clone();
                let bus: SharedBus =
                    Arc::new(parking_lot::FairMutex::new(Box::new(gpu) as Box<dyn SmBus>));
                if !ene::probe(bus.lock().as_mut(), 0x67) {
                    log.push(format!("GPU ({gpu_name}): no ENE lighting controller at 0x67"));
                    continue;
                }
                match Ene::open(bus, 0x67, DeviceKind::Gpu, gpu_name) {
                    Ok(d) => devices.push(Box::new(d)),
                    Err(e) => log.push(format!("GPU: {e}")),
                }
            }
        }
        Err(e) => log.push(format!("NVIDIA API: {e}")),
    }

    // Bluetooth LE light strips (ELK-BLEDOM / MELK / Triones / MagicHome).
    crate::engine::log_line("detect: bluetooth strips");
    match ble_strip::scan(std::time::Duration::from_secs(3)) {
        Ok(found) if found.is_empty() => log.push("Bluetooth: no light strips found".into()),
        Ok(found) => devices.extend(
            found
                .into_iter()
                .map(|f| Box::new(BleStrip::new(f)) as Box<dyn RgbDevice>),
        ),
        Err(e) => log.push(format!("Bluetooth: {e}")),
    }

    // User-wired custom devices (WLED, Govee LAN, BLE, Serial Adalight, Custom USB HID).
    for spec in custom {
        match crate::discover::instantiate_custom(spec) {
            Ok(dev) => {
                let id = dev.id();
                if !devices.iter().any(|d| d.id() == id) {
                    devices.push(dev);
                }
            }
            Err(e) => log.push(format!("Custom device {}: {e}", spec.name)),
        }
    }

    for d in &devices {
        log.push(format!("Found {} [{}] ({} LEDs)", d.name(), d.brand(), d.led_count()));
        for header in d.rgb_headers() {
            log.push(format!(
                "RGB Header {}: 12V RGB output (connected lights cannot be detected)",
                header.number
            ));
        }
    }
    Detected { devices, log }
}

/// Extract `(vid, pid)` from standardized native driver IDs like
/// `"logitech:c08b:ff"`, `"razer:1532:0084"`, `"corsair:1b1c:1b74"`, `"via:3434:0121"`.
fn parse_vid_pid_from_id(id: &str) -> Option<(u16, u16)> {
    let parts: Vec<&str> = id.split(':').collect();
    if parts.len() >= 3 {
        if let (Ok(v), Ok(p)) = (u16::from_str_radix(parts[1], 16), u16::from_str_radix(parts[2], 16))
        {
            if v != 0 && p != 0 {
                return Some((v, p));
            }
        }
    }
    if parts.len() >= 2 && parts[0] == "logitech" {
        if let Ok(p) = u16::from_str_radix(parts[1], 16) {
            return Some((logitech::VID, p));
        }
    }
    None
}
