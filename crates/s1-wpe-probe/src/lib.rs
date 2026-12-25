//! UI-S1.5 probe (plan/03 §5.4): can a WPE WebKit page be drawn as a GPUI texture on native
//! Wayland, with clicks and typing forwarded to it? The pure parts live here so they are tested
//! on every platform; the app itself (src/app.rs) needs WPE and builds only where it is found.

/// The X keysym WPE expects in `wpe_input_keyboard_event::key_code`, from a GPUI keystroke.
/// Named keys first; otherwise the typed character, by the xkb rule (Latin-1 is the code point,
/// the rest is 0x0100_0000 + code point).
pub fn keysym(key: &str, key_char: Option<&str>) -> Option<u32> {
    let named = match key {
        "backspace" => Some(0xff08),
        "tab" => Some(0xff09),
        "enter" => Some(0xff0d),
        "escape" => Some(0xff1b),
        "home" => Some(0xff50),
        "left" => Some(0xff51),
        "up" => Some(0xff52),
        "right" => Some(0xff53),
        "down" => Some(0xff54),
        "end" => Some(0xff57),
        "delete" => Some(0xffff),
        "space" => Some(0x20),
        _ => None,
    };
    if named.is_some() {
        return named;
    }
    let text = key_char.unwrap_or(key);
    let mut chars = text.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let cp = c as u32;
    match cp {
        0x20..=0x7e | 0xa0..=0xff => Some(cp),
        0x100.. => Some(0x0100_0000 | cp),
        _ => None,
    }
}

/// wl_shm formats WPE hands over (both are BGRA bytes in memory on little-endian machines).
pub const SHM_ARGB8888: u32 = 0;
pub const SHM_XRGB8888: u32 = 1;

/// Copies a wl_shm frame (rows `stride` bytes apart) into tightly packed BGRA, which is what
/// GPUI's `RenderImage` holds. XRGB gets an opaque alpha. Other formats are refused.
pub fn copy_frame(
    src: &[u8],
    width: u32,
    height: u32,
    stride: u32,
    format: u32,
) -> Option<Vec<u8>> {
    if format != SHM_ARGB8888 && format != SHM_XRGB8888 {
        return None;
    }
    let (w, h, stride) = (width as usize, height as usize, stride as usize);
    let row = w.checked_mul(4)?;
    if stride < row || src.len() < stride.checked_mul(h.checked_sub(1)?)? + row {
        return None;
    }
    let mut out = Vec::with_capacity(row * h);
    for y in 0..h {
        out.extend_from_slice(&src[y * stride..y * stride + row]);
    }
    if format == SHM_XRGB8888 {
        for px in out.as_chunks_mut::<4>().0 {
            px[3] = 0xff;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keysyms() {
        assert_eq!(keysym("a", Some("a")), Some(0x61));
        assert_eq!(keysym("m", Some("M")), Some(0x4d));
        assert_eq!(keysym("backspace", None), Some(0xff08));
        assert_eq!(keysym("space", Some(" ")), Some(0x20));
        assert_eq!(keysym("e", Some("é")), Some(0xe9));
        assert_eq!(keysym("s", Some("ş")), Some(0x0100_015f));
        assert_eq!(keysym("f1", None), None);
        assert_eq!(keysym("shift", None), None);
    }

    #[test]
    fn copies_rows_and_drops_padding() {
        // 2x2, stride 12: 8 bytes of pixels and 4 of padding per row.
        let src = [
            1, 2, 3, 4, 5, 6, 7, 8, 0xee, 0xee, 0xee, 0xee, //
            9, 10, 11, 12, 13, 14, 15, 16, 0xee, 0xee, 0xee, 0xee,
        ];
        let out = copy_frame(&src, 2, 2, 12, SHM_ARGB8888).unwrap();
        assert_eq!(out, (1..=16).collect::<Vec<u8>>());
        let out = copy_frame(&src, 2, 2, 12, SHM_XRGB8888).unwrap();
        assert_eq!(out[3], 0xff);
        assert_eq!(out[15], 0xff);
        assert_eq!(out[2], 3);
    }

    #[test]
    fn refuses_bad_frames() {
        assert_eq!(copy_frame(&[0; 8], 2, 1, 8, 0x3432_5258), None); // another fourcc
        assert_eq!(copy_frame(&[0; 8], 2, 1, 4, SHM_ARGB8888), None); // stride < row
        assert_eq!(copy_frame(&[0; 8], 2, 2, 8, SHM_ARGB8888), None); // too short
        assert_eq!(copy_frame(&[], 0, 0, 0, SHM_ARGB8888), None);
    }
}
