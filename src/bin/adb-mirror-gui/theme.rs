//! MirrorPilot design tokens ("Cockpit"), Light/Dark/System appearance and fonts.
//!
//! Colors mirror `docs/design/mirrorpilot-concept.html`. Teal means *live link* (online,
//! mirroring, primary action), Sky means *AI agent*, Amber *paused / needs attention*,
//! Red *error*. Every status also carries an icon or a word, never color alone.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, Theme, Visuals};

/// Appearance chosen in Settings. `System` follows the Windows app theme.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeChoice {
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub const ALL: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark];

    pub fn label(self) -> &'static str {
        match self {
            ThemeChoice::System => "Match Windows",
            ThemeChoice::Light => "Light",
            ThemeChoice::Dark => "Dark",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            ThemeChoice::System => "system",
            ThemeChoice::Light => "light",
            ThemeChoice::Dark => "dark",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "light" => ThemeChoice::Light,
            "dark" => ThemeChoice::Dark,
            _ => ThemeChoice::System,
        }
    }

    pub fn apply(self, ctx: &egui::Context) {
        ctx.set_theme(match self {
            ThemeChoice::System => egui::ThemePreference::System,
            ThemeChoice::Light => egui::ThemePreference::Light,
            ThemeChoice::Dark => egui::ThemePreference::Dark,
        });
    }
}

/// Resolved colors for the active theme. Cheap to copy; fetch once per frame with [`pal`].
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    /// Window background (content area).
    pub bg: Color32,
    /// Left rail and top bar.
    pub rail: Color32,
    /// Cards, stats.
    pub card: Color32,
    /// Inputs, raised strips, agent card.
    pub sunken: Color32,
    /// Selected nav item, fact chips, secondary buttons.
    pub raised: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    /// Teal for text, borders and primary buttons (darker on light for 5.3:1 contrast).
    pub accent: Color32,
    /// Text drawn on top of an accent-filled button.
    pub on_accent: Color32,
    pub accent_tint: Color32,
    pub nav_on: Color32,
    pub sky: Color32,
    pub sky_tint: Color32,
    pub amber: Color32,
    pub amber_tint: Color32,
    pub red: Color32,
    pub red_tint: Color32,
    pub danger_text: Color32,
    pub shadow: Color32,
}

pub const INK_950: Color32 = Color32::from_rgb(0x0A, 0x0F, 0x1A);
pub const INK_900: Color32 = Color32::from_rgb(0x0E, 0x15, 0x25);
pub const INK_850: Color32 = Color32::from_rgb(0x12, 0x1A, 0x2B);
pub const INK_800: Color32 = Color32::from_rgb(0x17, 0x21, 0x36);
pub const INK_700: Color32 = Color32::from_rgb(0x22, 0x30, 0x49);
pub const INK_600: Color32 = Color32::from_rgb(0x33, 0x43, 0x5F);
pub const SLATE_400: Color32 = Color32::from_rgb(0x8A, 0x9A, 0xB5);
pub const SLATE_300: Color32 = Color32::from_rgb(0xA9, 0xB6, 0xCC);
pub const MIST_100: Color32 = Color32::from_rgb(0xE6, 0xED, 0xF5);
pub const TEAL_400: Color32 = Color32::from_rgb(0x19, 0xD3, 0xB4);
pub const TEAL_600: Color32 = Color32::from_rgb(0x0B, 0x7A, 0x68);
pub const SKY_400: Color32 = Color32::from_rgb(0x5A, 0xA9, 0xFF);
pub const AMBER_400: Color32 = Color32::from_rgb(0xF5, 0xA5, 0x24);
pub const RED_400: Color32 = Color32::from_rgb(0xF0, 0x52, 0x5F);

const fn tint(c: Color32, a: u8) -> Color32 {
    // Premultiplied: scale channels by alpha.
    let f = a as u16;
    Color32::from_rgba_premultiplied(
        ((c.r() as u16 * f) / 255) as u8,
        ((c.g() as u16 * f) / 255) as u8,
        ((c.b() as u16 * f) / 255) as u8,
        a,
    )
}

