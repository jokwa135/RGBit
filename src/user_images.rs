//! User-uploaded custom peripheral images stored beside the app (`<app_dir>/device-images`)
//! and served over `rgbit://user-img/<filename>`.

use anyhow::{anyhow, bail, Context, Result};
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Maximum decoded image payload size (2 MiB).
pub const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;

const MAX_STEM_LEN: usize = 64;
const MAX_B64_CHARS: usize = ((MAX_IMAGE_BYTES + 2) / 3) * 4;
const ALLOWED_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "svg"];

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Default storage directory next to the RGBit executable (`<app_dir>/device-images`).
pub fn default_images_dir() -> PathBuf {
    crate::bus::pawnio::app_dir().join("device-images")
}

/// Convert an arbitrary device ID into a deterministic, traversal-safe ASCII filename stem
/// (`[a-z0-9_-]`, capped at 64 chars, fallback `"device"`).
pub fn sanitize_device_key(device_id: &str) -> String {
    let mut stem = String::with_capacity(device_id.len().min(MAX_STEM_LEN));
    let mut last_was_sep = false;

    for ch in device_id.chars() {
        if stem.len() >= MAX_STEM_LEN {
            break;
        }
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() || lower == '-' {
            stem.push(lower);
            last_was_sep = false;
        } else if lower == '_' || !stem.is_empty() {
            if !last_was_sep {
                stem.push('_');
                last_was_sep = true;
            }
        }
    }

    let trimmed = stem.trim_matches(|c| c == '_' || c == '-');
    let mut clean = if trimmed.is_empty() {
        "device".to_string()
    } else {
        trimmed.to_string()
    };

    if is_windows_reserved_stem(&clean) {
        clean.insert_str(0, "dev_");
        if clean.len() > MAX_STEM_LEN {
            clean.truncate(MAX_STEM_LEN);
        }
    }

    clean
}

/// Validate a relative image filename before touching disk.
/// Rejects path separators, `..`, leading dots, drive/ADS colons, control chars,
/// Windows reserved device names, and non-allowlisted extensions.
pub fn validate_filename(name: &str) -> Result<&str> {
    if name.is_empty() || name.trim() != name {
        bail!("invalid image filename");
    }
    if name.starts_with('.')
        || name.contains("..")
        || name.contains(['/', '\\', ':', '\0'])
        || name.bytes().any(|b| b.is_ascii_control())
    {
        bail!("unsafe image filename: {name}");
    }

    let mut components = Path::new(name).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => {}
        _ => bail!("unsafe image path component: {name}"),
    }

    let (stem, ext) = name
        .rsplit_once('.')
        .ok_or_else(|| anyhow!("image filename missing extension: {name}"))?;

    if stem.is_empty()
        || stem.starts_with('.')
        || stem.ends_with('.')
        || stem.ends_with(' ')
        || is_windows_reserved_stem(stem.split('.').next().unwrap_or(stem))
    {
        bail!("invalid image filename stem: {name}");
    }

    if !ALLOWED_EXTS.iter().any(|allowed| ext.eq_ignore_ascii_case(allowed)) {
        bail!("unsupported image extension: .{ext}");
    }

    Ok(name)
}

/// Detect and validate an image payload by magic bytes, returning `(extension, mime_type)`.
/// Enforces `MAX_IMAGE_BYTES` and rejects SVGs containing active script/XSS constructs.
pub fn detect_image_format(bytes: &[u8]) -> Result<(&'static str, &'static str)> {
    if bytes.is_empty() {
        bail!("image payload is empty");
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        bail!("image payload exceeds maximum size of {MAX_IMAGE_BYTES} bytes");
    }

    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Ok(("png", "image/png"));
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Ok(("jpg", "image/jpeg"));
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok(("webp", "image/webp"));
    }

    if let Ok(text) = std::str::from_utf8(bytes) {
        let root = skip_xml_prolog(text);
        if starts_with_svg_tag(root) {
            validate_safe_svg(text)?;
            return Ok(("svg", "image/svg+xml"));
        }
    }

    bail!("unsupported or unrecognized image format")
}

