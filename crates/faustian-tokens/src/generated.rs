// ÜRETİLDİ: design/tokens/tokens.json → node design/tools/tokens.mjs. Elle düzenlemeyin; CI (design.yml) güncelliğini denetler.
// GENERATED from design/tokens/tokens.json by `node design/tools/tokens.mjs`. Do not edit by hand.

/// Straight (non-premultiplied) 8-bit RGBA, as written in the token file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// `0xRRGGBBAA`, the form GPUI's `rgba()` takes.
    pub const fn to_rgba_u32(self) -> u32 {
        ((self.r as u32) << 24) | ((self.g as u32) << 16) | ((self.b as u32) << 8) | self.a as u32
    }
}

/// One layer of a box shadow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowLayer {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Rgba,
}

/// A text style: size and line height in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub line: f32,
}

pub mod font {
    pub const UI: &str = "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI Variable Text\", \"Segoe UI\", \"Noto Sans\", Ubuntu, \"DejaVu Sans\", sans-serif";
    pub const MONO: &str = "\"SF Mono\", ui-monospace, \"Cascadia Code\", \"JetBrains Mono\", \"DejaVu Sans Mono\", Menlo, Consolas, monospace";
}

pub mod text {
    use super::TextStyle;
    pub const MICRO: TextStyle = TextStyle { size: 10.5, line: 14.0 };
    pub const META: TextStyle = TextStyle { size: 11.5, line: 16.0 };
    pub const UI: TextStyle = TextStyle { size: 13.0, line: 18.0 };
    pub const READ: TextStyle = TextStyle { size: 14.0, line: 22.0 };
    pub const H3: TextStyle = TextStyle { size: 15.0, line: 20.0 };
    pub const H2: TextStyle = TextStyle { size: 18.0, line: 24.0 };
    pub const H1: TextStyle = TextStyle { size: 26.0, line: 32.0 };
    pub const CODE: TextStyle = TextStyle { size: 12.5, line: 20.0 };
}

pub mod weight {
    pub const REGULAR: u16 = 400;
    pub const MEDIUM: u16 = 510;
    pub const SEMI: u16 = 600;
}

/// Spacing scale (`--s*`), logical pixels.
pub mod space {
    pub const S1: f32 = 4.0;
    pub const S2: f32 = 8.0;
    pub const S3: f32 = 12.0;
    pub const S4: f32 = 16.0;
    pub const S5: f32 = 20.0;
    pub const S6: f32 = 24.0;
    pub const S8: f32 = 32.0;
    pub const S10: f32 = 40.0;
    pub const S12: f32 = 48.0;
}

pub mod radius {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 6.0;
    pub const MD: f32 = 8.0;
    pub const LG: f32 = 12.0;
    pub const PILL: f32 = 999.0;
}

/// Sizes at the default (comfortable) density.
pub mod size {
    pub const TITLEBAR: f32 = 40.0;
    pub const RAIL: f32 = 256.0;
    pub const RAIL_COLLAPSED: f32 = 56.0;
    pub const PANE_HEAD: f32 = 36.0;
    pub const TAB: f32 = 34.0;
    pub const CONTROL: f32 = 28.0;
    pub const CONTROL_SM: f32 = 24.0;
    pub const CONTROL_LG: f32 = 34.0;
    pub const ROW: f32 = 30.0;
    pub const RAIL_ROW: f32 = 44.0;
    pub const HIT_MIN: f32 = 24.0;
    pub const PANE_MIN_W: f32 = 360.0;
    pub const PALETTE_W: f32 = 640.0;
    pub const DRAWER: f32 = 240.0;
}

/// Sizes that change with density; the rest of `size` stays as is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DensitySizes {
    pub titlebar: f32,
    pub pane_head: f32,
    pub tab: f32,
    pub control: f32,
    pub row: f32,
    pub rail_row: f32,
}

pub mod density {
    use super::DensitySizes;
    pub const COMFORTABLE: DensitySizes = DensitySizes {
        titlebar: super::size::TITLEBAR,
        pane_head: super::size::PANE_HEAD,
        tab: super::size::TAB,
        control: super::size::CONTROL,
        row: super::size::ROW,
        rail_row: super::size::RAIL_ROW,
    };
    pub const COMPACT: DensitySizes = DensitySizes {
        titlebar: 36.0,
        pane_head: 32.0,
        tab: 30.0,
        control: 24.0,
        row: 26.0,
        rail_row: 32.0,
    };
}

/// Durations in milliseconds. With reduced motion every duration is 0 (see `reduced`).
pub mod motion {
    pub const HOVER_MS: u32 = 80;
    pub const STATE_MS: u32 = 140;
    pub const PANEL_MS: u32 = 200;
    pub const LAYOUT_MS: u32 = 240;
    pub const PULSE_MS: u32 = 1600;
    pub const EASE_OUT: [f32; 4] = [0.2, 0.8, 0.2, 1.0];
    pub const EASE_IN_OUT: [f32; 4] = [0.6, 0.0, 0.3, 1.0];
}