pub const DARK: Palette = Palette {
    dark: true,
    bg: INK_950,
    rail: INK_900,
    card: INK_900,
    sunken: INK_850,
    raised: INK_800,
    border: INK_700,
    border_strong: INK_600,
    text: MIST_100,
    muted: SLATE_300,
    faint: SLATE_400,
    accent: TEAL_400,
    on_accent: INK_950,
    accent_tint: tint(TEAL_400, 31),
    nav_on: INK_800,
    sky: SKY_400,
    sky_tint: tint(SKY_400, 36),
    amber: AMBER_400,
    amber_tint: tint(AMBER_400, 36),
    red: RED_400,
    red_tint: tint(RED_400, 36),
    danger_text: Color32::from_rgb(0xFF, 0x8A, 0x94),
    shadow: Color32::from_black_alpha(90),
};

pub const LIGHT: Palette = Palette {
    dark: false,
    bg: Color32::from_rgb(0xF6, 0xF8, 0xFB),
    rail: Color32::WHITE,
    card: Color32::WHITE,
    sunken: Color32::from_rgb(0xF1, 0xF4, 0xF8),
    raised: Color32::from_rgb(0xEE, 0xF2, 0xF7),
    border: Color32::from_rgb(0xDC, 0xE3, 0xED),
    border_strong: Color32::from_rgb(0xC4, 0xCF, 0xDD),
    text: INK_900,
    muted: Color32::from_rgb(0x55, 0x65, 0x7F),
    faint: Color32::from_rgb(0x6B, 0x7A, 0x93),
    accent: TEAL_600,
    on_accent: Color32::WHITE,
    accent_tint: Color32::from_rgb(0xE3, 0xF4, 0xF0),
    nav_on: Color32::from_rgb(0xEA, 0xF7, 0xF4),
    sky: Color32::from_rgb(0x1D, 0x64, 0xC4),
    sky_tint: Color32::from_rgb(0xE5, 0xF0, 0xFD),
    amber: Color32::from_rgb(0x9A, 0x58, 0x00),
    amber_tint: Color32::from_rgb(0xFD, 0xF1, 0xDE),
    red: Color32::from_rgb(0xC4, 0x25, 0x35),
    red_tint: Color32::from_rgb(0xFC, 0xE8, 0xEA),
    danger_text: Color32::from_rgb(0xC4, 0x25, 0x35),
    shadow: Color32::from_black_alpha(28),
};