/// Strictly decode standard RFC 4648 base64 (padded or unpadded), stripping an optional
/// `data:image/...;base64,` prefix and ignoring ASCII whitespace.
/// Rejects invalid characters, malformed padding, non-canonical trailing bits, and
/// payloads exceeding `MAX_IMAGE_BYTES` before allocating oversized buffers.
pub fn decode_base64(input: &str) -> Result<Vec<u8>> {
    let payload = strip_data_url(input)?;
    if payload.len() > MAX_B64_CHARS.saturating_mul(2) {
        bail!("image payload exceeds maximum size of {MAX_IMAGE_BYTES} bytes");
    }

    let est = (payload.len().min(MAX_B64_CHARS) / 4)
        .saturating_mul(3)
        .min(MAX_IMAGE_BYTES);
    let mut out = Vec::with_capacity(est);
    let mut quad = [0u8; 4];
    let mut qlen = 0usize;
    let mut saw_pad = false;

    for byte in payload.bytes() {
        if matches!(byte, b' ' | b'\n' | b'\r' | b'\t') {
            continue;
        }
        if saw_pad {
            bail!("unexpected data after base64 padding");
        }
        quad[qlen] = byte;
        qlen += 1;
        if qlen < 4 {
            continue;
        }
        qlen = 0;

        let [a, b, c, d] = quad;
        if a == b'=' || b == b'=' {
            bail!("invalid base64 padding");
        }
        let v0 = b64_val(a)?;
        let v1 = b64_val(b)?;

        if c == b'=' {
            if d != b'=' {
                bail!("invalid base64 padding");
            }
            if (v1 & 0x0F) != 0 {
                bail!("non-canonical base64 trailing bits");
            }
            if out.len() + 1 > MAX_IMAGE_BYTES {
                bail!("image payload exceeds maximum size of {MAX_IMAGE_BYTES} bytes");
            }
            out.push((v0 << 2) | (v1 >> 4));
            saw_pad = true;
        } else if d == b'=' {
            let v2 = b64_val(c)?;
            if (v2 & 0x03) != 0 {
                bail!("non-canonical base64 trailing bits");
            }
            if out.len() + 2 > MAX_IMAGE_BYTES {
                bail!("image payload exceeds maximum size of {MAX_IMAGE_BYTES} bytes");
            }
            out.push((v0 << 2) | (v1 >> 4));
            out.push((v1 << 4) | (v2 >> 2));
            saw_pad = true;
        } else {
            let v2 = b64_val(c)?;
            let v3 = b64_val(d)?;
            if out.len() + 3 > MAX_IMAGE_BYTES {
                bail!("image payload exceeds maximum size of {MAX_IMAGE_BYTES} bytes");
            }
            out.push((v0 << 2) | (v1 >> 4));
            out.push((v1 << 4) | (v2 >> 2));
            out.push((v2 << 6) | v3);
        }
    }

    match qlen {
        0 => Ok(out),
        1 => bail!("invalid base64 length"),
        2 => {
            if quad[0] == b'=' || quad[1] == b'=' {
                bail!("invalid base64 padding");
            }
            let v0 = b64_val(quad[0])?;
            let v1 = b64_val(quad[1])?;
            if (v1 & 0x0F) != 0 {
                bail!("non-canonical base64 trailing bits");
            }
            if out.len() + 1 > MAX_IMAGE_BYTES {
                bail!("image payload exceeds maximum size of {MAX_IMAGE_BYTES} bytes");
            }
            out.push((v0 << 2) | (v1 >> 4));
            Ok(out)
        }
        3 => {
            if quad[0] == b'=' || quad[1] == b'=' || quad[2] == b'=' {
                bail!("invalid base64 padding");
            }
            let v0 = b64_val(quad[0])?;
            let v1 = b64_val(quad[1])?;
            let v2 = b64_val(quad[2])?;
            if (v2 & 0x03) != 0 {
                bail!("non-canonical base64 trailing bits");
            }
            if out.len() + 2 > MAX_IMAGE_BYTES {
                bail!("image payload exceeds maximum size of {MAX_IMAGE_BYTES} bytes");
            }
            out.push((v0 << 2) | (v1 >> 4));
            out.push((v1 << 4) | (v2 >> 2));
            Ok(out)
        }
        _ => unreachable!(),
    }
}