/// Every color token of one theme (`color.<theme>` in the token file; `$extends` already applied).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub bg_0: Rgba,
    pub bg_1: Rgba,
    pub bg_2: Rgba,
    pub bg_3: Rgba,
    pub bg_4: Rgba,
    pub bg_sel: Rgba,
    pub overlay: Rgba,
    pub press: Rgba,
    pub line_1: Rgba,
    pub line_2: Rgba,
    pub line_3: Rgba,
    pub tx_1: Rgba,
    pub tx_2: Rgba,
    pub tx_3: Rgba,
    pub tx_4: Rgba,
    pub ember: Rgba,
    pub ember_hi: Rgba,
    pub ember_ink: Rgba,
    pub ember_on: Rgba,
    pub ember_soft: Rgba,
    pub ember_line: Rgba,
    pub focus: Rgba,
    pub ok: Rgba,
    pub ok_soft: Rgba,
    pub err: Rgba,
    pub err_soft: Rgba,
    pub info: Rgba,
    pub info_soft: Rgba,
    pub halt: Rgba,
    pub halt_soft: Rgba,
    pub idle: Rgba,
    pub diff_add: Rgba,
    pub diff_add_strong: Rgba,
    pub diff_del: Rgba,
    pub diff_del_strong: Rgba,
    pub a1: Rgba,
    pub a2: Rgba,
    pub a3: Rgba,
    pub a4: Rgba,
    pub a5: Rgba,
    pub a6: Rgba,
    pub a7: Rgba,
    pub a8: Rgba,
    pub syn_kw: Rgba,
    pub syn_fn: Rgba,
    pub syn_str: Rgba,
    pub syn_num: Rgba,
    pub syn_type: Rgba,
    pub syn_com: Rgba,
    pub syn_punc: Rgba,
    pub syn_var: Rgba,
    pub shadow_1: &'static [ShadowLayer],
    pub shadow_2: &'static [ShadowLayer],
    pub shadow_3: &'static [ShadowLayer],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThemeId {
    Dark,
    Light,
    DarkWarm,
    DarkHc,
    LightHc,
}

impl ThemeId {
    pub const ALL: [ThemeId; 5] = [ThemeId::Dark, ThemeId::Light, ThemeId::DarkWarm, ThemeId::DarkHc, ThemeId::LightHc];

    /// The name used in `data-theme` and in the token file.
    pub const fn name(self) -> &'static str {
        match self {
            ThemeId::Dark => "dark",
            ThemeId::Light => "light",
            ThemeId::DarkWarm => "dark-warm",
            ThemeId::DarkHc => "dark-hc",
            ThemeId::LightHc => "light-hc",
        }
    }

    pub const fn palette(self) -> &'static Palette {
        match self {
            ThemeId::Dark => &DARK,
            ThemeId::Light => &LIGHT,
            ThemeId::DarkWarm => &DARK_WARM,
            ThemeId::DarkHc => &DARK_HC,
            ThemeId::LightHc => &LIGHT_HC,
        }
    }
}