static CURRENT_DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Records the theme resolved for this frame so code without a `Context` at hand
/// (older screens) can still pick themed colors via [`cur`].
pub fn begin_frame(ctx: &egui::Context) {
    CURRENT_DARK.store(
        ctx.theme() == Theme::Dark,
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// Palette of the current frame (see [`begin_frame`]).
pub fn is_dark() -> bool {
    CURRENT_DARK.load(std::sync::atomic::Ordering::Relaxed)
}

/// Text colour for a tinted badge: the bright accent reads well on dark surfaces,
/// but on light ones it is darkened until it clears WCAG AA (4.5:1) on white.
pub fn badge_text(color: Color32) -> Color32 {
    if is_dark() {
        return color;
    }
    let mut c = color;
    for _ in 0..12 {
        if contrast_on_white(c) >= 4.5 {
            break;
        }
        c = Color32::from_rgb(
            (c.r() as f32 * 0.85) as u8,
            (c.g() as f32 * 0.85) as u8,
            (c.b() as f32 * 0.85) as u8,
        );
    }
    c
}

fn contrast_on_white(c: Color32) -> f32 {
    fn lin(v: u8) -> f32 {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    let l = 0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b());
    1.05 / (l + 0.05)
}

/// Makes the native Windows title bar follow the app theme (Windows 10 2004+ / 11).
/// Re-applied only when the resolved theme changes.
#[cfg(windows)]
pub fn sync_title_bar(frame: &eframe::Frame, dark: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::sync::atomic::{AtomicU8, Ordering};
    static APPLIED: AtomicU8 = AtomicU8::new(2); // 0 light, 1 dark, 2 unknown
    let want = dark as u8;
    if APPLIED.load(Ordering::Relaxed) == want {
        return;
    }
    let Ok(handle) = frame.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(h) = handle.as_raw() else {
        return;
    };
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    let value: i32 = want as i32;
    // SAFETY: valid HWND from winit; value points to a BOOL-sized i32 for the call.
    let hr = unsafe {
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            h.hwnd.get() as _,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &value as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        )
    };
    if hr >= 0 {
        APPLIED.store(want, Ordering::Relaxed);
    }
}

#[cfg(not(windows))]
pub fn sync_title_bar(_frame: &eframe::Frame, _dark: bool) {}

pub fn cur() -> Palette {
    if CURRENT_DARK.load(std::sync::atomic::Ordering::Relaxed) {
        DARK
    } else {
        LIGHT
    }
}

pub fn pal(ctx: &egui::Context) -> Palette {
    match ctx.theme() {
        Theme::Dark => DARK,
        Theme::Light => LIGHT,
    }
}

pub const R_SM: u8 = 6;
pub const R_MD: u8 = 10;
pub const R_LG: u8 = 14;

/// Semibold face (Segoe UI Semibold) — falls back to the regular face if Windows lacks it.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// Bold face, used only for the wordmark.
pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn strong(size: f32) -> FontId {
    FontId::new(size, semibold())
}

/// Type scale from the brand sheet.
pub const TITLE: f32 = 20.0;
pub const HEADING: f32 = 14.5;
pub const BODY: f32 = 13.0;
pub const CAPTION: f32 = 11.5;

fn visuals_for(p: &Palette) -> Visuals {
    let mut v = if p.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.window_corner_radius = CornerRadius::same(R_LG);
    v.menu_corner_radius = CornerRadius::same(R_MD);
    v.extreme_bg_color = p.sunken;
    v.faint_bg_color = p.sunken;
    v.code_bg_color = p.raised;
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = if p.dark {
        tint(TEAL_400, 70)
    } else {
        Color32::from_rgb(0xBF, 0xE8, 0xDF)
    };
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);
    v.warn_fg_color = p.amber;
    v.error_fg_color = p.red;
    v.override_text_color = None;
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: p.shadow,
    };
    v.popup_shadow = v.window_shadow;

    let r = CornerRadius::same(R_SM);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.card;
    w.noninteractive.weak_bg_fill = p.card;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    w.noninteractive.corner_radius = r;

    w.inactive.bg_fill = p.raised;
    w.inactive.weak_bg_fill = p.raised;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    w.inactive.corner_radius = r;

    let hover = if p.dark {
        INK_700
    } else {
        Color32::from_rgb(0xE2, 0xE8, 0xF0)
    };
    w.hovered.bg_fill = hover;
    w.hovered.weak_bg_fill = hover;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    w.hovered.fg_stroke = Stroke::new(1.5_f32, p.text);
    w.hovered.corner_radius = r;
    w.hovered.expansion = 0.0;

    let active = if p.dark {
        INK_600
    } else {
        Color32::from_rgb(0xD5, 0xDE, 0xE9)
    };
    w.active.bg_fill = active;
    w.active.weak_bg_fill = active;
    w.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    w.active.fg_stroke = Stroke::new(1.5_f32, p.text);
    w.active.corner_radius = r;
    w.active.expansion = 0.0;

    w.open = w.active;
    v
}

