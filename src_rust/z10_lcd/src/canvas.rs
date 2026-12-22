use windows_sys::Win32::Foundation::SYSTEMTIME;

pub struct Z10Canvas {
    pub bands: [[u8; 160]; 4],
}

impl Z10Canvas {
    pub fn new() -> Self {
        Self {
            bands: [[0u8; 160]; 4],
        }
    }

    pub fn clear(&mut self) {
        for b in &mut self.bands {
            b.fill(0);
        }
    }

    pub fn set_pixel(&mut self, x: i32, y: i32, on: bool) {
        if (0..160).contains(&x) && (0..32).contains(&y) {
            let ux = x as usize;
            let b = (y >> 3) as usize;
            let mask = 1u8 << (7 - (y & 7));
            if on {
                self.bands[b][ux] |= mask;
            } else {
                self.bands[b][ux] &= !mask;
            }
        }
    }

    pub fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, on: bool) {
        let x0 = x0.max(0);
        let x1 = x1.min(159);
        let y0 = y0.max(0);
        let y1 = y1.min(31);
        if x0 > x1 || y0 > y1 {
            return;
        }
        for y in y0..=y1 {
            let b = (y >> 3) as usize;
            let m = 1u8 << (7 - (y & 7));
            if on {
                for x in x0..=x1 {
                    self.bands[b][x as usize] |= m;
                }
            } else {
                let im = !m;
                for x in x0..=x1 {
                    self.bands[b][x as usize] &= im;
                }
            }
        }
    }

    pub fn draw_hline(&mut self, x0: i32, x1: i32, y: i32) {
        if (0..32).contains(&y) {
            let x0 = x0.max(0);
            let x1 = x1.min(159);
            if x0 > x1 {
                return;
            }
            let b = (y >> 3) as usize;
            let m = 1u8 << (7 - (y & 7));
            for x in x0..=x1 {
                self.bands[b][x as usize] |= m;
            }
        }
    }

    pub fn draw_vline(&mut self, x: i32, y0: i32, y1: i32) {
        if !(0..160).contains(&x) {
            return;
        }
        let ux = x as usize;
        for b in 0..4 {
            let by0 = (b as i32) * 8;
            let by1 = by0 + 7;
            if y1 < by0 || y0 > by1 {
                continue;
            }
            let lo = y0.max(by0) - by0;
            let hi = y1.min(by1) - by0;
            let mut m = 0u8;
            for bit in lo..=hi {
                m |= 1u8 << (7 - bit);
            }
            self.bands[b][ux] |= m;
        }
    }

    pub fn draw_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.draw_hline(x0, x1, y0);
        self.draw_hline(x0, x1, y1);
        if (0..160).contains(&x0) {
            self.draw_vline(x0, y0, y1);
        }
        if (0..160).contains(&x1) {
            self.draw_vline(x1, y0, y1);
        }
    }

    pub fn blit_text_clipped(&mut self, x: i32, y: i32, text: &str, min_x: i32, max_x: i32) -> i32 {
        let mut cx = x;
        for ch in text.chars() {
            let cols = font_cols(ch);
            for rx in 0..5 {
                let tx = cx + rx as i32;
                if tx < min_x || tx > max_x {
                    continue;
                }
                let col = cols[rx];
                for ry in 0..7 {
                    if ((col >> (7 - ry)) & 1) != 0 {
                        self.set_pixel(tx, y + ry as i32, true);
                    }
                }
            }
            cx += 6;
        }
        cx
    }

    pub fn blit_text_2x(&mut self, x: i32, y: i32, text: &str, min_x: i32, max_x: i32) -> i32 {
        let mut cx = x;
        for ch in text.chars() {
            let cols = font_cols(ch);
            for rx in 0..5 {
                let col = cols[rx];
                for ry in 0..7 {
                    if ((col >> (7 - ry)) & 1) != 0 {
                        let px = cx + (rx as i32) * 2;
                        let py = y + (ry as i32) * 2;
                        for dx in 0..2 {
                            let tx = px + dx;
                            if tx >= min_x && tx <= max_x {
                                self.set_pixel(tx, py, true);
                                self.set_pixel(tx, py + 1, true);
                            }
                        }
                    }
                }
            }
            cx += 12;
        }
        cx
    }

    pub fn blit_text(&mut self, x: i32, y: i32, text: &str) -> i32 {
        let b0 = (y >> 3) as usize;
        let sh = (y & 7) as u32;
        let mut cx = x;
        for ch in text.chars() {
            let cols = font_cols(ch);
            if sh == 0 {
                if b0 < 4 {
                    for i in 0..5 {
                        let tx = cx + i as i32;
                        if (0..160).contains(&tx) {
                            self.bands[b0][tx as usize] |= cols[i];
                        }
                    }
                }
            } else {
                let inv = 8 - sh;
                for i in 0..5 {
                    let tx = cx + i as i32;
                    if (0..160).contains(&tx) {
                        let v = cols[i];
                        if b0 < 4 {
                            self.bands[b0][tx as usize] |= v >> sh;
                        }
                        if b0 + 1 < 4 {
                            self.bands[b0 + 1][tx as usize] |= v << inv;
                        }
                    }
                }
            }
            cx += 6;
        }
        cx
    }

    pub fn blit_text_inv(&mut self, x: i32, y: i32, text: &str, pad_x: i32, pad_y: i32) -> i32 {
        if text.is_empty() {
            return x;
        }
        let char_count = text.chars().count() as i32;
        let w = char_count * 6 - 1;
        self.fill_rect(x - pad_x, y - pad_y, x + w - 1 + pad_x, y + 6 + pad_y, true);
        let mut cx = x;
        for ch in text.chars() {
            let cols = font_cols(ch);
            for rx in 0..5 {
                let col = cols[rx];
                for ry in 0..7 {
                    if ((col >> (7 - ry)) & 1) != 0 {
                        self.set_pixel(cx + rx as i32, y + ry as i32, false);
                    }
                }
            }
            cx += 6;
        }
        cx + pad_x
    }

    pub fn draw_big_hhmm(&mut self, x: i32, hhmm: &str) -> i32 {
        let mut cx = x;
        for ch in hhmm.chars() {
            if let Some((adv, cols)) = big_digit(ch) {
                for (i, &mask) in cols.iter().enumerate() {
                    let tx = cx + i as i32;
                    if (0..160).contains(&tx) {
                        let ux = tx as usize;
                        self.bands[0][ux] |= ((mask >> 24) & 0xFF) as u8;
                        self.bands[1][ux] |= ((mask >> 16) & 0xFF) as u8;
                        self.bands[2][ux] |= ((mask >> 8) & 0xFF) as u8;
                        self.bands[3][ux] |= (mask & 0xFF) as u8;
                    }
                }
                cx += adv;
            }
        }
        cx
    }

    pub fn draw_bar(&mut self, x: i32, y: i32, w: i32, h: i32, pct: i32) {
        let pct_c = pct.clamp(0, 100) as f64;
        let mut fill_w = (((w - 4) as f64) * pct_c / 100.0).round() as i32;
        if pct > 0 && fill_w < 1 {
            fill_w = 1;
        }
        let b0 = (y >> 3) as usize;
        let sh = (y & 7) as u32;
        let top_edge: u8 = 0x80;
        let bot_edge: u8 = 1u8 << (8 - h);
        let mut full_col: u8 = 0;
        for r in 0..h {
            full_col |= 1u8 << (7 - r);
        }
        let mut fill_col: u8 = top_edge | bot_edge;
        for r in 2..(h - 2) {
            fill_col |= 1u8 << (7 - r);
        }
        let empty_col: u8 = top_edge | bot_edge;
        let has_b1 = (sh as i32 + h > 8) && (b0 + 1 < 4);
        let inv = 8 - sh;

        for dx in 0..w {
            let tx = x + dx;
            if !(0..160).contains(&tx) {
                continue;
            }
            let col = if dx == 0 || dx == w - 1 {
                full_col
            } else if dx >= 2 && dx < 2 + fill_w {
                fill_col
            } else {
                empty_col
            };
            let ux = tx as usize;
            if b0 < 4 {
                self.bands[b0][ux] |= col >> sh;
            }
            if has_b1 {
                self.bands[b0 + 1][ux] |= col << inv;
            }
        }
    }

    pub fn draw_dots(&mut self, x0: i32, x1: i32, y: i32, step: usize) {
        let lo = x0.max(0);
        let hi = x1.min(159);
        if lo > hi {
            return;
        }
        let mut x = lo;
        while x <= hi {
            self.set_pixel(x, y, true);
            x += step as i32;
        }
    }

    pub fn draw_seg_bar(&mut self, x: i32, y: i32, w: i32, h: i32, pct: i32, seg_w: i32, gap: i32, ticks: bool) {
        self.draw_rect(x, y, x + w - 1, y + h - 1);
        if ticks && w >= 24 {
            for &frac in &[0.25f64, 0.5, 0.75] {
                let tx = x + (((w - 1) as f64) * frac).round() as i32;
                self.set_pixel(tx, (y - 1).max(0), true);
            }
        }
        let ix0 = x + 2;
        let iw = w - 4;
        if iw <= 0 || h < 4 {
            return;
        }
        let pct_c = pct.clamp(0, 100) as f64;
        let mut fill_w = ((iw as f64) * pct_c / 100.0).round() as i32;
        if pct > 0 && fill_w < 2 {
            fill_w = 2;
        }
        let period = seg_w + gap;
        for dx in 0..fill_w {
            if (dx % period) < seg_w {
                for ry in (y + 2)..(y + h - 2) {
                    self.set_pixel(ix0 + dx, ry, true);
                }
            }
        }
    }

    pub fn draw_graph(&mut self, x: i32, y: i32, w: i32, h: i32, history: &[f64], auto_scale: bool) {
        self.draw_rect(x, y, x + w - 1, y + h - 1);
        let ix0 = x + 2;
        let iy0 = y + 2;
        let iw = w - 4;
        let ih = h - 4;
        if iw <= 1 || ih <= 1 {
            return;
        }
        let mid_y = iy0 + (ih / 2);
        self.draw_dots(ix0, ix0 + iw - 1, mid_y, 4);
        let max_pts = (iw / 2) as usize;
        let pts = if history.is_empty() {
            &[0.0][..]
        } else if history.len() > max_pts {
            &history[history.len() - max_pts..]
        } else {
            history
        };
        let top_ref = if auto_scale {
            pts.iter().copied().fold(12.0f64, f64::max)
        } else {
            100.0
        };
        let mut sx = ix0 + iw - (pts.len() as i32) * 2;
        let bot = iy0 + ih - 1;
        for &val in pts {
            let clamped = val.clamp(0.0, top_ref);
            let mut bh = ((ih as f64) * clamped / top_ref).round() as i32;
            if bh < 1 && val > 0.0 {
                bh = 1;
            }
            if bh > 0 {
                self.fill_rect(sx, bot - bh + 1, sx + 1, bot, true);
            }
            sx += 2;
        }
    }

    pub fn draw_glyph_rows(&mut self, x: i32, y: i32, rows: &[&str]) -> i32 {
        for (ry, row) in rows.iter().enumerate() {
            for (rx, ch) in row.bytes().enumerate() {
                if ch == b'1' {
                    self.set_pixel(x + rx as i32, y + ry as i32, true);
                }
            }
        }
        x + rows.first().map(|r| r.len() as i32).unwrap_or(0)
    }

    pub fn draw_bitmap_num(&mut self, x: i32, y: i32, text: &str, is_esports: bool, gap: i32) -> i32 {
        let mut cx = x;
        for ch in text.chars() {
            if let Some(d) = ch.to_digit(10) {
                let rows = if is_esports {
                    ESPORTS_DIGITS[d as usize]
                } else {
                    MED_DIGITS[d as usize]
                };
                cx = self.draw_glyph_rows(cx, y, rows) + gap;
            }
        }
        cx
    }

    pub fn draw_accent_tag(&mut self, x: i32, y: i32, text: &str) -> i32 {
        self.fill_rect(x, y, x + 1, y + 6, true);
        self.blit_text(x + 4, y, text)
    }

    pub fn draw_slant_bar(&mut self, x: i32, y: i32, w: i32, h: i32, pct: i32) {
        self.draw_hline(x, x + w - 1, y + h - 1);
        let usable = (w - h).max(1);
        let pct_c = pct.clamp(0, 100) as f64;
        let mut fill_w = ((usable as f64) * pct_c / 100.0).round() as i32;
        if pct > 0 && fill_w < 1 {
            fill_w = 1;
        }
        for dy in 0..(h - 1) {
            let slant = (h - 2) - dy;
            for dx in 0..fill_w {
                self.set_pixel(x + dx + slant, y + dy, true);
            }
        }
    }
}