pub static DARK: Palette = Palette {
    bg_0: Rgba::new(0x0b, 0x0b, 0x0d, 0xff),
    bg_1: Rgba::new(0x11, 0x11, 0x14, 0xff),
    bg_2: Rgba::new(0x17, 0x17, 0x1b, 0xff),
    bg_3: Rgba::new(0x1e, 0x1e, 0x23, 0xff),
    bg_4: Rgba::new(0x27, 0x27, 0x2d, 0xff),
    bg_sel: Rgba::new(0x2c, 0x2c, 0x34, 0xff),
    overlay: Rgba::new(0x00, 0x00, 0x00, 0xa6),
    press: Rgba::new(0x00, 0x00, 0x00, 0x66),
    line_1: Rgba::new(0xff, 0xff, 0xff, 0x0f),
    line_2: Rgba::new(0xff, 0xff, 0xff, 0x1a),
    line_3: Rgba::new(0xff, 0xff, 0xff, 0x2b),
    tx_1: Rgba::new(0xed, 0xed, 0xf1, 0xff),
    tx_2: Rgba::new(0xab, 0xab, 0xb5, 0xff),
    tx_3: Rgba::new(0x93, 0x93, 0x9d, 0xff),
    tx_4: Rgba::new(0x5e, 0x5e, 0x68, 0xff),
    ember: Rgba::new(0xff, 0x6a, 0x3d, 0xff),
    ember_hi: Rgba::new(0xff, 0x84, 0x5c, 0xff),
    ember_ink: Rgba::new(0xff, 0x8a, 0x62, 0xff),
    ember_on: Rgba::new(0x1d, 0x0b, 0x04, 0xff),
    ember_soft: Rgba::new(0xff, 0x6a, 0x3d, 0x1f),
    ember_line: Rgba::new(0xff, 0x6a, 0x3d, 0x66),
    focus: Rgba::new(0x86, 0xb4, 0xff, 0xff),
    ok: Rgba::new(0x43, 0xd6, 0x9c, 0xff),
    ok_soft: Rgba::new(0x43, 0xd6, 0x9c, 0x1a),
    err: Rgba::new(0xff, 0x7a, 0x8c, 0xff),
    err_soft: Rgba::new(0xff, 0x61, 0x78, 0x1f),
    info: Rgba::new(0x86, 0xb4, 0xff, 0xff),
    info_soft: Rgba::new(0x86, 0xb4, 0xff, 0x1a),
    halt: Rgba::new(0xc9, 0xb2, 0x7a, 0xff),
    halt_soft: Rgba::new(0xc9, 0xb2, 0x7a, 0x1a),
    idle: Rgba::new(0x5e, 0x5e, 0x68, 0xff),
    diff_add: Rgba::new(0x43, 0xd6, 0x9c, 0x1c),
    diff_add_strong: Rgba::new(0x43, 0xd6, 0x9c, 0x33),
    diff_del: Rgba::new(0xff, 0x61, 0x78, 0x1c),
    diff_del_strong: Rgba::new(0xff, 0x61, 0x78, 0x33),
    a1: Rgba::new(0xa9, 0x93, 0xff, 0xff),
    a2: Rgba::new(0x36, 0xcf, 0xb8, 0xff),
    a3: Rgba::new(0x72, 0xad, 0xff, 0xff),
    a4: Rgba::new(0xf2, 0x7b, 0xba, 0xff),
    a5: Rgba::new(0xa6, 0xda, 0x52, 0xff),
    a6: Rgba::new(0xe5, 0xc2, 0x66, 0xff),
    a7: Rgba::new(0x92, 0x99, 0xff, 0xff),
    a8: Rgba::new(0x5f, 0xd1, 0xe7, 0xff),
    syn_kw: Rgba::new(0xff, 0x9d, 0x78, 0xff),
    syn_fn: Rgba::new(0x92, 0xba, 0xff, 0xff),
    syn_str: Rgba::new(0xb6, 0xe1, 0x8d, 0xff),
    syn_num: Rgba::new(0xf1, 0xc4, 0x7e, 0xff),
    syn_type: Rgba::new(0xc8, 0xaa, 0xff, 0xff),
    syn_com: Rgba::new(0xa0, 0xa0, 0xa7, 0xff),
    syn_punc: Rgba::new(0xa0, 0xa0, 0xab, 0xff),
    syn_var: Rgba::new(0xe4, 0xe4, 0xeb, 0xff),
    shadow_1: &[ShadowLayer { x: 0.0, y: 1.0, blur: 2.0, spread: 0.0, color: Rgba::new(0x00, 0x00, 0x00, 0x8c) }],
    shadow_2: &[ShadowLayer { x: 0.0, y: 8.0, blur: 24.0, spread: -6.0, color: Rgba::new(0x00, 0x00, 0x00, 0xb3) }, ShadowLayer { x: 0.0, y: 0.0, blur: 0.0, spread: 1.0, color: Rgba::new(0xff, 0xff, 0xff, 0x0f) }],
    shadow_3: &[ShadowLayer { x: 0.0, y: 24.0, blur: 64.0, spread: -12.0, color: Rgba::new(0x00, 0x00, 0x00, 0xd9) }, ShadowLayer { x: 0.0, y: 0.0, blur: 0.0, spread: 1.0, color: Rgba::new(0xff, 0xff, 0xff, 0x17) }],
};