/// Installs fonts, spacing and both light and dark visuals. Call once at startup.
pub fn install(ctx: &egui::Context, choice: ThemeChoice) {
    install_fonts(ctx);
    ctx.set_visuals_of(Theme::Dark, visuals_for(&DARK));
    ctx.set_visuals_of(Theme::Light, visuals_for(&LIGHT));
    ctx.all_styles_mut(|style| {
        use egui::TextStyle;
        style.text_styles.insert(TextStyle::Body, body(BODY));
        style.text_styles.insert(TextStyle::Button, body(12.5));
        style.text_styles.insert(TextStyle::Small, body(CAPTION));
        style.text_styles.insert(TextStyle::Heading, strong(TITLE));
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::monospace(12.0));
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.interact_size.y = 30.0;
        style.spacing.menu_margin = egui::Margin::same(6);
        style.spacing.window_margin = egui::Margin::same(18);
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.scroll.floating = true;
    });
    choice.apply(ctx);
}

/// Windows system fonts, memory-mapped from `C:\Windows\Fonts`: 0 bytes in the binary
/// (egui's bundled fonts are disabled in `Cargo.toml`, saving ~1.4 MB), and mapped pages
/// are shared with every other app using the font, so they don't count as private memory.
/// Fallbacks cover symbols, emoji and Chinese/Japanese/Korean phone names.
fn install_fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::empty();
    let mut load = |key: &str, files: &[&str]| -> Option<String> {
        files.iter().find_map(|file| {
            let bytes = system_font(file)?;
            defs.font_data.insert(
                key.to_string(),
                std::sync::Arc::new(egui::FontData::from_static(bytes)),
            );
            Some(key.to_string())
        })
    };
    let regular = load("ui", &["segoeui.ttf", "arial.ttf", "tahoma.ttf"]);
    let semi = load("ui-semibold", &["seguisb.ttf"]);
    let heavy = load("ui-bold", &["segoeuib.ttf"]);
    let mono = load("mono", &["CascadiaMono.ttf", "consola.ttf", "cour.ttf"]);
    let fallbacks: Vec<String> = [
        load("symbols", &["seguisym.ttf"]),
        load("cjk", &["msyh.ttc", "YuGothR.ttc", "malgun.ttf"]),
        load("emoji", &["seguiemj.ttf"]),
    ]
    .into_iter()
    .flatten()
    .collect();

    let chain = |first: &[&Option<String>]| -> Vec<String> {
        let mut v: Vec<String> = first.iter().filter_map(|k| (*k).clone()).collect();
        if let Some(r) = &regular {
            if !v.contains(r) {
                v.push(r.clone());
            }
        }
        v.extend(fallbacks.iter().cloned());
        v
    };
    defs.families
        .insert(FontFamily::Proportional, chain(&[&regular]));
    defs.families.insert(FontFamily::Monospace, chain(&[&mono]));
    defs.families.insert(semibold(), chain(&[&semi]));
    defs.families.insert(bold(), chain(&[&heavy, &semi]));
    ctx.set_fonts(defs);
}

#[cfg(windows)]
fn system_font(file: &str) -> Option<&'static [u8]> {
    use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, GetFileSize, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, MapViewOfFile, FILE_MAP_READ, PAGE_READONLY,
    };

    let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    let path = std::path::Path::new(&windir).join("Fonts").join(file);
    let wide: Vec<u16> = {
        use std::os::windows::ffi::OsStrExt;
        path.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };
    // SAFETY: plain Win32 calls; the view is never unmapped, so the returned slice is valid
    // for the rest of the process (fonts live as long as the egui context).
    unsafe {
        let file = CreateFileW(
            wide.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        );
        if file == INVALID_HANDLE_VALUE {
            return None;
        }
        let size = GetFileSize(file, std::ptr::null_mut());
        if size == u32::MAX || size < 12 {
            CloseHandle(file);
            return None;
        }
        let mapping = CreateFileMappingW(
            file,
            std::ptr::null(),
            PAGE_READONLY,
            0,
            0,
            std::ptr::null(),
        );
        CloseHandle(file);
        if mapping.is_null() {
            return None;
        }
        let view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0);
        CloseHandle(mapping);
        if view.Value.is_null() {
            return None;
        }
        Some(std::slice::from_raw_parts(
            view.Value as *const u8,
            size as usize,
        ))
    }
}

#[cfg(not(windows))]
fn system_font(_file: &str) -> Option<&'static [u8]> {
    None
}