fn font_cols_exact(ch: char) -> Option<[u8; 5]> {
    let rows: [u8; 7] = match ch {
        ' ' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x06, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        ':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '%' => [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03],
        '°' => [0x06, 0x09, 0x06, 0x00, 0x00, 0x00, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '>' => [0x10, 0x08, 0x04, 0x02, 0x04, 0x08, 0x10],
        '[' => [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E],
        ']' => [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        'a' => [0x00, 0x00, 0x0E, 0x01, 0x0F, 0x11, 0x0F],
        'b' => [0x10, 0x10, 0x1E, 0x11, 0x11, 0x11, 0x1E],
        'c' => [0x00, 0x00, 0x0E, 0x10, 0x10, 0x11, 0x0E],
        'd' => [0x01, 0x01, 0x0F, 0x11, 0x11, 0x11, 0x0F],
        'e' => [0x00, 0x00, 0x0E, 0x11, 0x1F, 0x10, 0x0E],
        'f' => [0x06, 0x09, 0x08, 0x1E, 0x08, 0x08, 0x08],
        'g' => [0x00, 0x0F, 0x11, 0x11, 0x0F, 0x01, 0x0E],
        'h' => [0x10, 0x10, 0x16, 0x19, 0x11, 0x11, 0x11],
        'i' => [0x04, 0x00, 0x0C, 0x04, 0x04, 0x04, 0x0E],
        'j' => [0x02, 0x00, 0x06, 0x02, 0x02, 0x12, 0x0C],
        'k' => [0x10, 0x10, 0x12, 0x14, 0x18, 0x14, 0x12],
        'l' => [0x0C, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'm' => [0x00, 0x00, 0x1A, 0x15, 0x15, 0x11, 0x11],
        'n' => [0x00, 0x00, 0x16, 0x19, 0x11, 0x11, 0x11],
        'o' => [0x00, 0x00, 0x0E, 0x11, 0x11, 0x11, 0x0E],
        'p' => [0x00, 0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10],
        'r' => [0x00, 0x00, 0x16, 0x19, 0x10, 0x10, 0x10],
        's' => [0x00, 0x00, 0x0F, 0x10, 0x0E, 0x01, 0x1E],
        't' => [0x08, 0x08, 0x1E, 0x08, 0x08, 0x09, 0x06],
        'u' => [0x00, 0x00, 0x11, 0x11, 0x11, 0x13, 0x0D],
        'v' => [0x00, 0x00, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'á' => [0x02, 0x04, 0x0E, 0x01, 0x0F, 0x11, 0x0F],
        'é' => [0x02, 0x04, 0x0E, 0x11, 0x1F, 0x10, 0x0E],
        'í' => [0x02, 0x04, 0x00, 0x0C, 0x04, 0x04, 0x0E],
        'ó' => [0x02, 0x04, 0x0E, 0x11, 0x11, 0x11, 0x0E],
        'ú' => [0x02, 0x04, 0x11, 0x11, 0x11, 0x13, 0x0D],
        'ñ' => [0x0D, 0x12, 0x00, 0x16, 0x19, 0x11, 0x11],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x0C, 0x04, 0x08],
        '|' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        '↓' => [0x04, 0x04, 0x04, 0x04, 0x15, 0x0E, 0x04],
        '↑' => [0x04, 0x0E, 0x15, 0x04, 0x04, 0x04, 0x04],
        '^' => [0x04, 0x0A, 0x11, 0x00, 0x00, 0x00, 0x00],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        '¡' => [0x04, 0x00, 0x04, 0x04, 0x04, 0x04, 0x04],
        '?' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04],
        '¿' => [0x04, 0x00, 0x04, 0x08, 0x10, 0x11, 0x0E],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '"' => [0x0A, 0x0A, 0x0A, 0x00, 0x00, 0x00, 0x00],
        '\'' => [0x04, 0x04, 0x04, 0x00, 0x00, 0x00, 0x00],
        '*' => [0x04, 0x15, 0x0E, 0x1F, 0x0E, 0x15, 0x04],
        '★' => [0x04, 0x04, 0x1F, 0x0E, 0x0E, 0x1B, 0x11],
        '♥' => [0x00, 0x0A, 0x1F, 0x1F, 0x0E, 0x04, 0x00],
        '☺' => [0x0E, 0x11, 0x1B, 0x11, 0x1B, 0x15, 0x0E],
        '☹' => [0x0E, 0x11, 0x1B, 0x11, 0x15, 0x1B, 0x0E],
        '❄' => [0x04, 0x15, 0x0E, 0x1F, 0x0E, 0x15, 0x04],
        '♪' => [0x06, 0x05, 0x04, 0x04, 0x0C, 0x1C, 0x18],
        '☀' => [0x15, 0x0E, 0x1F, 0x1F, 0x1F, 0x0E, 0x15],
        '♦' => [0x04, 0x0E, 0x1F, 0x1F, 0x1F, 0x0E, 0x04],
        '@' => [0x0E, 0x11, 0x17, 0x15, 0x17, 0x10, 0x0E],
        '#' => [0x0A, 0x0A, 0x1F, 0x0A, 0x1F, 0x0A, 0x0A],
        '&' => [0x0C, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0D],
        'Á' => [0x02, 0x04, 0x0E, 0x11, 0x1F, 0x11, 0x11],
        'É' => [0x02, 0x04, 0x1F, 0x10, 0x1E, 0x10, 0x1F],
        'Í' => [0x02, 0x04, 0x0E, 0x04, 0x04, 0x04, 0x0E],
        'Ó' => [0x02, 0x04, 0x0E, 0x11, 0x11, 0x11, 0x0E],
        'Ú' => [0x02, 0x04, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'Ñ' => [0x0D, 0x12, 0x11, 0x19, 0x15, 0x13, 0x11],
        'Ü' => [0x0A, 0x00, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'ü' => [0x0A, 0x00, 0x00, 0x11, 0x11, 0x13, 0x0D],
        _ => return None,
    };
    let mut cols = [0u8; 5];
    for rx in 0..5 {
        let mut col = 0u8;
        for ry in 0..7 {
            if ((rows[ry] >> (4 - rx)) & 1) != 0 {
                col |= 1u8 << (7 - ry);
            }
        }
        cols[rx] = col;
    }
    Some(cols)
}

fn font_cols(ch: char) -> [u8; 5] {
    if let Some(c) = font_cols_exact(ch) {
        return c;
    }
    let up = ch.to_uppercase().next().unwrap_or(' ');
    font_cols_exact(up).unwrap_or([0; 5])
}

fn rect_mask(cols: &mut [u32], x0: usize, y0: usize, x1: usize, y1: usize) {
    let mut mask = 0u32;
    for yy in y0..=y1 {
        mask |= 1u32 << (31 - yy);
    }
    for xx in x0..=x1 {
        cols[xx] |= mask;
    }
}

fn big_digit(ch: char) -> Option<(i32, Vec<u32>)> {
    if ch == ':' {
        let mut c = vec![0u32; 4];
        rect_mask(&mut c, 1, 6, 3, 8);
        rect_mask(&mut c, 1, 13, 3, 15);
        return Some((6, c));
    }
    if ch == '1' {
        let mut c = vec![0u32; 7];
        rect_mask(&mut c, 3, 2, 4, 19);
        rect_mask(&mut c, 1, 4, 2, 5);
        rect_mask(&mut c, 1, 18, 6, 19);
        return Some((9, c));
    }
    let segs = match ch {
        '0' => "abcdef",
        '2' => "abged",
        '3' => "abgcd",
        '4' => "fgbc",
        '5' => "afgcd",
        '6' => "afgecd",
        '7' => "abc",
        '8' => "abcdefg",
        '9' => "abcdfg",
        _ => return None,
    };
    const W: usize = 10;
    const H: usize = 18;
    const M: usize = 8;
    const Y: usize = 2;
    let mut c = vec![0u32; W];
    if segs.contains('a') { rect_mask(&mut c, 1, Y, W - 2, Y + 1); }
    if segs.contains('g') { rect_mask(&mut c, 1, Y + M, W - 2, Y + M + 1); }
    if segs.contains('d') { rect_mask(&mut c, 1, Y + H - 2, W - 2, Y + H - 1); }
    if segs.contains('f') { rect_mask(&mut c, 0, Y + 1, 1, Y + M); }
    if segs.contains('e') { rect_mask(&mut c, 0, Y + M + 1, 1, Y + H - 2); }
    if segs.contains('b') { rect_mask(&mut c, W - 2, Y + 1, W - 1, Y + M); }
    if segs.contains('c') { rect_mask(&mut c, W - 2, Y + M + 1, W - 1, Y + H - 2); }
    Some((W as i32 + 2, c))
}

const MED_DIGITS: [&[&str]; 10] = [
    &[" 11111 ","11   11","11   11","11  111","11 1 11","111  11","11   11","11   11","11   11"," 11111 ","       "],
    &["  11 "," 111 ","1 11 ","  11 ","  11 ","  11 ","  11 ","  11 ","  11 ","11111","     "],
    &[" 11111 ","11   11","     11","     11","  1111 "," 11    ","11     ","11     ","11   11","1111111","       "],
    &[" 11111 ","11   11","     11","     11","  1111 ","     11","     11","     11","11   11"," 11111 ","       "],
    &["    111","   1111","  11 11"," 11  11","11   11","1111111","     11","     11","     11","     11","       "],
    &["1111111","11     ","11     ","111111 ","     11","     11","     11","     11","11   11"," 11111 ","       "],
    &[" 11111 ","11   11","11     ","11     ","111111 ","11   11","11   11","11   11","11   11"," 11111 ","       "],
    &["1111111","     11","     11","    11 ","   11  ","   11  ","  11   ","  11   ","  11   ","  11   ","       "],
    &[" 11111 ","11   11","11   11","11   11"," 11111 ","11   11","11   11","11   11","11   11"," 11111 ","       "],
    &[" 11111 ","11   11","11   11","11   11"," 111111","     11","     11","     11","11   11"," 11111 ","       "],
];

const ESPORTS_DIGITS: [&[&str]; 10] = [
    &[" 111111 ","111  111","11    11","11    11","11   111","11  1 11","11 1  11","111   11","11    11","11    11","11    11","111  111"," 111111 ","        "],
    &["   111 ","  1111 "," 11 11 ","11  11 ","    11 ","    11 ","    11 ","    11 ","    11 ","    11 ","    11 ","    11 ","1111111","       "],
    &[" 111111 ","111  111","      11","      11","      11","     111","  11111 "," 111    ","11      ","11      ","11      ","11111111","11111111","        "],
    &[" 111111 ","111  111","      11","      11","      11","  11111 ","  11111 ","      11","      11","      11","      11","111  111"," 111111 ","        "],
    &["     111","    1111","   11 11","  11  11"," 11   11","11    11","11111111","11111111","      11","      11","      11","      11","      11","        "],
    &["11111111","11111111","11      ","11      ","11      ","1111111 ","      11","      11","      11","      11","      11","111  111"," 111111 ","        "],
    &[" 111111 ","111  111","11      ","11      ","11      ","1111111 ","111  111","11    11","11    11","11    11","11    11","111  111"," 111111 ","        "],
    &["11111111","11111111","      11","     11 ","     11 ","    11  ","   11   ","   11   ","  11    ","  11    ","  11    ","  11    ","  11    ","        "],
    &[" 111111 ","111  111","11    11","11    11","11    11"," 111111 "," 111111 ","11    11","11    11","11    11","11    11","111  111"," 111111 ","        "],
    &[" 111111 ","111  111","11    11","11    11","11    11","111  111"," 1111111","      11","      11","      11","      11","111  111"," 111111 ","        "],
];

// SYSTEMTIME wDayOfWeek: 0=Sunday, 1=Monday, ... 6=Saturday
const DAYS_ES: [&str; 7] = ["Dom", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb"];

fn fmt_speed(kbps: f64) -> String {
    if kbps >= 10240.0 {
        format!("{:4.0}M", kbps / 1024.0)
    } else if kbps >= 1000.0 {
        format!("{:4.1}M", kbps / 1024.0)
    } else if kbps >= 100.0 {
        format!("{:4.0}K", kbps)
    } else {
        format!("{:4.1}K", kbps)
    }
}

fn format_hhmm(st: &SYSTEMTIME, use_12h: bool) -> String {
    let h = if use_12h {
        let h12 = st.wHour % 12;
        if h12 == 0 { 12 } else { h12 }
    } else {
        st.wHour
    };
    format!("{:02}:{:02}", h, st.wMinute)
}

pub fn render_frame_bands(
    canvas: &mut Z10Canvas,
    cpu: i32,
    ram: i32,
    gpu_util: i32,
    gpu_temp: i32,
    now: &SYSTEMTIME,
    style: &str,
    use_12h: bool,
    custom_text: &str,
    custom_mode: &str,
    cpu_hist: &[f64],
    gpu_hist: &[f64],
    net_hist: &[f64],
    ram_gb: f64,
    rx_kbps: f64,
    tx_kbps: f64,
) -> [[u8; 160]; 4] {
    canvas.clear();
    let day_s = DAYS_ES[(now.wDayOfWeek as usize).min(6)];
    let hhmm = format_hhmm(now, use_12h);
    let ss = format!("{:02}", now.wSecond);
    let hhmmss = format!("{}:{}", hhmm, ss);
    let ddmmyy = format!("{:02}/{:02}/{:02}", now.wDay, now.wMonth, now.wYear % 100);
    let ddmm = format!("{:02}/{:02}", now.wDay, now.wMonth);

    let show_gpu_util = gpu_temp <= 0 || ((now.wSecond as i32 % 7) < 4);

    match style {
        "stealth_cyber" => {
            canvas.blit_text(1, 0, "[GAME]");
            canvas.blit_text(58, 0, &hhmm);
            canvas.blit_text(118, 0, &format!("RAM{:3}%", ram));
            canvas.draw_dots(0, 159, 8, 2);

            for i in 0..21 {
                let y_d = 10 + i;
                let x_d = 82 - (i / 3);
                canvas.set_pixel(x_d, y_d, true);
                canvas.set_pixel(x_d + 2, y_d, true);
            }

            canvas.draw_accent_tag(1, 11, "GPU");
            let gt = if gpu_temp > 0 { format!("{:2}°", gpu_temp) } else { "--°".to_string() };
            canvas.blit_text(3, 22, &gt);
            let nx_g = canvas.draw_bitmap_num(if gpu_util >= 100 { 27 } else { 28 }, 10, &format!("{}", gpu_util), false, 1);
            canvas.blit_text(nx_g + 1, 13, "%");
            canvas.draw_slant_bar(30, 24, 41, 6, gpu_util);

            let pk = cpu_hist.iter().copied().fold(cpu as f64, f64::max).round() as i32;
            canvas.draw_accent_tag(88, 11, "CPU");
            canvas.blit_text(89, 22, &format!("^{}", pk));
            let nx_c = canvas.draw_bitmap_num(if cpu >= 100 { 114 } else { 115 }, 10, &format!("{}", cpu), false, 1);
            canvas.blit_text(nx_c + 1, 13, "%");
            canvas.draw_slant_bar(117, 24, 41, 6, cpu);
        }
        "oled_pure" => {
            canvas.blit_text(2, 2, &hhmm);
            canvas.draw_accent_tag(2, 12, "GAME");
            canvas.draw_hline(2, 32, 21);
            let gt = if gpu_temp > 0 { format!("{:2}°C", gpu_temp) } else { "--°C".to_string() };
            canvas.blit_text(2, 24, &gt);

            canvas.draw_vline(37, 1, 30);
            canvas.set_pixel(36, 1, true); canvas.set_pixel(38, 1, true);
            canvas.set_pixel(36, 30, true); canvas.set_pixel(38, 30, true);

            for &(y_r, lbl, pct) in &[(1, "GPU", gpu_util), (12, "CPU", cpu), (23, "RAM", ram)] {
                canvas.blit_text(42, y_r, lbl);
                canvas.draw_hline(63, 128, y_r + 3);
                let filled_blocks = (11.0 * (pct.clamp(0, 100) as f64) / 100.0).round() as i32;
                for bi in 0..11 {
                    let bx = 63 + bi * 6;
                    if bi < filled_blocks {
                        canvas.fill_rect(bx, y_r + 1, bx + 4, y_r + 5, true);
                    } else {
                        canvas.set_pixel(bx + 2, y_r + 2, true);
                        canvas.set_pixel(bx + 2, y_r + 4, true);
                    }
                }
                canvas.blit_text(135, y_r, &format!("{:3}%", pct));
            }
        }
        "tactical_visor" => {
            for &(cx_r, dx_r) in &[(0, 1), (159, -1)] {
                for &(cy_r, dy_r) in &[(0, 1), (31, -1)] {
                    for k_r in 0..5 {
                        canvas.set_pixel(cx_r + dx_r * k_r, cy_r, true);
                        canvas.set_pixel(cx_r, cy_r + dy_r * k_r, true);
                    }
                }
            }
            let gt = if gpu_temp > 0 { format!("{:2}°", gpu_temp) } else { "--°".to_string() };
            canvas.blit_text(5, 1, &format!("GPU{:3}%", gpu_util));
            canvas.blit_text(59, 1, &gt);
            canvas.draw_dots(5, 77, 10, 2);
            if gpu_util > 0 {
                let w = (72.0 * (gpu_util as f64) / 100.0).round().max(1.0) as i32;
                canvas.fill_rect(5, 10, 5 + w, 11, true);
            }

            let c_pk = cpu_hist.iter().copied().fold(cpu as f64, f64::max).round() as i32;
            canvas.blit_text(5, 13, &format!("CPU{:3}%", cpu));
            canvas.blit_text(54, 13, &format!("^{}", c_pk));
            canvas.draw_dots(5, 77, 22, 2);
            if cpu > 0 {
                let w = (72.0 * (cpu as f64) / 100.0).round().max(1.0) as i32;
                canvas.fill_rect(5, 22, 5 + w, 23, true);
            }

            canvas.blit_text(5, 24, &format!("RAM{:3}%", ram));
            canvas.blit_text(50, 24, &hhmm);

            let mut yy = 2;
            while yy < 30 {
                canvas.set_pixel(82, yy, true);
                yy += 2;
            }

            let g_max = gpu_hist.iter().copied().fold(0.0f64, f64::max);
            let (g_src, g_lbl, g_pk) = if g_max == 0.0 && c_pk > 0 {
                (cpu_hist, "CPU", c_pk)
            } else {
                (gpu_hist, "GPU", g_max.round() as i32)
            };
            canvas.blit_text(86, 1, g_lbl);
            let p_s = format!("^{}%", g_pk);
            canvas.blit_text(154 - (p_s.chars().count() as i32 * 6 - 1), 1, &p_s);

            let (gx0, gy1, gw, gh) = (86, 29, 68, 18);
            canvas.draw_dots(gx0, gx0 + gw, gy1 + 1, 2);
            let pts = if g_src.len() > 34 { &g_src[g_src.len() - 34..] } else if g_src.is_empty() { &[0.0][..] } else { g_src };
            let top_ref = pts.iter().copied().fold(20.0f64, f64::max);
            for xi in 0..gw {
                let idx_p = ((xi as usize) * pts.len() / (gw as usize)).min(pts.len() - 1);
                let val = pts[idx_p];
                let mut bh = ((gh as f64) * val.clamp(0.0, top_ref) / top_ref).round() as i32;
                if val > 0.0 && bh < 1 {
                    bh = 1;
                }
                for yy in (gy1 - bh + 1)..=gy1 {
                    if yy == gy1 - bh + 1 || (xi % 2 == 0) {
                        canvas.set_pixel(gx0 + xi, yy, true);
                    }
                }
            }
        }
        "esports_core" => {
            canvas.draw_accent_tag(2, 0, "GPU");
            let g_t_e = if gpu_temp > 0 { format!("{}°C", gpu_temp) } else { "--°C".to_string() };
            canvas.blit_text(77 - (g_t_e.chars().count() as i32 * 6 - 1), 0, &g_t_e);
            let gx_n = if gpu_util >= 100 { 6 } else { 10 };
            let nx_e = canvas.draw_bitmap_num(gx_n, 9, &format!("{}", gpu_util), true, 2);
            canvas.blit_text(nx_e + 1, 15, "%");
            canvas.draw_hline(2, 75, 29);
            if gpu_util > 0 {
                let w = (73.0 * (gpu_util as f64) / 100.0).round().max(1.0) as i32;
                canvas.fill_rect(2, 27, 2 + w, 30, true);
            }

            canvas.draw_vline(79, 1, 30);
            canvas.fill_rect(78, 14, 80, 16, true);

            let c_pk = cpu_hist.iter().copied().fold(cpu as f64, f64::max).round() as i32;
            canvas.draw_accent_tag(84, 0, "CPU");
            let pk_s = format!("^{}%", c_pk);
            canvas.blit_text(158 - (pk_s.chars().count() as i32 * 6 - 1), 0, &pk_s);
            let cx_n = if cpu >= 100 { 88 } else { 92 };
            let nx_ec = canvas.draw_bitmap_num(cx_n, 9, &format!("{}", cpu), true, 2);
            canvas.blit_text(nx_ec + 1, 15, "%");
            canvas.blit_text(83, 25, &format!("RAM{:3}%", ram));
            canvas.blit_text(130, 25, &hhmm);
        }
        "hud" => {
            canvas.blit_text(1, 0, &hhmmss);
            canvas.draw_vline(51, 0, 6);
            canvas.blit_text(55, 0, &format!("{} {}", day_s, ddmm));
            canvas.draw_vline(111, 0, 6);
            let t_txt = format!("GPU {}°", gpu_temp);
            canvas.blit_text(159 - (t_txt.chars().count() as i32 * 6 - 1), 0, &t_txt);
            canvas.draw_dots(0, 159, 8, 2);

            let pk = cpu_hist.iter().copied().fold(cpu as f64, f64::max).round() as i32;
            canvas.blit_text(1, 10, &format!("CPU{:3}%", cpu));
            let p_txt = if pk < 100 { format!("^{}%", pk) } else { "^100".to_string() };
            canvas.blit_text(78 - (p_txt.chars().count() as i32 * 6 - 1), 10, &p_txt);
            canvas.draw_graph(1, 18, 77, 14, cpu_hist, true);
            canvas.draw_vline(80, 9, 31);
            canvas.blit_text(83, 10, &format!("GPU{:3}%", gpu_util));
            canvas.draw_seg_bar(127, 10, 32, 7, gpu_util, 4, 1, false);
            canvas.blit_text(83, 24, &format!("RAM{:3}%", ram));
            canvas.draw_seg_bar(127, 24, 32, 7, ram, 4, 1, false);
        }
        "cockpit" => {
            canvas.blit_text(1, 1, "CPU");
            canvas.blit_text(23, 1, &format!("{:>3}%", cpu));
            canvas.draw_seg_bar(1, 9, 46, 6, cpu, 4, 1, false);
            canvas.blit_text(1, 17, "RAM");
            canvas.blit_text(23, 17, &format!("{:>3}%", ram));
            canvas.draw_seg_bar(1, 25, 46, 6, ram, 4, 1, false);

            canvas.draw_vline(49, 1, 31);
            canvas.draw_big_hhmm(53, &hhmm);
            canvas.draw_hline(52, 107, 21);
            canvas.blit_text(53, 24, &format!("{} {}", day_s, ddmm));
            canvas.draw_vline(110, 1, 31);

            canvas.blit_text(113, 1, "GPU");
            canvas.blit_text(135, 1, &format!("{:>3}°", gpu_temp));
            let gpu_temp_pct = ((gpu_temp as f64) * 100.0 / 90.0).round().clamp(0.0, 100.0) as i32;
            canvas.draw_seg_bar(113, 9, 46, 6, gpu_temp_pct, 4, 1, false);
            canvas.blit_text(113, 17, "GPU");
            canvas.blit_text(135, 17, &format!("{:>3}%", gpu_util));
            canvas.draw_seg_bar(113, 25, 46, 6, gpu_util, 4, 1, false);
        }
        "minimal" => {
            let cx = canvas.draw_big_hhmm(2, &hhmm);
            canvas.blit_text(cx + 2, 13, &ss);
            canvas.draw_hline(2, 74, 21);
            canvas.blit_text(2, 24, &format!("{} {}", day_s, ddmmyy));
            canvas.draw_vline(78, 1, 30);
            canvas.fill_rect(77, 1, 79, 1, true);
            canvas.fill_rect(77, 30, 79, 30, true);

            canvas.fill_rect(82, 3, 83, 6, true);
            canvas.blit_text(87, 1, "CPU");
            canvas.draw_dots(107, 131, 7, 4);
            canvas.blit_text(135, 1, &format!("{:>3}%", cpu));

            canvas.fill_rect(82, 14, 83, 17, true);
            canvas.blit_text(87, 12, "GPU");
            canvas.draw_dots(107, 131, 18, 4);
            let g_str = if show_gpu_util { format!("{:>3}%", gpu_util) } else { format!("{:>3}°", gpu_temp) };
            canvas.blit_text(135, 12, &g_str);

            canvas.fill_rect(82, 26, 83, 29, true);
            canvas.blit_text(87, 24, "RAM");
            canvas.draw_dots(107, 126, 30, 4);
            canvas.blit_text(129, 24, &format!("{:4.1}G", ram_gb));
        }
        "telemetry" => {
            canvas.blit_text_inv(2, 1, "CPU", 1, 1);
            canvas.blit_text(22, 1, &format!("{:3}%", cpu));
            canvas.draw_seg_bar(48, 1, 69, 7, cpu, 4, 1, true);

            canvas.blit_text_inv(2, 12, "GPU", 1, 1);
            canvas.blit_text(22, 12, &format!("{:3}°", gpu_temp));
            let gpu_temp_pct = ((gpu_temp as f64) * 100.0 / 90.0).round().clamp(0.0, 100.0) as i32;
            canvas.draw_seg_bar(48, 12, 69, 7, gpu_temp_pct, 4, 1, true);

            canvas.blit_text_inv(2, 24, "RAM", 1, 1);
            canvas.blit_text(22, 24, &format!("{:3}%", ram));
            canvas.draw_seg_bar(48, 24, 69, 7, ram, 4, 1, true);

            canvas.draw_vline(120, 1, 30);
            canvas.blit_text_inv(124, 1, &hhmm, 1, 1);
            canvas.draw_dots(123, 158, 12, 2);
            let g_u = if gpu_util < 100 { format!("G:{:>2}%", gpu_util) } else { "G100%".to_string() };
            canvas.blit_text(123, 16, &g_u);
            canvas.blit_text(123, 24, &format!("{:4.1}G", ram_gb));
        }
        "graphs" => {
            canvas.blit_text(0, 0, &hhmm);
            canvas.draw_vline(30, 0, 6);
            canvas.blit_text(32, 0, &format!("CPU{}%", cpu));
            canvas.draw_vline(74, 0, 6);
            canvas.blit_text(76, 0, &format!("GPU{}°", gpu_temp));
            canvas.draw_vline(112, 0, 6);
            canvas.blit_text(114, 0, &format!("RAM{}%", ram));
            canvas.draw_hline(0, 159, 8);
            canvas.blit_text(2, 10, "CPU");
            let c_pct_s = format!("{}%", cpu);
            canvas.blit_text(77 - (c_pct_s.chars().count() as i32 * 6 - 1), 10, &c_pct_s);
            canvas.draw_graph(1, 18, 77, 14, cpu_hist, true);
            canvas.blit_text(83, 10, "GPU");
            let g_pct_s = format!("{}%", gpu_util);
            canvas.blit_text(158 - (g_pct_s.chars().count() as i32 * 6 - 1), 10, &g_pct_s);
            canvas.draw_graph(82, 18, 77, 14, gpu_hist, true);
        }
        "net" => {
            canvas.blit_text_inv(2, 1, "RED", 1, 1);
            canvas.blit_text(23, 1, &hhmm);
            canvas.draw_vline(54, 0, 8);
            let g_s = if show_gpu_util { format!("G{}%", gpu_util) } else { format!("G{}°", gpu_temp) };
            let top_stats = format!("C{}% {} R{}%", cpu, g_s, ram);
            let tx = (159 - (top_stats.chars().count() as i32 * 6 - 1)).max(57);
            canvas.blit_text(tx, 1, &top_stats);
            canvas.draw_hline(0, 159, 10);
            canvas.blit_text(2, 12, &format!("↓{}/s", fmt_speed(rx_kbps)));
            canvas.blit_text(2, 24, &format!("↑{}/s", fmt_speed(tx_kbps)));
            canvas.draw_vline(52, 11, 31);
            canvas.draw_graph(55, 12, 104, 20, net_hist, true);
        }
        "big_clock" => {
            let cx_big = canvas.draw_big_hhmm(41, &hhmm);
            canvas.blit_text(cx_big + 3, 16, &ss);
            canvas.draw_dots(4, 28, 10, 4);
            canvas.draw_dots(131, 155, 10, 4);
            canvas.draw_hline(0, 159, 23);
            canvas.blit_text(1, 25, &format!("{} {}", day_s, ddmm));
            canvas.draw_vline(55, 24, 31);
            let c_b = format!("C{}%", cpu);
            canvas.blit_text(if c_b.len() >= 5 { 58 } else { 61 }, 25, &c_b);
            canvas.draw_vline(89, 24, 31);
            let g_b = if show_gpu_util { format!("G{}%", gpu_util) } else { format!("G{}°", gpu_temp) };
            canvas.blit_text(if g_b.chars().count() >= 5 { 92 } else { 95 }, 25, &g_b);
            canvas.draw_vline(123, 24, 31);
            let r_b = format!("R{}%", ram);
            canvas.blit_text(if r_b.len() >= 5 { 126 } else { 129 }, 25, &r_b);
        }
        "custom_text" => {
            render_custom_text(canvas, custom_text, custom_mode, now);
        }
        _ => {
            // classic
            let cx = canvas.draw_big_hhmm(2, &hhmm);
            canvas.blit_text(cx + 1, 16, &ss);
            canvas.blit_text(1, 24, day_s);
            canvas.blit_text(22, 24, &ddmmyy);
            canvas.draw_vline(73, 1, 30);

            canvas.blit_text(76, 1, &format!("CPU{:3}%", cpu));
            canvas.draw_bar(120, 1, 39, 7, cpu);

            if show_gpu_util {
                canvas.blit_text(76, 12, &format!("GPU{:3}%", gpu_util));
                canvas.draw_bar(120, 12, 39, 7, gpu_util);
            } else {
                canvas.blit_text(76, 12, &format!("GPU{:3}°", gpu_temp));
                canvas.draw_bar(120, 12, 39, 7, gpu_temp.clamp(0, 100));
            }

            canvas.blit_text(76, 24, &format!("RAM{:3}%", ram));
            canvas.draw_bar(120, 24, 39, 7, ram);
        }
    }

    canvas.bands
}

fn normalize_emoticons(raw: &str) -> String {
    let mut s = raw
        .replace("<3", "♥")
        .replace(":-)", "☺")
        .replace(":)", "☺")
        .replace(":D", "☺")
        .replace(":-(", "☹")
        .replace(":(", "☹");
    if s.trim().is_empty() {
        s = "¡FELIZ NAVIDAD! ★".to_string();
    }
    s
}

fn wrap_lines(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let p = para.trim();
        if p.is_empty() {
            continue;
        }
        if p.chars().count() <= max_chars {
            lines.push(p.to_string());
            continue;
        }
        let mut cur = String::new();
        for word in p.split_whitespace() {
            let wlen = word.chars().count();
            let clen = cur.chars().count();
            if clen == 0 {
                if wlen <= max_chars {
                    cur.push_str(word);
                } else {
                    let mut chunk = String::new();
                    for ch in word.chars() {
                        if chunk.chars().count() >= max_chars {
                            lines.push(std::mem::take(&mut chunk));
                        }
                        chunk.push(ch);
                    }
                    cur = chunk;
                }
            } else if clen + 1 + wlen <= max_chars {
                cur.push(' ');
                cur.push_str(word);
            } else {
                lines.push(std::mem::take(&mut cur));
                cur.push_str(word);
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
    }
    if lines.is_empty() {
        lines.push("EVGA Z10".to_string());
    }
    lines
}

fn render_custom_text(canvas: &mut Z10Canvas, raw_text: &str, mode: &str, now: &SYSTEMTIME) {
    let text = normalize_emoticons(raw_text);
    let phase = (now.wSecond as i32) & 1;

    if mode == "static" {
        // Clean static signboard
        canvas.draw_rect(1, 1, 158, 30);
        for &(cx, cy) in &[(3, 3), (156, 3), (3, 28), (156, 28)] {
            canvas.set_pixel(cx, cy, true);
        }
        let lines = wrap_lines(&text, 24);
        let n = lines.len().min(3);
        let total_h = (n as i32) * 9 - 2;
        let start_y = 16 - (total_h / 2);
        for (i, line) in lines.iter().take(3).enumerate() {
            let w = (line.chars().count() as i32) * 6 - 1;
            let x = (80 - w / 2).max(4);
            let y = start_y + (i as i32) * 9;
            canvas.blit_text_clipped(x, y, line, 4, 155);
        }
        return;
    }

    // "retro50": 1950s Diner / Cinema Marquee aesthetic
    // Outer double beveled border
    canvas.draw_hline(3, 156, 0);
    canvas.draw_hline(3, 156, 31);
    canvas.draw_vline(0, 3, 28);
    canvas.draw_vline(159, 3, 28);
    canvas.set_pixel(1, 2, true); canvas.set_pixel(2, 1, true);
    canvas.set_pixel(158, 2, true); canvas.set_pixel(157, 1, true);
    canvas.set_pixel(1, 29, true); canvas.set_pixel(2, 30, true);
    canvas.set_pixel(158, 29, true); canvas.set_pixel(157, 30, true);

    // Alternating 1950s marquee bulbs along top & bottom
    for bx in (6..=153).step_by(6) {
        let on_top = ((bx / 6) + phase) % 2 == 0;
        if on_top {
            canvas.fill_rect(bx, 2, bx + 1, 3, true);
        } else {
            canvas.set_pixel(bx, 2, true);
        }
        let on_bot = ((bx / 6) + 1 - phase) % 2 == 0;
        if on_bot {
            canvas.fill_rect(bx, 28, bx + 1, 29, true);
        } else {
            canvas.set_pixel(bx, 29, true);
        }
    }
    // Inner retro divider lines
    canvas.draw_hline(4, 155, 5);
    canvas.draw_hline(4, 155, 26);

    // Side retro diamonds
    canvas.set_pixel(3, 15, true); canvas.set_pixel(3, 16, true);
    canvas.set_pixel(4, 14, true); canvas.set_pixel(4, 17, true);
    canvas.set_pixel(156, 15, true); canvas.set_pixel(156, 16, true);
    canvas.set_pixel(155, 14, true); canvas.set_pixel(155, 17, true);

    let single_line = text.replace('\n', " ");
    let char_len = single_line.chars().count() as i32;

    if !text.contains('\n') && char_len <= 12 {
        // Big 2x retro block letters centered!
        let w2 = char_len * 12 - 2;
        let x0 = (80 - w2 / 2).max(6);
        canvas.blit_text_2x(x0, 9, &single_line, 6, 153);
    } else if text.contains('\n') {
        let lines = wrap_lines(&text, 24);
        let n = lines.len().min(2);
        let start_y = if n == 1 { 12 } else { 8 };
        for (i, line) in lines.iter().take(2).enumerate() {
            let w = (line.chars().count() as i32) * 6 - 1;
            let x = (80 - w / 2).max(6);
            canvas.blit_text_clipped(x, start_y + (i as i32) * 9, line, 6, 153);
        }
    } else if char_len <= 24 {
        // Centered 1x text with retro star flourishes
        let w = char_len * 6 - 1;
        let x = (80 - w / 2).max(6);
        canvas.blit_text_clipped(x, 12, &single_line, 6, 153);
    } else {
        // Smooth 1950s marquee scroll for long messages
        let gap_txt = format!("  ★  {}  ★  ", single_line);
        let msg_w = (gap_txt.chars().count() as i32) * 6;
        let tick = ((now.wMinute as i32) * 60 + (now.wSecond as i32)) * 12;
        let offset = tick % msg_w.max(1);
        let mut sx = 6 - offset;
        while sx < 154 {
            canvas.blit_text_clipped(sx, 12, &gap_txt, 6, 153);
            sx += msg_w;
        }
    }
}