pub static LIGHT: Palette = Palette {
    bg_0: Rgba::new(0xe8, 0xe6, 0xe1, 0xff),
    bg_1: Rgba::new(0xf3, 0xf2, 0xee, 0xff),
    bg_2: Rgba::new(0xff, 0xff, 0xff, 0xff),
    bg_3: Rgba::new(0xf6, 0xf5, 0xf2, 0xff),
    bg_4: Rgba::new(0xeb, 0xea, 0xe5, 0xff),
    bg_sel: Rgba::new(0xe5, 0xe3, 0xdc, 0xff),
    overlay: Rgba::new(0x1a, 0x18, 0x14, 0x38),
    press: Rgba::new(0x1a, 0x18, 0x14, 0x2e),
    line_1: Rgba::new(0x1a, 0x18, 0x14, 0x12),
    line_2: Rgba::new(0x1a, 0x18, 0x14, 0x21),
    line_3: Rgba::new(0x1a, 0x18, 0x14, 0x36),
    tx_1: Rgba::new(0x1b, 0x1a, 0x1f, 0xff),
    tx_2: Rgba::new(0x4c, 0x4b, 0x54, 0xff),
    tx_3: Rgba::new(0x63, 0x62, 0x6c, 0xff),
    tx_4: Rgba::new(0xa5, 0xa4, 0xab, 0xff),
    ember: Rgba::new(0xff, 0x6a, 0x3d, 0xff),
    ember_hi: Rgba::new(0xff, 0x7f, 0x57, 0xff),
    ember_ink: Rgba::new(0xaa, 0x37, 0x0b, 0xff),
    ember_on: Rgba::new(0x1d, 0x0b, 0x04, 0xff),
    ember_soft: Rgba::new(0xff, 0x6a, 0x3d, 0x1c),
    ember_line: Rgba::new(0xe0, 0x58, 0x2d, 0x80),
    focus: Rgba::new(0x28, 0x60, 0xc4, 0xff),
    ok: Rgba::new(0x0c, 0x6a, 0x46, 0xff),
    ok_soft: Rgba::new(0x0c, 0x6f, 0x4a, 0x14),
    err: Rgba::new(0xb2, 0x26, 0x3d, 0xff),
    err_soft: Rgba::new(0xb9, 0x28, 0x3f, 0x12),
    info: Rgba::new(0x25, 0x5b, 0xb8, 0xff),
    info_soft: Rgba::new(0x28, 0x60, 0xc4, 0x12),
    halt: Rgba::new(0x75, 0x59, 0x12, 0xff),
    halt_soft: Rgba::new(0x7a, 0x5d, 0x12, 0x14),
    idle: Rgba::new(0xa5, 0xa4, 0xab, 0xff),
    diff_add: Rgba::new(0x11, 0x87, 0x5a, 0x17),
    diff_add_strong: Rgba::new(0x11, 0x87, 0x5a, 0x26),
    diff_del: Rgba::new(0xd1, 0x2f, 0x48, 0x14),
    diff_del_strong: Rgba::new(0xd1, 0x2f, 0x48, 0x24),
    a1: Rgba::new(0x64, 0x44, 0xcf, 0xff),
    a2: Rgba::new(0x05, 0x6a, 0x5d, 0xff),
    a3: Rgba::new(0x20, 0x5b, 0xb4, 0xff),
    a4: Rgba::new(0xa6, 0x2f, 0x6e, 0xff),
    a5: Rgba::new(0x45, 0x69, 0x0c, 0xff),
    a6: Rgba::new(0x7a, 0x5b, 0x0d, 0xff),
    a7: Rgba::new(0x46, 0x50, 0xcb, 0xff),
    a8: Rgba::new(0x0c, 0x68, 0x7e, 0xff),
    syn_kw: Rgba::new(0xad, 0x38, 0x0c, 0xff),
    syn_fn: Rgba::new(0x28, 0x5b, 0xb9, 0xff),
    syn_str: Rgba::new(0x37, 0x6d, 0x13, 0xff),
    syn_num: Rgba::new(0x87, 0x56, 0x00, 0xff),
    syn_type: Rgba::new(0x74, 0x43, 0xc2, 0xff),
    syn_com: Rgba::new(0x61, 0x60, 0x67, 0xff),
    syn_punc: Rgba::new(0x5c, 0x5b, 0x65, 0xff),
    syn_var: Rgba::new(0x1b, 0x1a, 0x1f, 0xff),
    shadow_1: &[ShadowLayer { x: 0.0, y: 1.0, blur: 2.0, spread: 0.0, color: Rgba::new(0x1a, 0x18, 0x14, 0x1a) }],
    shadow_2: &[ShadowLayer { x: 0.0, y: 8.0, blur: 24.0, spread: -8.0, color: Rgba::new(0x1a, 0x18, 0x14, 0x33) }, ShadowLayer { x: 0.0, y: 0.0, blur: 0.0, spread: 1.0, color: Rgba::new(0x1a, 0x18, 0x14, 0x1a) }],
    shadow_3: &[ShadowLayer { x: 0.0, y: 24.0, blur: 64.0, spread: -16.0, color: Rgba::new(0x1a, 0x18, 0x14, 0x59) }, ShadowLayer { x: 0.0, y: 0.0, blur: 0.0, spread: 1.0, color: Rgba::new(0x1a, 0x18, 0x14, 0x21) }],
};