/// Decode, validate, and atomically save a user image for `device_id` inside `dir`.
/// Removes any prior extension for the same sanitized stem and returns `<stem>.<ext>`.
pub fn save_image_in(dir: &Path, device_id: &str, data_url_or_b64: &str) -> Result<String> {
    let bytes = decode_base64(data_url_or_b64)?;
    let (ext, _mime) = detect_image_format(&bytes)?;
    let stem = sanitize_device_key(device_id);
    let filename = format!("{stem}.{ext}");
    validate_filename(&filename)?;

    fs::create_dir_all(dir)
        .with_context(|| format!("create device image directory {}", dir.display()))?;

    let target = dir.join(&filename);
    write_atomic(&target, &bytes)?;
    remove_other_extensions(dir, &stem, ext)?;

    Ok(filename)
}

/// Validate `filename`, read the image from `dir`, re-verify its format/size, and return `(bytes, mime)`.
pub fn load_image_in(dir: &Path, filename: &str) -> Result<(Vec<u8>, &'static str)> {
    let safe = validate_filename(filename)?;
    let path = dir.join(safe);
    let meta = fs::metadata(&path).with_context(|| format!("stat device image {safe}"))?;
    if !meta.is_file() {
        bail!("device image is not a regular file: {safe}");
    }
    if meta.len() > MAX_IMAGE_BYTES as u64 {
        bail!("device image exceeds {MAX_IMAGE_BYTES} byte limit: {safe}");
    }
    let bytes = fs::read(&path).with_context(|| format!("read device image {safe}"))?;
    let (_ext, mime) = detect_image_format(&bytes)?;
    Ok((bytes, mime))
}

/// Validate `filename` and remove it from `dir` if present.
pub fn delete_image_in(dir: &Path, filename: &str) -> Result<()> {
    let safe = validate_filename(filename)?;
    let path = dir.join(safe);
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err).with_context(|| format!("delete device image {safe}")),
    }
}

/// Save a custom device image into `default_images_dir()`.
pub fn save_device_image(device_id: &str, data_url_or_b64: &str) -> Result<String> {
    save_image_in(&default_images_dir(), device_id, data_url_or_b64)
}

/// Load a custom device image from `default_images_dir()`.
pub fn load_device_image(filename: &str) -> Result<(Vec<u8>, &'static str)> {
    load_image_in(&default_images_dir(), filename)
}

/// Delete a custom device image from `default_images_dir()`.
pub fn delete_device_image(filename: &str) -> Result<()> {
    delete_image_in(&default_images_dir(), filename)
}

fn strip_data_url(input: &str) -> Result<&str> {
    let trimmed = input.trim();
    if trimmed.len() >= 5 && trimmed.as_bytes()[..5].eq_ignore_ascii_case(b"data:") {
        let Some((header, payload)) = trimmed.split_once(',') else {
            bail!("malformed data URL: missing comma");
        };
        let header_lower = header.trim().to_ascii_lowercase();
        if !header_lower.starts_with("data:image/") || !header_lower.ends_with(";base64") {
            bail!("unsupported data URL header; expected data:image/...;base64");
        }
        Ok(payload)
    } else {
        Ok(trimmed)
    }
}

