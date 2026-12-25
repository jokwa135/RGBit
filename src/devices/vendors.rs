//! USB vendor lookup and brand/category inference for multi-vendor hardware detection.

use super::DeviceKind;

/// Map common USB Vendor IDs to clean user-facing brand names.
pub fn brand_from_vid(vid: u16) -> Option<&'static str> {
    match vid {
        0x0B05 => Some("ASUS"),
        0x1532 => Some("Razer"),
        0x046D => Some("Logitech"),
        0x1B1C => Some("Corsair"),
        0x1038 => Some("SteelSeries"),
        0x0951 | 0x03F0 => Some("HyperX"),
        0x3434 => Some("Keychron"),
        0x258A | 0x320F => Some("Glorious"),
        0x31E3 => Some("Wooting"),
        0x04D9 | 0x3233 => Some("Ducky"),
        0x2516 => Some("Cooler Master"),
        0x1E71 => Some("NZXT"),
        0x0CF2 => Some("Lian Li"),
        0x1462 | 0x0DB0 => Some("MSI"),
        0x048D | 0x1044 => Some("Gigabyte"),
        0x26CE => Some("ASRock"),
        0x1E7D => Some("Roccat"),
        0x10F5 => Some("Turtle Beach"),
        0x0FD9 => Some("Elgato"),
        0x0471 => Some("Philips"),
        0x054C => Some("Sony"),
        0x045E => Some("Microsoft"),
        0x05AC => Some("Apple"),
        0x22D4 => Some("Govee"),
        0x3554 => Some("Attack Shark"),
        0x248A => Some("Royal Kludge"),
        0x0C45 | 0x3151 => Some("Redragon"),
        0x2F68 => Some("Epomaker"),
        0x1A2C => Some("Generic USB"),
        _ => None,
    }
}

/// Infer a clean brand label from a device/manufacturer/product string.
pub fn infer_brand_from_name(name: &str) -> String {
    let u = name.to_ascii_uppercase();
    if u.contains("ROG ") || u.starts_with("ROG") {
        return "ASUS ROG".into();
    }
    if u.contains("TUF ") || u.starts_with("TUF") {
        return "ASUS TUF".into();
    }
    for (needle, brand) in [
        ("ASUS", "ASUS"),
        ("RAZER", "Razer"),
        ("LOGITECH", "Logitech"),
        ("CORSAIR", "Corsair"),
        ("STEELSERIES", "SteelSeries"),
        ("HYPERX", "HyperX"),
        ("KEYCHRON", "Keychron"),
        ("GLORIOUS", "Glorious"),
        ("WOOTING", "Wooting"),
        ("DUCKY", "Ducky"),
        ("COOLER MASTER", "Cooler Master"),
        ("NZXT", "NZXT"),
        ("LIAN LI", "Lian Li"),
        ("MSI", "MSI"),
        ("GIGABYTE", "Gigabyte"),
        ("AORUS", "Gigabyte"),
        ("ASROCK", "ASRock"),
        ("ROCCAT", "Roccat"),
        ("ELGATO", "Elgato"),
        ("GOVEE", "Govee"),
        ("WLED", "WLED"),
        ("TRIDENT", "G.Skill"),
        ("G.SKILL", "G.Skill"),
        ("KINGSTON", "Kingston"),
        ("CRUCIAL", "Crucial"),
        ("NVIDIA", "NVIDIA"),
        ("GEFORCE", "NVIDIA"),
        ("RADEON", "AMD"),
        ("AMD", "AMD"),
        ("INTEL", "Intel"),
        ("MELK", "BLE Strip"),
        ("ELK-BLE", "BLE Strip"),
        ("TRIONES", "BLE Strip"),
    ] {
        if u.contains(needle) {
            return brand.into();
        }
    }
    "Generic".into()
}

/// Resolve the best display brand using USB VID, manufacturer string, and product string.
pub fn resolve_brand(vid: u16, manufacturer: Option<&str>, product: Option<&str>) -> String {
    if let Some(p) = product {
        let inferred = infer_brand_from_name(p);
        if inferred != "Generic" {
            return inferred;
        }
    }
    if let Some(m) = manufacturer {
        let trimmed = m.trim();
        if !trimmed.is_empty() {
            let inferred = infer_brand_from_name(trimmed);
            if inferred != "Generic" {
                return inferred;
            }
            return trimmed.to_string();
        }
    }
    brand_from_vid(vid).unwrap_or("Generic").to_string()
}

/// Infer a `DeviceKind` from a product string and optional HID usage page/usage.
pub fn infer_kind(product: &str, usage_page: u16, usage: u16) -> DeviceKind {
    let u = product.to_ascii_uppercase();
    if u.contains("KEYBOARD")
        || u.contains("KEYCHRON")
        || u.contains("FALCHION")
        || u.contains("WOOTING")
        || u.contains("HUNTSMAN")
        || u.contains("BLACKWIDOW")
        || u.contains("APEX")
        || u.contains("K70")
        || u.contains("K65")
    {
        return DeviceKind::Keyboard;
    }
    if u.contains("MOUSE")
        || u.contains("GLADIUS")
        || u.contains("DEATHADDER")
        || u.contains("VIPER")
        || u.contains("BASILISK")
        || u.contains("SUPERLIGHT")
        || u.contains("G502")
        || u.contains("AEROS")
    {
        return DeviceKind::Mouse;
    }
    if u.contains("HEADSET")
        || u.contains("HEADPHONE")
        || u.contains("AUDIO")
        || u.contains("ARCTIS")
        || u.contains("CLOUD ")
        || u.contains("VIRTUOSO")
        || u.contains("BARRACUDA")
    {
        return DeviceKind::Headset;
    }
    if u.contains("STRIP") || u.contains("WLED") || u.contains("GOVEE") || u.contains("LIGHTBAR") || u.contains("LAMP") {
        return DeviceKind::LightStrip;
    }
    if u.contains("FAN") || u.contains("COOLER") || u.contains("AIO") || u.contains("KRAKEN") {
        return DeviceKind::Fan;
    }
    if u.contains("HUB") || u.contains("NODE") || u.contains("COMMANDER") || u.contains("CONTROLLER") {
        return DeviceKind::Controller;
    }
    if usage_page == 0x01 && usage == 0x06 {
        return DeviceKind::Keyboard;
    }
    if usage_page == 0x01 && usage == 0x02 {
        return DeviceKind::Mouse;
    }
    DeviceKind::Accessory
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendor_and_kind_inference_covers_common_peripherals() {
        assert_eq!(resolve_brand(0x1532, None, Some("Razer Huntsman V3")), "Razer");
        assert_eq!(resolve_brand(0x046D, None, Some("PRO X SUPERLIGHT")), "Logitech");
        assert_eq!(resolve_brand(0x0B05, Some("ASUSTeK"), Some("ROG Falchion Ace")), "ASUS ROG");
        assert_eq!(infer_kind("Keychron Q1 Pro", 0x59, 1), DeviceKind::Keyboard);
        assert_eq!(infer_kind("G502 X Plus Mouse", 0x59, 1), DeviceKind::Mouse);
        assert_eq!(infer_kind("Govee Glide Wall Light", 0, 0), DeviceKind::LightStrip);
    }
}