pub static DARK_WARM: Palette = Palette {
    bg_0: Rgba::new(0x0e, 0x0c, 0x0b, 0xff),
    bg_1: Rgba::new(0x14, 0x12, 0x0f, 0xff),
    bg_2: Rgba::new(0x1a, 0x17, 0x15, 0xff),
    bg_3: Rgba::new(0x22, 0x1f, 0x1b, 0xff),
    bg_4: Rgba::new(0x2b, 0x27, 0x23, 0xff),
    bg_sel: Rgba::new(0x32, 0x2d, 0x28, 0xff),
    overlay: Rgba::new(0x00, 0x00, 0x00, 0xa6),
    press: Rgba::new(0x00, 0x00, 0x00, 0x66),
    line_1: Rgba::new(0xff, 0xf4, 0xe8, 0x0f),
    line_2: Rgba::new(0xff, 0xf4, 0xe8, 0x1c),
    line_3: Rgba::new(0xff, 0xf4, 0xe8, 0x2d),
    tx_1: Rgba::new(0xef, 0xeb, 0xe5, 0xff),
    tx_2: Rgba::new(0xb4, 0xad, 0xa5, 0xff),
    tx_3: Rgba::new(0x9b, 0x94, 0x8c, 0xff),
    tx_4: Rgba::new(0x62, 0x5c, 0x56, 0xff),
    ember: Rgba::new(0xff, 0x6a, 0x3d, 0xff),
    ember_hi: Rgba::new(0xff, 0x84, 0x5c, 0xff),
    ember_ink: Rgba::new(0xff, 0x8a, 0x62, 0xff),
    ember_on: Rgba::new(0x1d, 0x0b, 0x04, 0xff),
    ember_soft: Rgba::new(0xff, 0x6a, 0x3d, 0x1f),
    ember_line: Rgba::new(0xff, 0x6a, 0x3d, 0x66),
    focus: Rgba::new(0x86, 0xb4, 0xff, 0xff),
    ok: Rgba::new(0x43, 0xd6, 0x9c, 0xff),
    ok_soft: Rgba::new(0x43, 0xd6, 0x9c, 0x1a),
    err: Rgba::new(0xff, 0x7a, 0x8c, 0xff),
    err_soft: Rgba::new(0xff, 0x61, 0x78, 0x1f),
    info: Rgba::new(0x86, 0xb4, 0xff, 0xff),
    info_soft: Rgba::new(0x86, 0xb4, 0xff, 0x1a),
    halt: Rgba::new(0xc9, 0xb2, 0x7a, 0xff),
    halt_soft: Rgba::new(0xc9, 0xb2, 0x7a, 0x1a),
    idle: Rgba::new(0x62, 0x5c, 0x56, 0xff),
    diff_add: Rgba::new(0x43, 0xd6, 0x9c, 0x1c),
    diff_add_strong: Rgba::new(0x43, 0xd6, 0x9c, 0x33),
    diff_del: Rgba::new(0xff, 0x61, 0x78, 0x1c),
    diff_del_strong: Rgba::new(0xff, 0x61, 0x78, 0x33),
    a1: Rgba::new(0xa9, 0x93, 0xff, 0xff),
    a2: Rgba::new(0x36, 0xcf, 0xb8, 0xff),
    a3: Rgba::new(0x72, 0xad, 0xff, 0xff),
    a4: Rgba::new(0xf2, 0x7b, 0xba, 0xff),
    a5: Rgba::new(0xa6, 0xda, 0x52, 0xff),
    a6: Rgba::new(0xe5, 0xc2, 0x66, 0xff),
    a7: Rgba::new(0x92, 0x99, 0xff, 0xff),
    a8: Rgba::new(0x5f, 0xd1, 0xe7, 0xff),
    syn_kw: Rgba::new(0xff, 0x9d, 0x78, 0xff),
    syn_fn: Rgba::new(0x92, 0xba, 0xff, 0xff),
    syn_str: Rgba::new(0xb6, 0xe1, 0x8d, 0xff),
    syn_num: Rgba::new(0xf1, 0xc4, 0x7e, 0xff),
    syn_type: Rgba::new(0xc8, 0xaa, 0xff, 0xff),
    syn_com: Rgba::new(0xa0, 0xa0, 0xa7, 0xff),
    syn_punc: Rgba::new(0xa0, 0xa0, 0xab, 0xff),
    syn_var: Rgba::new(0xe4, 0xe4, 0xeb, 0xff),
    shadow_1: &[ShadowLayer { x: 0.0, y: 1.0, blur: 2.0, spread: 0.0, color: Rgba::new(0x00, 0x00, 0x00, 0x8c) }],
    shadow_2: &[ShadowLayer { x: 0.0, y: 8.0, blur: 24.0, spread: -6.0, color: Rgba::new(0x00, 0x00, 0x00, 0xb3) }, ShadowLayer { x: 0.0, y: 0.0, blur: 0.0, spread: 1.0, color: Rgba::new(0xff, 0xff, 0xff, 0x0f) }],
    shadow_3: &[ShadowLayer { x: 0.0, y: 24.0, blur: 64.0, spread: -12.0, color: Rgba::new(0x00, 0x00, 0x00, 0xd9) }, ShadowLayer { x: 0.0, y: 0.0, blur: 0.0, spread: 1.0, color: Rgba::new(0xff, 0xff, 0xff, 0x17) }],
};