fn b64_val(byte: u8) -> Result<u8> {
    match byte {
        b'A'..=b'Z' => Ok(byte - b'A'),
        b'a'..=b'z' => Ok(byte - b'a' + 26),
        b'0'..=b'9' => Ok(byte - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => bail!("invalid base64 character: 0x{byte:02x}"),
    }
}

fn is_windows_reserved_stem(stem: &str) -> bool {
    matches!(
        stem.to_ascii_lowercase().as_str(),
        "con"
            | "prn"
            | "aux"
            | "nul"
            | "com1"
            | "com2"
            | "com3"
            | "com4"
            | "com5"
            | "com6"
            | "com7"
            | "com8"
            | "com9"
            | "lpt1"
            | "lpt2"
            | "lpt3"
            | "lpt4"
            | "lpt5"
            | "lpt6"
            | "lpt7"
            | "lpt8"
            | "lpt9"
    )
}

fn skip_xml_prolog(mut s: &str) -> &str {
    s = s.strip_prefix('\u{FEFF}').unwrap_or(s);
    loop {
        s = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
        if let Some(rest) = s.strip_prefix("<!--") {
            match rest.find("-->") {
                Some(end) => s = &rest[end + 3..],
                None => return "",
            }
        } else if s.as_bytes().len() >= 2 && s.as_bytes()[0] == b'<' && s.as_bytes()[1] == b'?' {
            match s[2..].find("?>") {
                Some(end) => s = &s[2 + end + 2..],
                None => return "",
            }
        } else if s.as_bytes().len() >= 9 && s.as_bytes()[..9].eq_ignore_ascii_case(b"<!doctype") {
            match s.find('>') {
                Some(end) => s = &s[end + 1..],
                None => return "",
            }
        } else {
            return s;
        }
    }
}

fn starts_with_svg_tag(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 5
        && bytes[..4].eq_ignore_ascii_case(b"<svg")
        && matches!(bytes[4], b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'/')
}

fn validate_safe_svg(text: &str) -> Result<()> {
    let lower = text.to_ascii_lowercase();
    for forbidden in [
        "<script",
        "<foreignobject",
        "<iframe",
        "<embed",
        "<object",
        "<!entity",
        "data:text/html",
    ] {
        if lower.contains(forbidden) {
            bail!("SVG contains forbidden construct: {forbidden}");
        }
    }

    let bytes = lower.as_bytes();
    if contains_uri_scheme(bytes, b"javascript") || contains_uri_scheme(bytes, b"vbscript") {
        bail!("SVG contains forbidden script URI scheme");
    }
    if contains_event_handler(bytes) {
        bail!("SVG contains forbidden inline event handler");
    }

    Ok(())
}

fn contains_uri_scheme(lower: &[u8], scheme: &[u8]) -> bool {
    let n = scheme.len();
    if lower.len() <= n {
        return false;
    }
    for i in 0..=lower.len() - n {
        if &lower[i..i + n] == scheme {
            let mut j = i + n;
            while j < lower.len()
                && (lower[j].is_ascii_whitespace() || lower[j].is_ascii_control())
            {
                j += 1;
            }
            if j < lower.len() && lower[j] == b':' {
                return true;
            }
        }
    }
    false
}

/// Detect `on[a-z]+=` attributes (case-insensitive via pre-lowercased input), allowing whitespace before `=`.
fn contains_event_handler(lower: &[u8]) -> bool {
    let len = lower.len();
    let mut i = 0;
    while i + 3 < len {
        if lower[i] == b'o' && lower[i + 1] == b'n' && lower[i + 2].is_ascii_alphabetic() {
            let boundary_ok = i == 0
                || !(lower[i - 1].is_ascii_alphanumeric()
                    || lower[i - 1] == b'_'
                    || lower[i - 1] == b'-');
            if boundary_ok {
                let mut j = i + 2;
                while j < len && lower[j].is_ascii_alphabetic() {
                    j += 1;
                }
                while j < len && lower[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < len && lower[j] == b'=' {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

fn write_atomic(target: &Path, bytes: &[u8]) -> Result<()> {
    let parent = target
        .parent()
        .ok_or_else(|| anyhow!("target image path has no parent: {}", target.display()))?;
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".rgbit-img-{}-{seq}.tmp", std::process::id()));

    if let Err(err) = fs::write(&tmp_path, bytes) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err).with_context(|| format!("write temporary image {}", tmp_path.display()));
    }
    if let Err(err) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err).with_context(|| format!("commit image {}", target.display()));
    }
    Ok(())
}

fn remove_other_extensions(dir: &Path, stem: &str, keep_ext: &str) -> Result<()> {
    for &ext in ALLOWED_EXTS {
        if ext == keep_ext {
            continue;
        }
        let old = dir.join(format!("{stem}.{ext}"));
        match fs::remove_file(&old) {
            Ok(()) => {}
            Err(err) if err.kind() == ErrorKind::NotFound => {}
            Err(err) => {
                return Err(err)
                    .with_context(|| format!("remove replaced image {}", old.display()));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_base64(bytes: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity(((bytes.len() + 2) / 3) * 4);
        for chunk in bytes.chunks(3) {
            let b0 = chunk[0];
            let b1 = *chunk.get(1).unwrap_or(&0);
            let b2 = *chunk.get(2).unwrap_or(&0);
            out.push(TABLE[(b0 >> 2) as usize] as char);
            out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
            if chunk.len() > 1 {
                out.push(TABLE[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
            } else {
                out.push('=');
            }
            if chunk.len() > 2 {
                out.push(TABLE[(b2 & 0x3F) as usize] as char);
            } else {
                out.push('=');
            }
        }
        out
    }

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            static TEST_SEQ: AtomicU64 = AtomicU64::new(0);
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "rgbit-user-images-{label}-{}-{seq}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).expect("create test temp dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn sample_png() -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R']);
        bytes
    }

    fn sample_jpeg() -> Vec<u8> {
        vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F']
    }

    fn sample_webp() -> Vec<u8> {
        let mut bytes = b"RIFF".to_vec();
        bytes.extend_from_slice(&[0x24, 0x00, 0x00, 0x00]);
        bytes.extend_from_slice(b"WEBP");
        bytes.extend_from_slice(b"VP8 ");
        bytes
    }

    fn sample_svg() -> Vec<u8> {
        b"\xEF\xBB\xBF<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- device -->\n<svg xmlns=\"http://www.w3.org/2000/svg\" version=\"1.1\" viewBox=\"0 0 64 64\"><rect width=\"64\" height=\"64\" fill=\"#222\"/></svg>".to_vec()
    }

    #[test]
    fn base64_decodes_plain_padded_unpadded_whitespace_and_data_urls() {
        assert_eq!(decode_base64("").unwrap(), b"");
        assert_eq!(decode_base64("Zg==").unwrap(), b"f");
        assert_eq!(decode_base64("Zg").unwrap(), b"f");
        assert_eq!(decode_base64("Zm8=").unwrap(), b"fo");
        assert_eq!(decode_base64("Zm8").unwrap(), b"fo");
        assert_eq!(decode_base64("Zm9v").unwrap(), b"foo");
        assert_eq!(decode_base64("Zm9v\r\n YmFy\t").unwrap(), b"foobar");

        let data_url = "data:image/png;base64,iVBORw0KGgo=";
        assert_eq!(decode_base64(data_url).unwrap(), b"\x89PNG\r\n\x1a\n");

        let svg_url = format!("data:image/svg+xml;charset=utf-8;base64,{}", encode_base64(b"<svg/>"));
        assert_eq!(decode_base64(&svg_url).unwrap(), b"<svg/>");
    }

    #[test]
    fn base64_rejects_invalid_chars_padding_and_non_image_data_urls() {
        assert!(decode_base64("Zm$v").is_err());
        assert!(decode_base64("A").is_err());
        assert!(decode_base64("Zg=").is_err());
        assert!(decode_base64("=g==").is_err());
        assert!(decode_base64("Zg==Zg==").is_err());
        assert!(decode_base64("Zh==").is_err()); // non-zero trailing bits
        assert!(decode_base64("data:text/html;base64,PGh0bWw+").is_err());
        assert!(decode_base64("data:image/png,not-base64").is_err());
        assert!(decode_base64("data:image/png;base64").is_err());
    }

    #[test]
    fn magic_bytes_detect_png_jpeg_webp_and_safe_svg() {
        assert_eq!(detect_image_format(&sample_png()).unwrap(), ("png", "image/png"));
        assert_eq!(detect_image_format(&sample_jpeg()).unwrap(), ("jpg", "image/jpeg"));
        assert_eq!(detect_image_format(&sample_webp()).unwrap(), ("webp", "image/webp"));
        assert_eq!(detect_image_format(&sample_svg()).unwrap(), ("svg", "image/svg+xml"));
    }

    #[test]
    fn rejects_malicious_svg_unknown_magic_and_oversized_payloads() {
        let bad_svgs: &[&[u8]] = &[
            b"<svg><script>alert(1)</script></svg>",
            b"<svg><SCRIPT>alert(1)</SCRIPT></svg>",
            b"<svg onload=\"alert(1)\"></svg>",
            b"<svg><image href=\"x\" onError = \"alert(1)\"/></svg>",
            b"<svg><g/onmouseover=evil()></g></svg>",
            b"<svg><a href=\"javascript:alert(1)\"><rect/></a></svg>",
            b"<svg><a href=\"JaVaScRiPt :alert(1)\"><rect/></a></svg>",
            b"<svg><foreignObject><div>hi</div></foreignObject></svg>",
            b"<!DOCTYPE svg [<!ENTITY xxe \"boom\">]><svg/>",
        ];
        for svg in bad_svgs {
            assert!(
                detect_image_format(svg).is_err(),
                "expected SVG to be rejected: {}",
                String::from_utf8_lossy(svg)
            );
        }

        assert!(detect_image_format(b"").is_err());
        assert!(detect_image_format(b"<html><body>nope</body></html>").is_err());
        assert!(detect_image_format(&[0x00, 0x01, 0x02, 0x03, 0x04]).is_err());

        let mut oversized = sample_png();
        oversized.resize(MAX_IMAGE_BYTES + 1, 0x42);
        assert!(detect_image_format(&oversized).is_err());

        let oversized_b64 = encode_base64(&oversized);
        assert!(decode_base64(&oversized_b64).is_err());
    }

    #[test]
    fn sanitize_and_validate_prevent_path_traversal() {
        assert_eq!(sanitize_device_key("Razer BlackWidow"), "razer_blackwidow");
        assert_eq!(sanitize_device_key("hid:0x1532:0x026b"), "hid_0x1532_0x026b");
        assert_eq!(sanitize_device_key("../secret"), "secret");
        assert_eq!(sanitize_device_key("...///\\\\\\"), "device");
        assert_eq!(sanitize_device_key("CON"), "dev_con");
        assert_eq!(sanitize_device_key(&"a".repeat(120)).len(), 64);

        assert_eq!(validate_filename("razer_blackwidow.png").unwrap(), "razer_blackwidow.png");
        assert_eq!(validate_filename("mouse-1.webp").unwrap(), "mouse-1.webp");
        assert_eq!(validate_filename("photo.jpeg").unwrap(), "photo.jpeg");

        for bad in [
            "",
            "../secret.png",
            "..\\secret.png",
            "a/b.png",
            "a\\b.png",
            ".hidden.png",
            "foo..bar.png",
            "C:evil.png",
            "evil.png:ads",
            "script.html",
            "binary.exe",
            "noext",
            "con.png",
            "foo.png ",
        ] {
            assert!(
                validate_filename(bad).is_err(),
                "expected filename to be rejected: {bad:?}"
            );
        }
    }

    #[test]
    fn save_load_overwrite_extension_and_delete_roundtrip() {
        let tmp = TempDirGuard::new("roundtrip");
        let png = sample_png();
        let png_url = format!("data:image/png;base64,{}", encode_base64(&png));

        let saved_png = save_image_in(tmp.path(), "Razer BlackWidow", &png_url).unwrap();
        assert_eq!(saved_png, "razer_blackwidow.png");
        assert!(tmp.path().join(&saved_png).is_file());

        let (loaded_bytes, loaded_mime) = load_image_in(tmp.path(), &saved_png).unwrap();
        assert_eq!(loaded_bytes, png);
        assert_eq!(loaded_mime, "image/png");

        // Overwrite the same device with a WebP image and verify the old .png is removed.
        let webp = sample_webp();
        let webp_b64 = encode_base64(&webp);
        let saved_webp = save_image_in(tmp.path(), "Razer BlackWidow", &webp_b64).unwrap();
        assert_eq!(saved_webp, "razer_blackwidow.webp");
        assert!(!tmp.path().join(&saved_png).exists());
        assert!(tmp.path().join(&saved_webp).is_file());

        let (loaded_webp, webp_mime) = load_image_in(tmp.path(), &saved_webp).unwrap();
        assert_eq!(loaded_webp, webp);
        assert_eq!(webp_mime, "image/webp");

        // Delete removes the stored file and is idempotent on missing files.
        delete_image_in(tmp.path(), &saved_webp).unwrap();
        assert!(!tmp.path().join(&saved_webp).exists());
        delete_image_in(tmp.path(), &saved_webp).unwrap();
        assert!(load_image_in(tmp.path(), &saved_webp).is_err());
    }
}
