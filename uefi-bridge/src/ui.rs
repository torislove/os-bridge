use crate::scanner::DiscoveredEntry;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;
use core::convert::Infallible;
use embedded_graphics::{
    mono_font::{
        ascii::{FONT_10X20, FONT_6X10, FONT_9X15_BOLD},
        MonoTextStyle,
    },
    pixelcolor::Rgb888,
    prelude::*,
    primitives::{
        Circle, PrimitiveStyle, PrimitiveStyleBuilder, Rectangle, RoundedRectangle, Triangle,
    },
    text::{Alignment, Text},
};
use os_bridge_shared::BridgeConfig;
use uefi::boot::{self, ScopedProtocol};
use uefi::proto::console::gop::{BltOp, BltPixel, BltRegion, GraphicsOutput};

/// Bounding rectangle for mouse hit-testing on a rendered OS card.
#[derive(Clone, Copy, Debug)]
pub struct CardRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl CardRect {
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.width && py >= self.y && py < self.y + self.height
    }
}

/// Off-screen linear pixel buffer implementing `embedded_graphics::DrawTarget`.
pub struct GopCanvas {
    gop: ScopedProtocol<GraphicsOutput>,
    pub width: usize,
    pub height: usize,
    pixels: Vec<BltPixel>,
}

impl GopCanvas {
    /// Initializes UEFI GOP and switches to the preferred native/highest resolution mode.
    pub fn init() -> uefi::Result<Self> {
        let gop_handle = boot::get_handle_for_protocol::<GraphicsOutput>()?;
        let mut gop = boot::open_protocol_exclusive::<GraphicsOutput>(gop_handle)?;

        let mut preferred_mode = None;
        let mut highest_mode = None;
        let mut max_pixels: usize = 0;

        for mode in gop.modes() {
            let (w, h) = mode.info().resolution();
            if w == 2560 && h == 1440 {
                preferred_mode = Some(mode);
                break;
            }
            let area = w.saturating_mul(h);
            if area > max_pixels {
                max_pixels = area;
                highest_mode = Some(mode);
            }
        }

        if let Some(mode) = preferred_mode.or(highest_mode) {
            let _ = gop.set_mode(&mode);
        }

        let (width, height) = gop.current_mode_info().resolution();
        let pixels = vec![BltPixel::new(11, 15, 23); width.saturating_mul(height)];

        Ok(Self {
            gop,
            width,
            height,
            pixels,
        })
    }

    /// Flushes the off-screen buffer to the UEFI GOP framebuffer via Blt.
    pub fn flush(&mut self) {
        let _ = self.gop.blt(BltOp::BufferToVideo {
            buffer: &self.pixels,
            src: BltRegion::Full,
            dest: (0, 0),
            dims: (self.width, self.height),
        });
    }

    #[inline]
    fn set_pixel(&mut self, x: i32, y: i32, color: Rgb888) {
        if x < 0 || y < 0 {
            return;
        }
        let ux = x as usize;
        let uy = y as usize;
        if ux >= self.width || uy >= self.height {
            return;
        }
        let idx = uy * self.width + ux;
        self.pixels[idx] = BltPixel::new(color.r(), color.g(), color.b());
    }
}

impl OriginDimensions for GopCanvas {
    fn size(&self) -> Size {
        Size::new(self.width as u32, self.height as u32)
    }
}