pub static DARK_HC: Palette = Palette {
    bg_0: Rgba::new(0x00, 0x00, 0x00, 0xff),
    bg_1: Rgba::new(0x00, 0x00, 0x00, 0xff),
    bg_2: Rgba::new(0x06, 0x06, 0x06, 0xff),
    bg_3: Rgba::new(0x10, 0x10, 0x10, 0xff),
    bg_4: Rgba::new(0x1a, 0x1a, 0x1a, 0xff),
    bg_sel: Rgba::new(0x16, 0x24, 0x3f, 0xff),
    overlay: Rgba::new(0x00, 0x00, 0x00, 0xa6),
    press: Rgba::new(0x00, 0x00, 0x00, 0x66),
    line_1: Rgba::new(0xff, 0xff, 0xff, 0x66),
    line_2: Rgba::new(0xff, 0xff, 0xff, 0x99),
    line_3: Rgba::new(0xff, 0xff, 0xff, 0xcc),
    tx_1: Rgba::new(0xff, 0xff, 0xff, 0xff),
    tx_2: Rgba::new(0xf0, 0xf0, 0xf0, 0xff),
    tx_3: Rgba::new(0xdc, 0xdc, 0xdc, 0xff),
    tx_4: Rgba::new(0xa8, 0xa8, 0xa8, 0xff),
    ember: Rgba::new(0xff, 0x6a, 0x3d, 0xff),
    ember_hi: Rgba::new(0xff, 0x84, 0x5c, 0xff),
    ember_ink: Rgba::new(0xff, 0xa6, 0x88, 0xff),
    ember_on: Rgba::new(0x1d, 0x0b, 0x04, 0xff),
    ember_soft: Rgba::new(0xff, 0x6a, 0x3d, 0x1f),
    ember_line: Rgba::new(0xff, 0x84, 0x5c, 0xd9),
    focus: Rgba::new(0xff, 0xe1, 0x4d, 0xff),
    ok: Rgba::new(0x6c, 0xff, 0xc0, 0xff),
    ok_soft: Rgba::new(0x43, 0xd6, 0x9c, 0x1a),
    err: Rgba::new(0xff, 0xa0, 0xae, 0xff),
    err_soft: Rgba::new(0xff, 0x61, 0x78, 0x1f),
    info: Rgba::new(0xa8, 0xcb, 0xff, 0xff),
    info_soft: Rgba::new(0x86, 0xb4, 0xff, 0x1a),
    halt: Rgba::new(0xef, 0xd9, 0x99, 0xff),
    halt_soft: Rgba::new(0xc9, 0xb2, 0x7a, 0x1a),
    idle: Rgba::new(0xa8, 0xa8, 0xa8, 0xff),
    diff_add: Rgba::new(0x43, 0xd6, 0x9c, 0x1c),
    diff_add_strong: Rgba::new(0x43, 0xd6, 0x9c, 0x33),
    diff_del: Rgba::new(0xff, 0x61, 0x78, 0x1c),
    diff_del_strong: Rgba::new(0xff, 0x61, 0x78, 0x33),
    a1: Rgba::new(0xc4, 0xb4, 0xff, 0xff),
    a2: Rgba::new(0x5e, 0xe8, 0xd2, 0xff),
    a3: Rgba::new(0x9c, 0xc6, 0xff, 0xff),
    a4: Rgba::new(0xff, 0x9c, 0xcc, 0xff),
    a5: Rgba::new(0xc0, 0xec, 0x74, 0xff),
    a6: Rgba::new(0xf4, 0xd6, 0x80, 0xff),
    a7: Rgba::new(0xb4, 0xba, 0xff, 0xff),
    a8: Rgba::new(0x86, 0xe4, 0xf4, 0xff),
    syn_kw: Rgba::new(0xff, 0xb3, 0x96, 0xff),
    syn_fn: Rgba::new(0xb4, 0xd0, 0xff, 0xff),
    syn_str: Rgba::new(0xc8, 0xf0, 0xa4, 0xff),
    syn_num: Rgba::new(0xf8, 0xd5, 0x98, 0xff),
    syn_type: Rgba::new(0xd8, 0xc4, 0xff, 0xff),
    syn_com: Rgba::new(0xc8, 0xc8, 0xcc, 0xff),
    syn_punc: Rgba::new(0xd0, 0xd0, 0xd6, 0xff),
    syn_var: Rgba::new(0xff, 0xff, 0xff, 0xff),
    shadow_1: &[ShadowLayer { x: 0.0, y: 1.0, blur: 2.0, spread: 0.0, color: Rgba::new(0x00, 0x00, 0x00, 0x8c) }],
    shadow_2: &[ShadowLayer { x: 0.0, y: 8.0, blur: 24.0, spread: -6.0, color: Rgba::new(0x00, 0x00, 0x00, 0xb3) }, ShadowLayer { x: 0.0, y: 0.0, blur: 0.0, spread: 1.0, color: Rgba::new(0xff, 0xff, 0xff, 0x0f) }],
    shadow_3: &[ShadowLayer { x: 0.0, y: 24.0, blur: 64.0, spread: -12.0, color: Rgba::new(0x00, 0x00, 0x00, 0xd9) }, ShadowLayer { x: 0.0, y: 0.0, blur: 0.0, spread: 1.0, color: Rgba::new(0xff, 0xff, 0xff, 0x17) }],
};

pub static LIGHT_HC: Palette = Palette {
    bg_0: Rgba::new(0xff, 0xff, 0xff, 0xff),
    bg_1: Rgba::new(0xff, 0xff, 0xff, 0xff),
    bg_2: Rgba::new(0xf2, 0xf2, 0xf2, 0xff),
    bg_3: Rgba::new(0xe6, 0xe6, 0xe6, 0xff),
    bg_4: Rgba::new(0xd8, 0xd8, 0xd8, 0xff),
    bg_sel: Rgba::new(0xd6, 0xe4, 0xff, 0xff),
    overlay: Rgba::new(0x1a, 0x18, 0x14, 0x38),
    press: Rgba::new(0x1a, 0x18, 0x14, 0x2e),
    line_1: Rgba::new(0x00, 0x00, 0x00, 0x66),
    line_2: Rgba::new(0x00, 0x00, 0x00, 0x99),
    line_3: Rgba::new(0x00, 0x00, 0x00, 0xcc),
    tx_1: Rgba::new(0x00, 0x00, 0x00, 0xff),
    tx_2: Rgba::new(0x16, 0x16, 0x16, 0xff),
    tx_3: Rgba::new(0x2a, 0x2a, 0x2a, 0xff),
    tx_4: Rgba::new(0x5a, 0x5a, 0x5a, 0xff),
    ember: Rgba::new(0xff, 0x6a, 0x3d, 0xff),
    ember_hi: Rgba::new(0xff, 0x7f, 0x57, 0xff),
    ember_ink: Rgba::new(0x8a, 0x2a, 0x04, 0xff),
    ember_on: Rgba::new(0x1d, 0x0b, 0x04, 0xff),
    ember_soft: Rgba::new(0xff, 0x6a, 0x3d, 0x1c),
    ember_line: Rgba::new(0x8a, 0x2a, 0x04, 0xd9),
    focus: Rgba::new(0x00, 0x33, 0xa0, 0xff),
    ok: Rgba::new(0x04, 0x52, 0x3a, 0xff),
    ok_soft: Rgba::new(0x0c, 0x6f, 0x4a, 0x14),
    err: Rgba::new(0x8c, 0x0f, 0x26, 0xff),
    err_soft: Rgba::new(0xb9, 0x28, 0x3f, 0x12),
    info: Rgba::new(0x0a, 0x3f, 0x94, 0xff),
    info_soft: Rgba::new(0x28, 0x60, 0xc4, 0x12),
    halt: Rgba::new(0x5c, 0x43, 0x00, 0xff),
    halt_soft: Rgba::new(0x7a, 0x5d, 0x12, 0x14),
    idle: Rgba::new(0x5a, 0x5a, 0x5a, 0xff),
    diff_add: Rgba::new(0x11, 0x87, 0x5a, 0x17),
    diff_add_strong: Rgba::new(0x11, 0x87, 0x5a, 0x26),
    diff_del: Rgba::new(0xd1, 0x2f, 0x48, 0x14),
    diff_del_strong: Rgba::new(0xd1, 0x2f, 0x48, 0x24),
    a1: Rgba::new(0x4a, 0x2a, 0xa8, 0xff),
    a2: Rgba::new(0x00, 0x54, 0x4a, 0xff),
    a3: Rgba::new(0x0a, 0x41, 0x8f, 0xff),
    a4: Rgba::new(0x85, 0x17, 0x4f, 0xff),
    a5: Rgba::new(0x32, 0x4e, 0x00, 0xff),
    a6: Rgba::new(0x5c, 0x43, 0x00, 0xff),
    a7: Rgba::new(0x2c, 0x35, 0xa8, 0xff),
    a8: Rgba::new(0x00, 0x4f, 0x63, 0xff),
    syn_kw: Rgba::new(0x8a, 0x2a, 0x04, 0xff),
    syn_fn: Rgba::new(0x0a, 0x3f, 0x94, 0xff),
    syn_str: Rgba::new(0x26, 0x50, 0x08, 0xff),
    syn_num: Rgba::new(0x6a, 0x42, 0x00, 0xff),
    syn_type: Rgba::new(0x5a, 0x2a, 0xa0, 0xff),
    syn_com: Rgba::new(0x3c, 0x3c, 0x42, 0xff),
    syn_punc: Rgba::new(0x33, 0x33, 0x3a, 0xff),
    syn_var: Rgba::new(0x00, 0x00, 0x00, 0xff),
    shadow_1: &[ShadowLayer { x: 0.0, y: 1.0, blur: 2.0, spread: 0.0, color: Rgba::new(0x1a, 0x18, 0x14, 0x1a) }],
    shadow_2: &[ShadowLayer { x: 0.0, y: 8.0, blur: 24.0, spread: -8.0, color: Rgba::new(0x1a, 0x18, 0x14, 0x33) }, ShadowLayer { x: 0.0, y: 0.0, blur: 0.0, spread: 1.0, color: Rgba::new(0x1a, 0x18, 0x14, 0x1a) }],
    shadow_3: &[ShadowLayer { x: 0.0, y: 24.0, blur: 64.0, spread: -16.0, color: Rgba::new(0x1a, 0x18, 0x14, 0x59) }, ShadowLayer { x: 0.0, y: 0.0, blur: 0.0, spread: 1.0, color: Rgba::new(0x1a, 0x18, 0x14, 0x21) }],
};