impl DrawTarget for GopCanvas {
    type Color = Rgb888;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(point, color) in pixels {
            self.set_pixel(point.x, point.y, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        let clipped = area.intersection(&self.bounding_box());
        if clipped.is_zero_sized() {
            return Ok(());
        }
        let blt = BltPixel::new(color.r(), color.g(), color.b());
        let start_x = clipped.top_left.x as usize;
        let end_x = start_x + clipped.size.width as usize;
        let start_y = clipped.top_left.y as usize;
        let end_y = start_y + clipped.size.height as usize;

        for y in start_y..end_y {
            let row_offset = y * self.width;
            self.pixels[row_offset + start_x..row_offset + end_x].fill(blt);
        }
        Ok(())
    }

    fn clear(&mut self, color: Self::Color) -> Result<(), Self::Error> {
        self.pixels
            .fill(BltPixel::new(color.r(), color.g(), color.b()));
        Ok(())
    }
}

/// Renders the full OS-Bridge dark UI (supporting N OS cards in a multi-row grid)
/// and returns hit-test rectangles for each rendered card.
pub fn render_ui(
    canvas: &mut GopCanvas,
    config: &BridgeConfig,
    entries: &[DiscoveredEntry],
    selected: usize,
    countdown: Option<i32>,
    pointer_pos: Option<(i32, i32)>,
    status_notice: Option<&str>,
) -> Vec<CardRect> {
    let (bg_r, bg_g, bg_b) = config.theme.background_rgb();
    let (ac_r, ac_g, ac_b) = config.theme.accent_rgb();

    let bg = Rgb888::new(bg_r, bg_g, bg_b);
    let accent = Rgb888::new(ac_r, ac_g, ac_b);
    let surface = Rgb888::new(20, 27, 41);
    let surface_selected = Rgb888::new(26, 36, 54);
    let border_muted = Rgb888::new(45, 58, 82);
    let text_primary = Rgb888::new(241, 245, 249);
    let text_muted = Rgb888::new(148, 163, 184);
    let warn_bg = Rgb888::new(46, 30, 12);
    let warn_fg = Rgb888::new(251, 191, 36);

    let _ = canvas.clear(bg);

    let w = canvas.width as i32;
    let h = canvas.height as i32;
    let scale = config.theme.clamped_scale();

    // Top accent strip
    let _ = Rectangle::new(Point::new(0, 0), Size::new(w as u32, 4))
        .into_styled(PrimitiveStyle::with_fill(accent))
        .draw(canvas);

    let title_style = MonoTextStyle::new(&FONT_10X20, text_primary);
    let subtitle_style = MonoTextStyle::new(&FONT_9X15_BOLD, accent);
    let muted_style = MonoTextStyle::new(&FONT_6X10, text_muted);

    let header_y = (h / 10).max(54);
    let _ = Text::with_alignment(
        "OS-BRIDGE",
        Point::new(w / 2, header_y),
        title_style,
        Alignment::Center,
    )
    .draw(canvas);

    let _ = Text::with_alignment(
        "Universal Multi-OS UEFI Switcher",
        Point::new(w / 2, header_y + 24),
        subtitle_style,
        Alignment::Center,
    )
    .draw(canvas);

    let mut rects = Vec::new();
    let visible_entries = entries.len().min(8);

    if visible_entries == 0 {
        let _ = Text::with_alignment(
            "No bootable Windows or Linux EFI binaries detected.",
            Point::new(w / 2, h / 2),
            title_style,
            Alignment::Center,
        )
        .draw(canvas);
    } else {
        let cols: i32 = match visible_entries {
            1 => 1,
            2 => 2,
            3 => 3,
            4 => 4,
            5..=6 => 3,
            _ => 4,
        };
        let rows = ((visible_entries as i32) + cols - 1) / cols;

        let gap_x = (24.0 * scale) as i32;
        let gap_y = (20.0 * scale) as i32;
        let max_total_w = (w - 80).max(320);
        let base_card_w = (260.0 * scale) as i32;
        let card_w = base_card_w.min((max_total_w - gap_x * (cols - 1)) / cols);

        let avail_h = (h - header_y - 160).max(200);
        let base_card_h = if rows > 1 {
            (180.0 * scale) as i32
        } else {
            (220.0 * scale) as i32
        };
        let card_h = base_card_h.min((avail_h - gap_y * (rows - 1)) / rows);

        let total_grid_h = rows * card_h + (rows - 1) * gap_y;
        let start_y = (header_y + 52) + ((avail_h - total_grid_h).max(0) / 2);

        for (idx, item) in entries.iter().take(visible_entries).enumerate() {
            let row = (idx as i32) / cols;
            let col = (idx as i32) % cols;

            let items_in_row = if row == rows - 1 {
                let rem = (visible_entries as i32) - row * cols;
                if rem == 0 { cols } else { rem }
            } else {
                cols
            };

            let row_w = items_in_row * card_w + (items_in_row - 1) * gap_x;
            let row_start_x = (w - row_w) / 2;

            let cx = row_start_x + col * (card_w + gap_x);
            let cy = start_y + row * (card_h + gap_y);

            let is_selected = idx == selected;
            let is_hibernated = config.is_hibernated(&item.entry.id);
            let is_default = !config.always_ask
                && config.timeout_seconds >= 0
                && item.entry.id.eq_ignore_ascii_case(&config.default_os);

            let card_fill = if is_selected {
                surface_selected
            } else {
                surface
            };
            let card_border = if is_selected { accent } else { border_muted };
            let stroke_w = if is_selected { 3 } else { 1 };

            let card_style = PrimitiveStyleBuilder::new()
                .fill_color(card_fill)
                .stroke_color(card_border)
                .stroke_width(stroke_w)
                .build();

            let _ = RoundedRectangle::with_equal_corners(
                Rectangle::new(Point::new(cx, cy), Size::new(card_w as u32, card_h as u32)),
                Size::new(24, 24),
            )
            .into_styled(card_style)
            .draw(canvas);

            // Big macOS-style squircle tile behind the OS emblem
            let sq_size = 76u32;
            let sq_x = cx + (card_w - sq_size as i32) / 2;
            let sq_y = cy + 20;
            let sq_style = PrimitiveStyleBuilder::new()
                .fill_color(if is_selected {
                    Rgb888::new(22, 34, 54)
                } else {
                    Rgb888::new(15, 22, 34)
                })
                .stroke_color(if is_selected { accent } else { border_muted })
                .stroke_width(if is_selected { 2 } else { 1 })
                .build();
            let _ = RoundedRectangle::with_equal_corners(
                Rectangle::new(Point::new(sq_x, sq_y), Size::new(sq_size, sq_size)),
                Size::new(20, 20),
            )
            .into_styled(sq_style)
            .draw(canvas);

            let icon_cx = cx + card_w / 2;
            let icon_cy = sq_y + (sq_size as i32) / 2;
            draw_os_icon(canvas, &item.entry.icon, icon_cx, icon_cy, accent, is_selected);

            let name_y = sq_y + (sq_size as i32) + 28;
            let _ = Text::with_alignment(
                truncate_label(&item.entry.name, 22),
                Point::new(icon_cx, name_y),
                MonoTextStyle::new(&FONT_9X15_BOLD, text_primary),
                Alignment::Center,
            )
            .draw(canvas);

            let _ = Text::with_alignment(
                truncate_label(&item.entry.efi_path, 32),
                Point::new(icon_cx, name_y + 18),
                muted_style,
                Alignment::Center,
            )
            .draw(canvas);

            let badge_y = cy + card_h - 36;
            if is_hibernated {
                let badge_w = 114u32;
                let badge_h = 22u32;
                let bx = icon_cx - (badge_w as i32) / 2;
                let badge_style = PrimitiveStyleBuilder::new()
                    .fill_color(warn_bg)
                    .stroke_color(warn_fg)
                    .stroke_width(1)
                    .build();
                let _ = RoundedRectangle::with_equal_corners(
                    Rectangle::new(Point::new(bx, badge_y), Size::new(badge_w, badge_h)),
                    Size::new(6, 6),
                )
                .into_styled(badge_style)
                .draw(canvas);

                let _ = Text::with_alignment(
                    "HIBERNATED",
                    Point::new(icon_cx, badge_y + 14),
                    MonoTextStyle::new(&FONT_6X10, warn_fg),
                    Alignment::Center,
                )
                .draw(canvas);
            } else if is_default {
                let _ = Text::with_alignment(
                    "DEFAULT",
                    Point::new(icon_cx, badge_y + 13),
                    MonoTextStyle::new(&FONT_6X10, accent),
                    Alignment::Center,
                )
                .draw(canvas);
            }

            rects.push(CardRect {
                x: cx,
                y: cy,
                width: card_w,
                height: card_h,
            });
        }
    }

    let footer_y = h - 70;
    if let Some(notice) = status_notice {
        let _ = Text::with_alignment(
            notice,
            Point::new(w / 2, footer_y - 24),
            MonoTextStyle::new(&FONT_9X15_BOLD, warn_fg),
            Alignment::Center,
        )
        .draw(canvas);
    }

    let timer_label = match (entries.get(selected), countdown) {
        (Some(sel), Some(secs)) if secs >= 0 && !config.always_ask => {
            format!("Booting {} in {}s...", sel.entry.name, secs)
        }
        (Some(sel), _) => format!("Ready: {} — Choose Any OS & Press ENTER (Always Ask)", sel.entry.name),
        (None, _) => format!("Press ESC to enter UEFI/BIOS Setup"),
    };

    let _ = Text::with_alignment(
        &timer_label,
        Point::new(w / 2, footer_y),
        MonoTextStyle::new(&FONT_9X15_BOLD, text_primary),
        Alignment::Center,
    )
    .draw(canvas);

    let _ = Text::with_alignment(
        "ARROWS: Select   |   ENTER: Boot OS   |   ESC: BIOS Setup   |   MOUSE: Click",
        Point::new(w / 2, footer_y + 26),
        muted_style,
        Alignment::Center,
    )
    .draw(canvas);

    if let Some((mx, my)) = pointer_pos {
        let cursor = Triangle::new(
            Point::new(mx, my),
            Point::new(mx + 14, my + 10),
            Point::new(mx + 5, my + 16),
        );
        let _ = cursor
            .into_styled(
                PrimitiveStyleBuilder::new()
                    .fill_color(text_primary)
                    .stroke_color(bg)
                    .stroke_width(1)
                    .build(),
            )
            .draw(canvas);
    }

    canvas.flush();
    rects
}

fn draw_os_icon(
    canvas: &mut GopCanvas,
    icon: &str,
    cx: i32,
    cy: i32,
    accent: Rgb888,
    selected: bool,
) {
    let distro_tint = match icon.to_ascii_lowercase().as_str() {
        "windows" => Rgb888::new(56, 189, 248),
        "ubuntu" => Rgb888::new(249, 115, 22),
        "arch" => Rgb888::new(34, 211, 238),
        "fedora" => Rgb888::new(96, 165, 250),
        "debian" => Rgb888::new(244, 63, 94),
        "opensuse" => Rgb888::new(74, 222, 128),
        "nixos" => Rgb888::new(129, 140, 248),
        _ => accent,
    };

    let fg = if selected {
        distro_tint
    } else {
        Rgb888::new(148, 163, 184)
    };
    let shadow = Rgb888::new(10, 14, 22);

    if icon.eq_ignore_ascii_case("windows") {
        let pane = 13u32;
        let gap = 4i32;
        let left = cx - (pane as i32) - gap / 2;
        let top = cy - (pane as i32) - gap / 2;
        let right = cx + gap / 2;
        let bottom = cy + gap / 2;
        let shadow_style = PrimitiveStyle::with_fill(shadow);
        let style = PrimitiveStyle::with_fill(fg);

        for (px, py) in [(left, top), (right, top), (left, bottom), (right, bottom)] {
            let _ = Rectangle::new(Point::new(px + 2, py + 3), Size::new(pane, pane))
                .into_styled(shadow_style)
                .draw(canvas);
            let _ = Rectangle::new(Point::new(px, py), Size::new(pane, pane))
                .into_styled(style)
                .draw(canvas);
        }
    } else if icon.eq_ignore_ascii_case("arch") {
        let tri_shadow = Triangle::new(
            Point::new(cx + 2, cy - 15),
            Point::new(cx - 14, cy + 17),
            Point::new(cx + 18, cy + 17),
        );
        let _ = tri_shadow
            .into_styled(PrimitiveStyle::with_stroke(shadow, 3))
            .draw(canvas);
        let tri = Triangle::new(
            Point::new(cx, cy - 17),
            Point::new(cx - 16, cy + 15),
            Point::new(cx + 16, cy + 15),
        );
        let _ = tri
            .into_styled(PrimitiveStyle::with_stroke(fg, 3))
            .draw(canvas);
    } else {
        let _ = Circle::with_center(Point::new(cx + 2, cy + 3), 32)
            .into_styled(PrimitiveStyle::with_stroke(shadow, 3))
            .draw(canvas);
        let _ = Circle::with_center(Point::new(cx, cy), 32)
            .into_styled(PrimitiveStyle::with_stroke(fg, 3))
            .draw(canvas);
        let _ = Circle::with_center(Point::new(cx, cy), 11)
            .into_styled(PrimitiveStyle::with_fill(fg))
            .draw(canvas);
    }
}

fn truncate_label(text: &str, max_chars: usize) -> &str {
    if text.len() <= max_chars {
        text
    } else {
        &text[..max_chars]
    }
}