/// One entry of the component catalogue (`design/catalogue/components.json`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Component {
    /// Catalogue id, also the middle segment of an instance's `test_id`.
    pub id: &'static str,
    /// WAI-ARIA role (the AccessKit role is derived from it in the UI crate).
    pub role: &'static str,
    pub interactive: bool,
    /// Where the accessible name comes from: `text` (the visible text), `aria-label`, `label` (a field label) or `none` (no name needed).
    pub name: &'static str,
    /// AccessKit role name (`gpui.role`), e.g. `Button`; `None` for decoration.
    pub gpui_role: &'static str,
    /// How the text reaches AccessKit: `label`, `value` (static text, zna5th) or `none`.
    pub gpui_text: &'static str,
}

pub const STATES: [&str; 6] = ["default","hover","pressed","focused","disabled","error"];

/// The `test_id` pattern (`components.json` › `testIdPattern`); `fa-ui` checks its parser against it.
pub const TEST_ID_PATTERN: &str = "^[a-z][a-z0-9]*(-[a-z0-9]+)*(\\.[a-z0-9]+(-[a-z0-9]+)*){2,}$";

pub const COMPONENTS: &[Component] = &[
    Component { id: "button", role: "button", interactive: true, name: "text", gpui_role: "Button", gpui_text: "label" },
    Component { id: "button-primary", role: "button", interactive: true, name: "text", gpui_role: "Button", gpui_text: "label" },
    Component { id: "button-ghost", role: "button", interactive: true, name: "text", gpui_role: "Button", gpui_text: "label" },
    Component { id: "button-danger", role: "button", interactive: true, name: "text", gpui_role: "Button", gpui_text: "label" },
    Component { id: "icon-button", role: "button", interactive: true, name: "aria-label", gpui_role: "Button", gpui_text: "label" },
    Component { id: "chip-toggle", role: "button", interactive: true, name: "text", gpui_role: "Button", gpui_text: "label" },
    Component { id: "segmented", role: "radiogroup", interactive: true, name: "aria-label", gpui_role: "RadioGroup", gpui_text: "label" },
    Component { id: "text-field", role: "textbox", interactive: true, name: "label", gpui_role: "TextInput", gpui_text: "label" },
    Component { id: "select", role: "button", interactive: true, name: "text", gpui_role: "Button", gpui_text: "label" },
    Component { id: "toggle", role: "switch", interactive: true, name: "aria-label", gpui_role: "Switch", gpui_text: "label" },
    Component { id: "checkbox", role: "checkbox", interactive: true, name: "aria-label", gpui_role: "CheckBox", gpui_text: "label" },
    Component { id: "radio", role: "radio", interactive: true, name: "aria-label", gpui_role: "RadioButton", gpui_text: "label" },
    Component { id: "option-card", role: "radio", interactive: true, name: "text", gpui_role: "RadioButton", gpui_text: "label" },
    Component { id: "nav-item", role: "button", interactive: true, name: "text", gpui_role: "Button", gpui_text: "label" },
    Component { id: "chat-row", role: "button", interactive: true, name: "text", gpui_role: "Button", gpui_text: "label" },
    Component { id: "tab", role: "tab", interactive: true, name: "text", gpui_role: "Tab", gpui_text: "label" },
    Component { id: "list-row", role: "button", interactive: true, name: "text", gpui_role: "Button", gpui_text: "label" },
    Component { id: "menu-item", role: "option", interactive: true, name: "text", gpui_role: "ListBoxOption", gpui_text: "label" },
    Component { id: "kbd", role: "none", interactive: false, name: "none", gpui_role: "None", gpui_text: "none" },
    Component { id: "badge", role: "text", interactive: false, name: "none", gpui_role: "Label", gpui_text: "value" },
    Component { id: "tag", role: "text", interactive: false, name: "none", gpui_role: "Label", gpui_text: "value" },
    Component { id: "status-pill", role: "text", interactive: false, name: "none", gpui_role: "Label", gpui_text: "value" },
    Component { id: "avatar", role: "none", interactive: false, name: "none", gpui_role: "None", gpui_text: "none" },
    Component { id: "meter", role: "meter", interactive: false, name: "aria-label", gpui_role: "Meter", gpui_text: "label" },
    Component { id: "banner", role: "status", interactive: false, name: "none", gpui_role: "Label", gpui_text: "value" },
    Component { id: "permission-card", role: "group", interactive: false, name: "aria-label", gpui_role: "Group", gpui_text: "label" },
];

