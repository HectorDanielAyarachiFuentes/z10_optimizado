from collections import deque
import ctypes
from ctypes import wintypes
import datetime
import json
import os
import subprocess
import sys
import threading
import time

LCD_DIR = os.path.dirname(os.path.abspath(__file__))
_APP_CANDIDATE = os.path.join(os.path.dirname(LCD_DIR), 'app')
APP_DIR = _APP_CANDIDATE if os.path.isdir(_APP_CANDIDATE) else LCD_DIR
CONFIG_PATH = os.path.join(LCD_DIR, 'z10_config.json')

# 5x7 pixel font stored as 5 vertical column bytes per glyph (bit 7 = top row, bit 0 = bottom row)
_FONT_5X7_ROWS = {
    ' ': [0x00,0x00,0x00,0x00,0x00,0x00,0x00],
    '0': [0x0E,0x11,0x13,0x15,0x19,0x11,0x0E],
    '1': [0x04,0x0C,0x04,0x04,0x04,0x04,0x0E],
    '2': [0x0E,0x11,0x01,0x06,0x08,0x10,0x1F],
    '3': [0x1F,0x02,0x04,0x06,0x01,0x11,0x0E],
    '4': [0x02,0x06,0x0A,0x12,0x1F,0x02,0x02],
    '5': [0x1F,0x10,0x1E,0x01,0x01,0x11,0x0E],
    '6': [0x06,0x08,0x10,0x1E,0x11,0x11,0x0E],
    '7': [0x1F,0x01,0x02,0x04,0x08,0x08,0x08],
    '8': [0x0E,0x11,0x11,0x0E,0x11,0x11,0x0E],
    '9': [0x0E,0x11,0x11,0x0F,0x01,0x02,0x0C],
    ':': [0x00,0x04,0x04,0x00,0x04,0x04,0x00],
    '/': [0x01,0x02,0x02,0x04,0x08,0x08,0x10],
    '%': [0x18,0x19,0x02,0x04,0x08,0x13,0x03],
    '°': [0x06,0x09,0x06,0x00,0x00,0x00,0x00],
    '.': [0x00,0x00,0x00,0x00,0x00,0x0C,0x0C],
    '-': [0x00,0x00,0x00,0x1F,0x00,0x00,0x00],
    '>': [0x10,0x08,0x04,0x02,0x04,0x08,0x10],
    '[': [0x0E,0x08,0x08,0x08,0x08,0x08,0x0E],
    ']': [0x0E,0x02,0x02,0x02,0x02,0x02,0x0E],
    'A': [0x0E,0x11,0x11,0x1F,0x11,0x11,0x11],
    'B': [0x1E,0x11,0x11,0x1E,0x11,0x11,0x1E],
    'C': [0x0E,0x11,0x10,0x10,0x10,0x11,0x0E],
    'D': [0x1C,0x12,0x11,0x11,0x11,0x12,0x1C],
    'E': [0x1F,0x10,0x10,0x1E,0x10,0x10,0x1F],
    'F': [0x1F,0x10,0x10,0x1E,0x10,0x10,0x10],
    'G': [0x0E,0x11,0x10,0x17,0x11,0x11,0x0F],
    'H': [0x11,0x11,0x11,0x1F,0x11,0x11,0x11],
    'I': [0x0E,0x04,0x04,0x04,0x04,0x04,0x0E],
    'J': [0x07,0x02,0x02,0x02,0x02,0x12,0x0C],
    'K': [0x11,0x12,0x14,0x18,0x14,0x12,0x11],
    'L': [0x10,0x10,0x10,0x10,0x10,0x10,0x1F],
    'M': [0x11,0x1B,0x15,0x15,0x11,0x11,0x11],
    'N': [0x11,0x19,0x15,0x13,0x11,0x11,0x11],
    'O': [0x0E,0x11,0x11,0x11,0x11,0x11,0x0E],
    'P': [0x1E,0x11,0x11,0x1E,0x10,0x10,0x10],
    'Q': [0x0E,0x11,0x11,0x11,0x15,0x12,0x0D],
    'R': [0x1E,0x11,0x11,0x1E,0x14,0x12,0x11],
    'S': [0x0F,0x10,0x10,0x0E,0x01,0x01,0x1E],
    'T': [0x1F,0x04,0x04,0x04,0x04,0x04,0x04],
    'U': [0x11,0x11,0x11,0x11,0x11,0x11,0x0E],
    'V': [0x11,0x11,0x11,0x11,0x11,0x0A,0x04],
    'W': [0x11,0x11,0x11,0x15,0x15,0x1B,0x11],
    'X': [0x11,0x11,0x0A,0x04,0x0A,0x11,0x11],
    'Y': [0x11,0x11,0x0A,0x04,0x04,0x04,0x04],
    'Z': [0x1F,0x01,0x02,0x04,0x08,0x10,0x1F],
    'a': [0x00,0x00,0x0E,0x01,0x0F,0x11,0x0F],
    'b': [0x10,0x10,0x1E,0x11,0x11,0x11,0x1E],
    'c': [0x00,0x00,0x0E,0x10,0x10,0x11,0x0E],
    'd': [0x01,0x01,0x0F,0x11,0x11,0x11,0x0F],
    'e': [0x00,0x00,0x0E,0x11,0x1F,0x10,0x0E],
    'f': [0x06,0x09,0x08,0x1E,0x08,0x08,0x08],
    'g': [0x00,0x0F,0x11,0x11,0x0F,0x01,0x0E],
    'h': [0x10,0x10,0x16,0x19,0x11,0x11,0x11],
    'i': [0x04,0x00,0x0C,0x04,0x04,0x04,0x0E],
    'j': [0x02,0x00,0x06,0x02,0x02,0x12,0x0C],
    'k': [0x10,0x10,0x12,0x14,0x18,0x14,0x12],
    'l': [0x0C,0x04,0x04,0x04,0x04,0x04,0x0E],
    'm': [0x00,0x00,0x1A,0x15,0x15,0x11,0x11],
    'n': [0x00,0x00,0x16,0x19,0x11,0x11,0x11],
    'o': [0x00,0x00,0x0E,0x11,0x11,0x11,0x0E],
    'p': [0x00,0x1E,0x11,0x11,0x1E,0x10,0x10],
    'r': [0x00,0x00,0x16,0x19,0x10,0x10,0x10],
    's': [0x00,0x00,0x0F,0x10,0x0E,0x01,0x1E],
    't': [0x08,0x08,0x1E,0x08,0x08,0x09,0x06],
    'u': [0x00,0x00,0x11,0x11,0x11,0x13,0x0D],
    'v': [0x00,0x00,0x11,0x11,0x11,0x0A,0x04],
    'á': [0x02,0x04,0x0E,0x01,0x0F,0x11,0x0F],
    'é': [0x02,0x04,0x0E,0x11,0x1F,0x10,0x0E],
    'í': [0x02,0x04,0x00,0x0C,0x04,0x04,0x0E],
    'ó': [0x02,0x04,0x0E,0x11,0x11,0x11,0x0E],
    'ú': [0x02,0x04,0x11,0x11,0x11,0x13,0x0D],
    'ñ': [0x0D,0x12,0x00,0x16,0x19,0x11,0x11],
    '+': [0x00,0x04,0x04,0x1F,0x04,0x04,0x00],
    ',': [0x00,0x00,0x00,0x00,0x0C,0x04,0x08],
    '|': [0x04,0x04,0x04,0x04,0x04,0x04,0x04],
    '↓': [0x04,0x04,0x04,0x04,0x15,0x0E,0x04],
    '↑': [0x04,0x0E,0x15,0x04,0x04,0x04,0x04],
    '^': [0x04,0x0A,0x11,0x00,0x00,0x00,0x00],
}

def _build_col_font():
    cols_map = {}
    for ch, rows in _FONT_5X7_ROWS.items():
        cols = []
        for rx in range(5):
            col = 0
            for ry in range(7):
                if (rows[ry] >> (4 - rx)) & 1:
                    col |= (1 << (7 - ry))
            cols.append(col)
        cols_map[ch] = tuple(cols)
    return cols_map

FONT_COLS = _build_col_font()

def _build_big_digits():
    digits = {}
    def rect(cols, x0, y0, x1, y1):
        mask = 0
        for yy in range(y0, y1 + 1):
            mask |= (1 << (31 - yy))
        for xx in range(x0, x1 + 1):
            cols[xx] |= mask

    c = [0] * 4
    rect(c, 1, 6, 3, 8)
    rect(c, 1, 13, 3, 15)
    digits[':'] = (6, tuple(c))

    c = [0] * 7
    rect(c, 3, 2, 4, 19)
    rect(c, 1, 4, 2, 5)
    rect(c, 1, 18, 6, 19)
    digits['1'] = (9, tuple(c))

    segs_map = {
        '0': 'abcdef', '2': 'abged', '3': 'abgcd', '4': 'fgbc',
        '5': 'afgcd', '6': 'afgecd', '7': 'abc', '8': 'abcdefg', '9': 'abcdfg',
    }
    W, H, M, Y = 10, 18, 8, 2
    for ch, segs in segs_map.items():
        c = [0] * W
        if 'a' in segs: rect(c, 1, Y, W - 2, Y + 1)
        if 'g' in segs: rect(c, 1, Y + M, W - 2, Y + M + 1)
        if 'd' in segs: rect(c, 1, Y + H - 2, W - 2, Y + H - 1)
        if 'f' in segs: rect(c, 0, Y + 1, 1, Y + M)
        if 'e' in segs: rect(c, 0, Y + M + 1, 1, Y + H - 2)
        if 'b' in segs: rect(c, W - 2, Y + 1, W - 1, Y + M)
        if 'c' in segs: rect(c, W - 2, Y + M + 1, W - 1, Y + H - 2)
        digits[ch] = (W + 2, tuple(c))
    return digits

BIG_DIGITS = _build_big_digits()


def _build_xxl_digits():
    digits = {}
    def rect(cols, x0, y0, x1, y1):
        mask = 0
        for yy in range(y0, y1 + 1):
            mask |= (1 << (31 - yy))
        for xx in range(x0, x1 + 1):
            cols[xx] |= mask

    c = [0] * 4
    rect(c, 1, 5, 3, 7)
    rect(c, 1, 12, 3, 14)
    digits[':'] = (6, tuple(c))

    c = [0] * 10
    rect(c, 4, 0, 6, 19)
    rect(c, 1, 2, 3, 4)
    rect(c, 1, 17, 9, 19)
    digits['1'] = (12, tuple(c))

    segs_map = {
        '0': 'abcdef', '2': 'abged', '3': 'abgcd', '4': 'fgbc',
        '5': 'afgcd', '6': 'afgecd', '7': 'abc', '8': 'abcdefg', '9': 'abcdfg',
    }
    W = 16
    for ch, segs in segs_map.items():
        c = [0] * W
        if 'a' in segs: rect(c, 2, 0, W - 3, 2)
        if 'g' in segs: rect(c, 2, 9, W - 3, 11)
        if 'd' in segs: rect(c, 2, 17, W - 3, 19)
        if 'f' in segs: rect(c, 0, 1, 2, 10)
        if 'e' in segs: rect(c, 0, 10, 2, 18)
        if 'b' in segs: rect(c, W - 3, 1, W - 1, 10)
        if 'c' in segs: rect(c, W - 3, 10, W - 1, 18)
        digits[ch] = (W + 2, tuple(c))
    return digits


XXL_DIGITS = _build_xxl_digits()

_MED_DIGITS = {
    '0': [" 11111 ","11   11","11   11","11  111","11 1 11","111  11","11   11","11   11","11   11"," 11111 ","       "],
    '1': ["  11 "," 111 ","1 11 ","  11 ","  11 ","  11 ","  11 ","  11 ","  11 ","11111","     "],
    '2': [" 11111 ","11   11","     11","     11","  1111 "," 11    ","11     ","11     ","11   11","1111111","       "],
    '3': [" 11111 ","11   11","     11","     11","  1111 ","     11","     11","     11","11   11"," 11111 ","       "],
    '4': ["    111","   1111","  11 11"," 11  11","11   11","1111111","     11","     11","     11","     11","       "],
    '5': ["1111111","11     ","11     ","111111 ","     11","     11","     11","     11","11   11"," 11111 ","       "],
    '6': [" 11111 ","11   11","11     ","11     ","111111 ","11   11","11   11","11   11","11   11"," 11111 ","       "],
    '7': ["1111111","     11","     11","    11 ","   11  ","   11  ","  11   ","  11   ","  11   ","  11   ","       "],
    '8': [" 11111 ","11   11","11   11","11   11"," 11111 ","11   11","11   11","11   11","11   11"," 11111 ","       "],
    '9': [" 11111 ","11   11","11   11","11   11"," 111111","     11","     11","     11","11   11"," 11111 ","       "],
}

_ESPORTS_DIGITS = {
    '0': [" 111111 ","111  111","11    11","11    11","11   111","11  1 11","11 1  11","111   11","11    11","11    11","11    11","111  111"," 111111 ","        "],
    '1': ["   111 ","  1111 "," 11 11 ","11  11 ","    11 ","    11 ","    11 ","    11 ","    11 ","    11 ","    11 ","    11 ","1111111","       "],
    '2': [" 111111 ","111  111","      11","      11","      11","     111","  11111 "," 111    ","11      ","11      ","11      ","11111111","11111111","        "],
    '3': [" 111111 ","111  111","      11","      11","      11","  11111 ","  11111 ","      11","      11","      11","      11","111  111"," 111111 ","        "],
    '4': ["     111","    1111","   11 11","  11  11"," 11   11","11    11","11111111","11111111","      11","      11","      11","      11","      11","        "],
    '5': ["11111111","11111111","11      ","11      ","11      ","1111111 ","      11","      11","      11","      11","      11","111  111"," 111111 ","        "],
    '6': [" 111111 ","111  111","11      ","11      ","11      ","1111111 ","111  111","11    11","11    11","11    11","11    11","111  111"," 111111 ","        "],
    '7': ["11111111","11111111","      11","     11 ","     11 ","    11  ","   11   ","   11   ","  11    ","  11    ","  11    ","  11    ","  11    ","        "],
    '8': [" 111111 ","111  111","11    11","11    11","11    11"," 111111 "," 111111 ","11    11","11    11","11    11","11    11","111  111"," 111111 ","        "],
    '9': [" 111111 ","111  111","11    11","11    11","11    11","111  111"," 1111111","      11","      11","      11","      11","111  111"," 111111 ","        "],
}

DAYS_ES = ('Lun', 'Mar', 'Mié', 'Jue', 'Vie', 'Sáb', 'Dom')


class Z10Canvas:
    __slots__ = ('bands',)

    def __init__(self):
        self.bands = [bytearray(160), bytearray(160), bytearray(160), bytearray(160)]

    def clear(self):
        for b in self.bands:
            b[:] = b'\x00' * 160

    def blit_text(self, x, y, text):
        b0 = y >> 3
        sh = y & 7
        bands = self.bands
        cx = x
        for ch in text:
            cols = FONT_COLS.get(ch)
            if cols is None:
                cols = FONT_COLS.get(ch.upper(), FONT_COLS[' '])
            if sh == 0:
                dst0 = bands[b0]
                for i in range(5):
                    tx = cx + i
                    if 0 <= tx < 160:
                        dst0[tx] |= cols[i]
            else:
                dst0 = bands[b0]
                dst1 = bands[b0 + 1] if b0 + 1 < 4 else None
                inv = 8 - sh
                for i in range(5):
                    tx = cx + i
                    if 0 <= tx < 160:
                        v = cols[i]
                        dst0[tx] |= (v >> sh) & 0xFF
                        if dst1 is not None:
                            dst1[tx] |= (v << inv) & 0xFF
            cx += 6
        return cx

    def draw_big_hhmm(self, x, hhmm):
        bands = self.bands
        cx = x
        for ch in hhmm:
            adv, cols = BIG_DIGITS[ch]
            for i, mask in enumerate(cols):
                tx = cx + i
                if 0 <= tx < 160:
                    bands[0][tx] |= (mask >> 24) & 0xFF
                    bands[1][tx] |= (mask >> 16) & 0xFF
                    bands[2][tx] |= (mask >> 8) & 0xFF
                    bands[3][tx] |= mask & 0xFF
            cx += adv
        return cx

    def draw_xxl_text(self, x, text):
        bands = self.bands
        cx = x
        for ch in text:
            adv, cols = XXL_DIGITS[ch]
            for i, mask in enumerate(cols):
                tx = cx + i
                if 0 <= tx < 160:
                    bands[0][tx] |= (mask >> 24) & 0xFF
                    bands[1][tx] |= (mask >> 16) & 0xFF
                    bands[2][tx] |= (mask >> 8) & 0xFF
                    bands[3][tx] |= mask & 0xFF
            cx += adv
        return cx

    def draw_vline(self, x, y0, y1):
        bands = self.bands
        for b in range(4):
            by0 = b * 8
            by1 = by0 + 7
            if y1 < by0 or y0 > by1:
                continue
            lo = max(y0, by0) - by0
            hi = min(y1, by1) - by0
            m = 0
            for bit in range(lo, hi + 1):
                m |= (1 << (7 - bit))
            bands[b][x] |= m

    def draw_bar(self, x, y, w, h, pct):
        fill_w = int(round((w - 4) * max(0, min(100, pct)) / 100.0))
        if pct > 0 and fill_w < 1:
            fill_w = 1
        b0 = y >> 3
        sh = y & 7
        top_edge = 0x80
        bot_edge = 1 << (8 - h)
        full_col = 0
        for r in range(h):
            full_col |= (1 << (7 - r))
        fill_col = top_edge | bot_edge
        for r in range(2, h - 2):
            fill_col |= (1 << (7 - r))
        empty_col = top_edge | bot_edge

        bands = self.bands
        dst0 = bands[b0]
        dst1 = bands[b0 + 1] if (sh + h > 8 and b0 + 1 < 4) else None
        inv = 8 - sh

        for dx in range(w):
            tx = x + dx
            if dx == 0 or dx == w - 1:
                col = full_col
            elif 2 <= dx < 2 + fill_w:
                col = fill_col
            else:
                col = empty_col
            dst0[tx] |= (col >> sh) & 0xFF
            if dst1 is not None:
                dst1[tx] |= (col << inv) & 0xFF

    def set_pixel(self, x, y, on=True):
        if 0 <= x < 160 and 0 <= y < 32:
            mask = 1 << (7 - (y & 7))
            if on:
                self.bands[y >> 3][x] |= mask
            else:
                self.bands[y >> 3][x] &= (~mask) & 0xFF

    def fill_rect(self, x0, y0, x1, y1, on=True):
        x0, x1 = max(0, x0), min(159, x1)
        y0, y1 = max(0, y0), min(31, y1)
        if x0 > x1 or y0 > y1:
            return
        for y in range(y0, y1 + 1):
            b = self.bands[y >> 3]
            m = 1 << (7 - (y & 7))
            if on:
                for x in range(x0, x1 + 1):
                    b[x] |= m
            else:
                im = (~m) & 0xFF
                for x in range(x0, x1 + 1):
                    b[x] &= im

    def draw_hline(self, x0, x1, y):
        if 0 <= y < 32:
            x0, x1 = max(0, x0), min(159, x1)
            b = self.bands[y >> 3]
            m = 1 << (7 - (y & 7))
            for x in range(x0, x1 + 1):
                b[x] |= m

    def draw_rect(self, x0, y0, x1, y1):
        self.draw_hline(x0, x1, y0)
        self.draw_hline(x0, x1, y1)
        if 0 <= x0 < 160:
            self.draw_vline(x0, y0, y1)
        if 0 <= x1 < 160:
            self.draw_vline(x1, y0, y1)

    def blit_text_inv(self, x, y, text, pad_x=1, pad_y=1):
        if not text:
            return x
        w = len(text) * 6 - 1
        self.fill_rect(x - pad_x, y - pad_y, x + w - 1 + pad_x, y + 6 + pad_y, on=True)
        cx = x
        for ch in text:
            cols = FONT_COLS.get(ch)
            if cols is None:
                cols = FONT_COLS.get(ch.upper(), FONT_COLS[' '])
            for rx in range(5):
                col = cols[rx]
                for ry in range(7):
                    if (col >> (7 - ry)) & 1:
                        self.set_pixel(cx + rx, y + ry, on=False)
            cx += 6
        return cx + pad_x

    def draw_dots(self, x0, x1, y, step=4):
        for x in range(max(0, x0), min(160, x1 + 1), step):
            self.set_pixel(x, y, on=True)

    def draw_seg_bar(self, x, y, w, h, pct, seg_w=4, gap=1, ticks=False):
        self.draw_rect(x, y, x + w - 1, y + h - 1)
        if ticks and w >= 24:
            for frac in (0.25, 0.5, 0.75):
                tx = x + int(round((w - 1) * frac))
                self.set_pixel(tx, max(0, y - 1), on=True)
        ix0 = x + 2
        iw = w - 4
        if iw <= 0 or h < 4:
            return
        fill_w = int(round(iw * max(0, min(100, pct)) / 100.0))
        if pct > 0 and fill_w < 2:
            fill_w = 2
        period = seg_w + gap
        for dx in range(fill_w):
            if (dx % period) < seg_w:
                for ry in range(y + 2, y + h - 2):
                    self.set_pixel(ix0 + dx, ry, on=True)

    def draw_graph(self, x, y, w, h, history, label=None, auto_scale=False, peak_tag=False):
        self.draw_rect(x, y, x + w - 1, y + h - 1)
        ix0 = x + 2
        iy0 = y + 2
        iw = w - 4
        ih = h - 4
        if iw <= 1 or ih <= 1:
            return
        mid_y = iy0 + (ih // 2)
        self.draw_dots(ix0, ix0 + iw - 1, mid_y, step=4)
        max_pts = iw // 2
        pts = list(history)[-max_pts:] if history else [0]
        top_ref = float(max(12, max(pts))) if auto_scale else 100.0
        sx = ix0 + iw - len(pts) * 2
        bot = iy0 + ih - 1
        for val in pts:
            bh = int(round(ih * max(0.0, min(top_ref, float(val))) / top_ref))
            if bh < 1 and val > 0:
                bh = 1
            if bh > 0:
                self.fill_rect(sx, bot - bh + 1, sx + 1, bot, on=True)
            sx += 2
        if label:
            lx, ly = x + 2, y + 2
            self.fill_rect(lx, ly, lx + len(label) * 6 + 1, ly + 9, on=False)
            self.blit_text_inv(lx + 1, ly + 1, label, pad_x=1, pad_y=1)

    def draw_glyph_rows(self, x, y, rows):
        for ry, row in enumerate(rows):
            for rx, ch in enumerate(row):
                if ch == '1':
                    self.set_pixel(x + rx, y + ry, on=True)
        return x + (len(rows[0]) if rows else 0)

    def draw_bitmap_num(self, x, y, text, font_map, gap=1):
        cx = x
        for ch in text:
            glyph = font_map.get(ch)
            if glyph is not None:
                cx = self.draw_glyph_rows(cx, y, glyph) + gap
        return cx

    def draw_accent_tag(self, x, y, text):
        self.fill_rect(x, y, x + 1, y + 6, on=True)
        return self.blit_text(x + 4, y, text)

    def draw_slant_bar(self, x, y, w, h, pct):
        self.draw_hline(x, x + w - 1, y + h - 1)
        usable = max(1, w - h)
        fill_w = int(round(usable * max(0, min(100, pct)) / 100.0))
        if pct > 0 and fill_w < 1:
            fill_w = 1
        for dy in range(h - 1):
            slant = (h - 2) - dy
            for dx in range(fill_w):
                self.set_pixel(x + dx + slant, y + dy, on=True)


STYLE_SPECS = [
    ('classic',        'Clásico (Reloj + Barras)  [Favorito]'),
    ('stealth_cyber',  'Gamer: Stealth Cyber (Biselado)'),
    ('oled_pure',      'Gamer: OLED Pure (Minimalista)'),
    ('tactical_visor', 'Gamer: Tactical Visor (Mira + Gráfica)'),
    ('esports_core',   'Gamer: Esports Core (Dígitos XXL)'),
    ('hud',            'Gamer HUD (Original)'),
    ('cockpit',        'Cockpit (Reloj Central)'),
    ('minimal',        'Minimalista (Estudio)'),
    ('telemetry',      'Telemetría (Máximo Hardware)'),
    ('graphs',         'Dual Gráficas (CPU + GPU)'),
    ('net',            'Monitor de Red (↓ ↑ + Reloj)'),
    ('big_clock',      'Reloj Gigante (Escritorio)'),
]
STYLE_KEYS = [k for k, _ in STYLE_SPECS]
STYLE_NAMES = dict(STYLE_SPECS)
GAME_STYLE_OPTIONS = [
    'stealth_cyber',
    'oled_pure',
    'tactical_visor',
    'esports_core',
    'hud',
    'telemetry',
    'graphs',
]


def load_config():
    cfg = {'style': 'classic', 'auto_game': True, 'game_style': 'stealth_cyber'}
    try:
        with open(CONFIG_PATH, 'r', encoding='utf-8-sig') as f:
            data = json.load(f)
        st = data.get('style', 'classic')
        if st in STYLE_NAMES:
            cfg['style'] = st
        if isinstance(data.get('auto_game'), bool):
            cfg['auto_game'] = data['auto_game']
        gs = data.get('game_style', 'stealth_cyber')
        if gs in GAME_STYLE_OPTIONS:
            cfg['game_style'] = gs
    except Exception:
        pass
    return cfg


def save_config(cfg):
    try:
        out = {
            'style': cfg.get('style', 'classic'),
            'auto_game': bool(cfg.get('auto_game', True)),
            'game_style': cfg.get('game_style', 'stealth_cyber'),
        }
        with open(CONFIG_PATH, 'w', encoding='utf-8') as f:
            json.dump(out, f, indent=2)
    except Exception:
        pass


def _fmt_speed(kbps):
    if kbps >= 10240.0:
        return f"{kbps / 1024.0:4.0f}M"
    if kbps >= 1000.0:
        return f"{kbps / 1024.0:4.1f}M"
    if kbps >= 100.0:
        return f"{kbps:4.0f}K"
    if kbps >= 10.0:
        return f"{kbps:4.1f}K"
    return f"{kbps:4.1f}K"


def render_frame_bands(canvas, cpu, ram, gpu_util, gpu_temp, now, style='classic',
                       cpu_hist=None, gpu_hist=None, net_hist=None, ram_gb=0.0,
                       rx_kbps=0.0, tx_kbps=0.0):
    canvas.clear()
    day_s = DAYS_ES[now.weekday()]

    show_gpu_util = (gpu_temp <= 0) or ((int(now.timestamp()) % 7) < 4)

    if style == 'stealth_cyber':
        canvas.blit_text(1, 0, '[GAME]')
        canvas.blit_text(58, 0, now.strftime('%H:%M'))
        canvas.blit_text(118, 0, f"RAM{ram:3d}%")
        canvas.draw_dots(0, 159, 8, step=2)

        for i in range(21):
            y_d = 10 + i
            x_d = 82 - (i // 3)
            canvas.set_pixel(x_d, y_d, on=True)
            canvas.set_pixel(x_d + 2, y_d, on=True)

        canvas.draw_accent_tag(1, 11, 'GPU')
        canvas.blit_text(3, 22, f"{gpu_temp:2d}°" if gpu_temp > 0 else "--°")
        nx_g = canvas.draw_bitmap_num(27 if gpu_util >= 100 else 28, 10, f"{gpu_util:d}", _MED_DIGITS, gap=1)
        canvas.blit_text(nx_g + 1, 13, '%')
        canvas.draw_slant_bar(30, 24, 41, 6, gpu_util)

        c_hist = list(cpu_hist) if cpu_hist else [cpu]
        pk = max(c_hist)
        canvas.draw_accent_tag(88, 11, 'CPU')
        canvas.blit_text(89, 22, f"^{pk:d}")
        nx_c = canvas.draw_bitmap_num(114 if cpu >= 100 else 115, 10, f"{cpu:d}", _MED_DIGITS, gap=1)
        canvas.blit_text(nx_c + 1, 13, '%')
        canvas.draw_slant_bar(117, 24, 41, 6, cpu)

    elif style == 'oled_pure':
        canvas.blit_text(2, 2, now.strftime('%H:%M'))
        canvas.draw_accent_tag(2, 12, 'GAME')
        canvas.draw_hline(2, 32, 21)
        canvas.blit_text(2, 24, f"{gpu_temp:2d}°C" if gpu_temp > 0 else "--°C")

        canvas.draw_vline(37, 1, 30)
        canvas.set_pixel(36, 1); canvas.set_pixel(38, 1)
        canvas.set_pixel(36, 30); canvas.set_pixel(38, 30)

        for y_r, lbl, pct in ((1, 'GPU', gpu_util), (12, 'CPU', cpu), (23, 'RAM', ram)):
            canvas.blit_text(42, y_r, lbl)
            canvas.draw_hline(63, 128, y_r + 3)
            filled_blocks = int(round(11 * max(0, min(100, pct)) / 100.0))
            for bi in range(11):
                bx = 63 + bi * 6
                if bi < filled_blocks:
                    canvas.fill_rect(bx, y_r + 1, bx + 4, y_r + 5, on=True)
                else:
                    canvas.set_pixel(bx + 2, y_r + 2, on=True)
                    canvas.set_pixel(bx + 2, y_r + 4, on=True)
            canvas.blit_text(135, y_r, f"{pct:3d}%")

    elif style == 'tactical_visor':
        for cx_r, dx_r in ((0, 1), (159, -1)):
            for cy_r, dy_r in ((0, 1), (31, -1)):
                for k_r in range(5):
                    canvas.set_pixel(cx_r + dx_r * k_r, cy_r, on=True)
                    canvas.set_pixel(cx_r, cy_r + dy_r * k_r, on=True)

        g_t_str = f"{gpu_temp:2d}°" if gpu_temp > 0 else "--°"
        canvas.blit_text(5, 1, f"GPU{gpu_util:3d}%")
        canvas.blit_text(59, 1, g_t_str)
        canvas.draw_dots(5, 77, 10, step=2)
        if gpu_util > 0:
            canvas.fill_rect(5, 10, 5 + max(1, int(round(72 * gpu_util / 100.0))), 11, on=True)

        c_hist = list(cpu_hist) if cpu_hist else [cpu]
        c_pk = max(c_hist)
        canvas.blit_text(5, 13, f"CPU{cpu:3d}%")
        canvas.blit_text(54, 13, f"^{c_pk:d}")
        canvas.draw_dots(5, 77, 22, step=2)
        if cpu > 0:
            canvas.fill_rect(5, 22, 5 + max(1, int(round(72 * cpu / 100.0))), 23, on=True)

        canvas.blit_text(5, 24, f"RAM{ram:3d}%")
        canvas.blit_text(50, 24, now.strftime('%H:%M'))

        for yy in range(2, 30, 2):
            canvas.set_pixel(82, yy, on=True)

        g_hist = list(gpu_hist) if cpu_hist or gpu_hist else [gpu_util]
        if max(g_hist) == 0 and max(c_hist) > 0:
            g_hist = c_hist
            g_lbl, g_pk = 'CPU', max(c_hist)
        else:
            g_lbl, g_pk = 'GPU', max(g_hist)
        canvas.blit_text(86, 1, g_lbl)
        p_s = f"^{g_pk:d}%"
        canvas.blit_text(154 - (len(p_s) * 6 - 1), 1, p_s)
        gx0, gy1, gw, gh = 86, 29, 68, 18
        canvas.draw_dots(gx0, gx0 + gw, gy1 + 1, step=2)
        pts = g_hist[-34:]
        top_ref = float(max(20, max(pts)))
        for xi in range(gw):
            idx_p = min(len(pts) - 1, int(xi * len(pts) / gw))
            val = pts[idx_p]
            bh = int(round(gh * max(0.0, min(top_ref, float(val))) / top_ref))
            if val > 0 and bh < 1:
                bh = 1
            for yy in range(gy1 - bh + 1, gy1 + 1):
                if yy == gy1 - bh + 1 or (xi % 2 == 0):
                    canvas.set_pixel(gx0 + xi, yy, on=True)

    elif style == 'esports_core':
        canvas.draw_accent_tag(2, 0, 'GPU')
        g_t_e = f"{gpu_temp:d}°C" if gpu_temp > 0 else "--°C"
        canvas.blit_text(77 - (len(g_t_e) * 6 - 1), 0, g_t_e)
        gx_n = 6 if gpu_util >= 100 else 10
        nx_e = canvas.draw_bitmap_num(gx_n, 9, f"{gpu_util:d}", _ESPORTS_DIGITS, gap=2)
        canvas.blit_text(nx_e + 1, 15, '%')
        canvas.draw_hline(2, 75, 29)
        if gpu_util > 0:
            canvas.fill_rect(2, 27, 2 + max(1, int(round(73 * gpu_util / 100.0))), 30, on=True)

        canvas.draw_vline(79, 1, 30)
        canvas.fill_rect(78, 14, 80, 16, on=True)

        c_hist = list(cpu_hist) if cpu_hist else [cpu]
        c_pk = max(c_hist)
        canvas.draw_accent_tag(84, 0, 'CPU')
        pk_s = f"^{c_pk:d}%"
        canvas.blit_text(158 - (len(pk_s) * 6 - 1), 0, pk_s)
        cx_n = 88 if cpu >= 100 else 92
        nx_ec = canvas.draw_bitmap_num(cx_n, 9, f"{cpu:d}", _ESPORTS_DIGITS, gap=2)
        canvas.blit_text(nx_ec + 1, 15, '%')
        canvas.blit_text(83, 25, f"RAM{ram:3d}%")
        canvas.blit_text(130, 25, now.strftime('%H:%M'))

    elif style == 'hud':
        canvas.blit_text(1, 0, now.strftime('%H:%M:%S'))
        canvas.draw_vline(51, 0, 6)
        canvas.blit_text(55, 0, f"{day_s} {now.strftime('%d/%m')}")
        canvas.draw_vline(111, 0, 6)
        t_txt = f"GPU {gpu_temp:d}°"
        canvas.blit_text(159 - (len(t_txt) * 6 - 1), 0, t_txt)
        canvas.draw_dots(0, 159, 8, step=2)
        c_hist = list(cpu_hist) if cpu_hist else [cpu]
        pk = max(c_hist)
        canvas.blit_text(1, 10, f"CPU{cpu:3d}%")
        p_txt = f"^{pk:d}%" if pk < 100 else "^100"
        canvas.blit_text(78 - (len(p_txt) * 6 - 1), 10, p_txt)
        canvas.draw_graph(1, 18, 77, 14, c_hist, auto_scale=True)
        canvas.draw_vline(80, 9, 31)
        canvas.blit_text(83, 10, f"GPU{gpu_util:3d}%")
        canvas.draw_seg_bar(127, 10, 32, 7, gpu_util, seg_w=4, gap=1)
        canvas.blit_text(83, 24, f"RAM{ram:3d}%")
        canvas.draw_seg_bar(127, 24, 32, 7, ram, seg_w=4, gap=1)

    elif style == 'cockpit':
        canvas.blit_text(1, 1, 'CPU')
        canvas.blit_text(23, 1, f"{cpu:>3d}%")
        canvas.draw_seg_bar(1, 9, 46, 6, cpu, seg_w=4, gap=1)
        canvas.blit_text(1, 17, 'RAM')
        canvas.blit_text(23, 17, f"{ram:>3d}%")
        canvas.draw_seg_bar(1, 25, 46, 6, ram, seg_w=4, gap=1)

        canvas.draw_vline(49, 1, 31)
        canvas.draw_big_hhmm(53, now.strftime('%H:%M'))
        canvas.draw_hline(52, 107, 21)
        canvas.blit_text(53, 24, f"{day_s} {now.strftime('%d/%m')}")
        canvas.draw_vline(110, 1, 31)

        canvas.blit_text(113, 1, 'GPU')
        canvas.blit_text(135, 1, f"{gpu_temp:>3d}°")
        gpu_temp_pct = max(0, min(100, int(round(gpu_temp * 100.0 / 90.0))))
        canvas.draw_seg_bar(113, 9, 46, 6, gpu_temp_pct, seg_w=4, gap=1)
        canvas.blit_text(113, 17, 'GPU')
        canvas.blit_text(135, 17, f"{gpu_util:>3d}%")
        canvas.draw_seg_bar(113, 25, 46, 6, gpu_util, seg_w=4, gap=1)

    elif style == 'minimal':
        cx = canvas.draw_big_hhmm(2, now.strftime('%H:%M'))
        canvas.blit_text(cx + 2, 13, now.strftime('%S'))
        canvas.draw_hline(2, 74, 21)
        canvas.blit_text(2, 24, f"{day_s} {now.strftime('%d/%m/%y')}")
        canvas.draw_vline(78, 1, 30)
        canvas.fill_rect(77, 1, 79, 1, on=True)
        canvas.fill_rect(77, 30, 79, 30, on=True)

        canvas.fill_rect(82, 3, 83, 6, on=True)
        canvas.blit_text(87, 1, 'CPU')
        canvas.draw_dots(107, 131, 7, step=4)
        canvas.blit_text(135, 1, f"{cpu:>3d}%")

        canvas.fill_rect(82, 14, 83, 17, on=True)
        canvas.blit_text(87, 12, 'GPU')
        canvas.draw_dots(107, 131, 18, step=4)
        canvas.blit_text(135, 12, f"{gpu_util:>3d}%" if show_gpu_util else f"{gpu_temp:>3d}°")

        canvas.fill_rect(82, 26, 83, 29, on=True)
        canvas.blit_text(87, 24, 'RAM')
        canvas.draw_dots(107, 126, 30, step=4)
        canvas.blit_text(129, 24, f"{ram_gb:4.1f}G")

    elif style == 'telemetry':
        canvas.blit_text_inv(2, 1, 'CPU', pad_x=1, pad_y=1)
        canvas.blit_text(22, 1, f"{cpu:3d}%")
        canvas.draw_seg_bar(48, 1, 69, 7, cpu, seg_w=4, gap=1, ticks=True)

        canvas.blit_text_inv(2, 12, 'GPU', pad_x=1, pad_y=1)
        canvas.blit_text(22, 12, f"{gpu_temp:3d}°")
        gpu_temp_pct = max(0, min(100, int(round(gpu_temp * 100.0 / 90.0))))
        canvas.draw_seg_bar(48, 12, 69, 7, gpu_temp_pct, seg_w=4, gap=1, ticks=True)

        canvas.blit_text_inv(2, 24, 'RAM', pad_x=1, pad_y=1)
        canvas.blit_text(22, 24, f"{ram:3d}%")
        canvas.draw_seg_bar(48, 24, 69, 7, ram, seg_w=4, gap=1, ticks=True)

        canvas.draw_vline(120, 1, 30)
        canvas.blit_text_inv(124, 1, now.strftime('%H:%M'), pad_x=1, pad_y=1)
        canvas.draw_dots(123, 158, 12, step=2)
        canvas.blit_text(123, 16, f"G:{gpu_util:>2d}%" if gpu_util < 100 else "G100%")
        canvas.blit_text(123, 24, f"{ram_gb:4.1f}G")

    elif style == 'graphs':
        canvas.blit_text(0, 0, now.strftime('%H:%M'))
        canvas.draw_vline(30, 0, 6)
        canvas.blit_text(32, 0, f"CPU{cpu:d}%")
        canvas.draw_vline(74, 0, 6)
        canvas.blit_text(76, 0, f"GPU{gpu_temp:d}°")
        canvas.draw_vline(112, 0, 6)
        canvas.blit_text(114, 0, f"RAM{ram:d}%")
        canvas.draw_hline(0, 159, 8)
        canvas.blit_text(2, 10, 'CPU')
        c_pct_s = f"{cpu:d}%"
        canvas.blit_text(77 - (len(c_pct_s) * 6 - 1), 10, c_pct_s)
        canvas.draw_graph(1, 18, 77, 14, cpu_hist or [cpu], label=None, auto_scale=True)
        canvas.blit_text(83, 10, 'GPU')
        g_pct_s = f"{gpu_util:d}%"
        canvas.blit_text(158 - (len(g_pct_s) * 6 - 1), 10, g_pct_s)
        canvas.draw_graph(82, 18, 77, 14, gpu_hist or [gpu_util], label=None, auto_scale=True)

    elif style == 'net':
        canvas.blit_text_inv(2, 1, 'RED', pad_x=1, pad_y=1)
        canvas.blit_text(23, 1, now.strftime('%H:%M'))
        canvas.draw_vline(54, 0, 8)
        c_s = f"C{cpu:d}%"
        g_s = f"G{gpu_util:d}%" if show_gpu_util else f"G{gpu_temp:d}°"
        r_s = f"R{ram:d}%"
        top_stats = f"{c_s} {g_s} {r_s}"
        canvas.blit_text(max(57, 159 - (len(top_stats) * 6 - 1)), 1, top_stats)
        canvas.draw_hline(0, 159, 10)
        canvas.blit_text(2, 12, f"↓{_fmt_speed(rx_kbps)}/s")
        canvas.blit_text(2, 24, f"↑{_fmt_speed(tx_kbps)}/s")
        canvas.draw_vline(52, 11, 31)
        canvas.draw_graph(55, 12, 104, 20, net_hist or [0], label=None, auto_scale=True)

    elif style == 'big_clock':
        t_hm = now.strftime('%H:%M')
        cx_big = canvas.draw_big_hhmm(41, t_hm)
        # Keep seconds strictly inside Band 2 (y=16..22) so 1-second ticks update atomically in 1 band.
        canvas.blit_text(cx_big + 3, 16, now.strftime('%S'))
        # Subtle side framing ticks so the wide desktop clock feels balanced.
        canvas.draw_dots(4, 28, 10, step=4)
        canvas.draw_dots(131, 155, 10, step=4)
        canvas.draw_hline(0, 159, 23)
        canvas.blit_text(1, 25, f"{day_s} {now.strftime('%d/%m')}")
        canvas.draw_vline(55, 24, 31)
        c_b = f"C{cpu:d}%"
        canvas.blit_text(58 if len(c_b) >= 5 else 61, 25, c_b)
        canvas.draw_vline(89, 24, 31)
        g_b = f"G{gpu_util:d}%" if show_gpu_util else f"G{gpu_temp:d}°"
        canvas.blit_text(92 if len(g_b) >= 5 else 95, 25, g_b)
        canvas.draw_vline(123, 24, 31)
        r_b = f"R{ram:d}%"
        canvas.blit_text(126 if len(r_b) >= 5 else 129, 25, r_b)

    else:  # 'classic' - favorito, alineado por banda para evitar cortes al cambiar dígitos
        cx = canvas.draw_big_hhmm(2, now.strftime('%H:%M'))
        canvas.blit_text(cx + 1, 16, now.strftime('%S'))
        canvas.blit_text(1, 24, day_s)
        canvas.blit_text(22, 24, now.strftime('%d/%m/%y'))

        canvas.draw_vline(73, 1, 30)

        canvas.blit_text(76, 1, f"CPU{cpu:3d}%")
        canvas.draw_bar(120, 1, 39, 7, cpu)

        if show_gpu_util:
            canvas.blit_text(76, 12, f"GPU{gpu_util:3d}%")
            canvas.draw_bar(120, 12, 39, 7, gpu_util)
        else:
            canvas.blit_text(76, 12, f"GPU{gpu_temp:3d}°")
            canvas.draw_bar(120, 12, 39, 7, max(0, min(100, gpu_temp)))

        canvas.blit_text(76, 24, f"RAM{ram:3d}%")
        canvas.draw_bar(120, 24, 39, 7, ram)

    return canvas.bands


# --- Win32 / HID / Shell / NVML bindings ---
hid_dll = ctypes.WinDLL('hid', use_last_error=True)
setupapi = ctypes.WinDLL('setupapi', use_last_error=True)
kernel32 = ctypes.WinDLL('kernel32', use_last_error=True)
user32 = ctypes.WinDLL('user32', use_last_error=True)
shell32 = ctypes.WinDLL('shell32', use_last_error=True)
gdi32 = ctypes.WinDLL('gdi32', use_last_error=True)
iphlpapi = ctypes.WinDLL('iphlpapi', use_last_error=True)


class GUID(ctypes.Structure):
    _fields_ = [
        ('Data1', wintypes.DWORD), ('Data2', wintypes.WORD),
        ('Data3', wintypes.WORD), ('Data4', wintypes.BYTE * 8),
    ]


class SP_DEVICE_INTERFACE_DATA(ctypes.Structure):
    _fields_ = [
        ('cbSize', wintypes.DWORD), ('InterfaceClassGuid', GUID),
        ('Flags', wintypes.DWORD), ('Reserved', ctypes.POINTER(ctypes.c_ulong)),
    ]


class HIDD_ATTRIBUTES(ctypes.Structure):
    _fields_ = [
        ('Size', wintypes.ULONG), ('VendorID', wintypes.USHORT),
        ('ProductID', wintypes.USHORT), ('VersionNumber', wintypes.USHORT),
    ]


class HIDP_CAPS(ctypes.Structure):
    _fields_ = [
        ('Usage', wintypes.USHORT), ('UsagePage', wintypes.USHORT),
        ('InputReportByteLength', wintypes.USHORT),
        ('OutputReportByteLength', wintypes.USHORT),
        ('FeatureReportByteLength', wintypes.USHORT),
        ('Reserved', wintypes.USHORT * 17),
        ('NumberLinkCollectionNodes', wintypes.USHORT),
        ('NumberInputButtonCaps', wintypes.USHORT),
        ('NumberInputValueCaps', wintypes.USHORT),
        ('NumberInputDataIndices', wintypes.USHORT),
        ('NumberOutputButtonCaps', wintypes.USHORT),
        ('NumberOutputValueCaps', wintypes.USHORT),
        ('NumberOutputDataIndices', wintypes.USHORT),
        ('NumberFeatureButtonCaps', wintypes.USHORT),
        ('NumberFeatureValueCaps', wintypes.USHORT),
        ('NumberFeatureDataIndices', wintypes.USHORT),
    ]


class FILETIME(ctypes.Structure):
    _fields_ = [('dwLowDateTime', wintypes.DWORD), ('dwHighDateTime', wintypes.DWORD)]


class MEMORYSTATUSEX(ctypes.Structure):
    _fields_ = [
        ('dwLength', wintypes.DWORD), ('dwMemoryLoad', wintypes.DWORD),
        ('ullTotalPhys', ctypes.c_uint64), ('ullAvailPhys', ctypes.c_uint64),
        ('ullTotalPageFile', ctypes.c_uint64), ('ullAvailPageFile', ctypes.c_uint64),
        ('ullTotalVirtual', ctypes.c_uint64), ('ullAvailVirtual', ctypes.c_uint64),
        ('ullAvailExtendedVirtual', ctypes.c_uint64),
    ]


class NVML_UTIL(ctypes.Structure):
    _fields_ = [('gpu', ctypes.c_uint), ('memory', ctypes.c_uint)]


class NVML_VALUE_UNION(ctypes.Union):
    _fields_ = [
        ('dVal', ctypes.c_double),
        ('uiVal', ctypes.c_uint),
        ('ulVal', ctypes.c_ulong),
        ('ullVal', ctypes.c_ulonglong),
        ('sllVal', ctypes.c_longlong),
    ]


class NVML_SAMPLE(ctypes.Structure):
    _fields_ = [('timeStamp', ctypes.c_ulonglong), ('sampleValue', NVML_VALUE_UNION)]


class PDH_FMT_COUNTERVALUE(ctypes.Union):
    _fields_ = [
        ('longValue', ctypes.c_long),
        ('doubleValue', ctypes.c_double),
        ('largeValue', ctypes.c_longlong),
        ('AnsiStringValue', ctypes.c_char_p),
        ('WideStringValue', ctypes.c_wchar_p),
    ]


class PDH_FMT_COUNTERVALUE_ITEM_W(ctypes.Structure):
    _fields_ = [
        ('szName', wintypes.LPWSTR),
        ('CStatus', wintypes.DWORD),
        ('FmtValue', PDH_FMT_COUNTERVALUE),
    ]


class D3DKMT_LUID(ctypes.Structure):
    _fields_ = [('LowPart', wintypes.DWORD), ('HighPart', ctypes.c_long)]


class D3DKMT_ADAPTERINFO(ctypes.Structure):
    _fields_ = [
        ('hAdapter', wintypes.UINT),
        ('AdapterLuid', D3DKMT_LUID),
        ('NumOfSources', wintypes.UINT),
        ('bPresentMoveRegionsPreferred', wintypes.BOOL),
    ]


class D3DKMT_ENUMADAPTERS2(ctypes.Structure):
    _fields_ = [
        ('NumAdapters', wintypes.UINT),
        ('pAdapters', ctypes.POINTER(D3DKMT_ADAPTERINFO)),
    ]


class D3DKMT_QUERYADAPTERINFO(ctypes.Structure):
    _fields_ = [
        ('hAdapter', wintypes.UINT),
        ('Type', ctypes.c_uint),
        ('pPrivateDriverData', ctypes.c_void_p),
        ('PrivateDriverDataSize', wintypes.UINT),
    ]


class D3DKMT_ADAPTER_PERFDATA(ctypes.Structure):
    _fields_ = [
        ('PhysicalAdapterIndex', wintypes.UINT),
        ('MemoryFrequency', ctypes.c_uint64),
        ('MemoryFrequencyMax', ctypes.c_uint64),
        ('MaxMemoryBandwidth', ctypes.c_uint64),
        ('MemoryBandwidth', ctypes.c_uint64),
        ('PCIEBandwidth', ctypes.c_uint64),
        ('FanRPM', wintypes.UINT),
        ('Power', wintypes.UINT),
        ('Temperature', wintypes.UINT),
        ('PowerStateOverride', ctypes.c_ubyte),
    ]


class D3DKMT_CLOSEADAPTER(ctypes.Structure):
    _fields_ = [('hAdapter', wintypes.UINT)]


class ADLTemperature(ctypes.Structure):
    _fields_ = [('iSize', ctypes.c_int), ('iTemperature', ctypes.c_int)]


class PAINTSTRUCT(ctypes.Structure):
    _fields_ = [
        ('hdc', wintypes.HDC),
        ('fErase', wintypes.BOOL),
        ('rcPaint', wintypes.RECT),
        ('fRestore', wintypes.BOOL),
        ('fIncUpdate', wintypes.BOOL),
        ('rgbReserved', ctypes.c_ubyte * 32),
    ]


class BITMAPINFOHEADER(ctypes.Structure):
    _fields_ = [
        ('biSize', wintypes.DWORD),
        ('biWidth', ctypes.c_long),
        ('biHeight', ctypes.c_long),
        ('biPlanes', wintypes.WORD),
        ('biBitCount', wintypes.WORD),
        ('biCompression', wintypes.DWORD),
        ('biSizeImage', wintypes.DWORD),
        ('biXPelsPerMeter', ctypes.c_long),
        ('biYPelsPerMeter', ctypes.c_long),
        ('biClrUsed', wintypes.DWORD),
        ('biClrImportant', wintypes.DWORD),
    ]


class MONITORINFO(ctypes.Structure):
    _fields_ = [
        ('cbSize', wintypes.DWORD),
        ('rcMonitor', wintypes.RECT),
        ('rcWork', wintypes.RECT),
        ('dwFlags', wintypes.DWORD),
    ]


class MIB_IF_ROW2(ctypes.Structure):
    _fields_ = [
        ('InterfaceLuid', ctypes.c_uint64),
        ('InterfaceIndex', wintypes.ULONG),
        ('InterfaceGuid', GUID),
        ('Alias', wintypes.WCHAR * 257),
        ('Description', wintypes.WCHAR * 257),
        ('PhysicalAddressLength', wintypes.ULONG),
        ('PhysicalAddress', ctypes.c_ubyte * 32),
        ('PermanentPhysicalAddress', ctypes.c_ubyte * 32),
        ('Mtu', wintypes.ULONG),
        ('Type', wintypes.ULONG),
        ('TunnelType', ctypes.c_int),
        ('MediaType', ctypes.c_int),
        ('PhysicalMediumType', ctypes.c_int),
        ('AccessType', ctypes.c_int),
        ('DirectionType', ctypes.c_int),
        ('InterfaceAndOperStatusFlags', ctypes.c_ubyte),
        ('_pad1', ctypes.c_ubyte * 3),
        ('OperStatus', ctypes.c_int),
        ('AdminStatus', ctypes.c_int),
        ('MediaConnectState', ctypes.c_int),
        ('NetworkGuid', GUID),
        ('ConnectionType', ctypes.c_int),
        ('TransmitLinkSpeed', ctypes.c_uint64),
        ('ReceiveLinkSpeed', ctypes.c_uint64),
        ('InOctets', ctypes.c_uint64),
        ('InUcastPkts', ctypes.c_uint64),
        ('InNUcastPkts', ctypes.c_uint64),
        ('InDiscards', ctypes.c_uint64),
        ('InErrors', ctypes.c_uint64),
        ('InUnknownProtos', ctypes.c_uint64),
        ('InUcastOctets', ctypes.c_uint64),
        ('InMulticastOctets', ctypes.c_uint64),
        ('InBroadcastOctets', ctypes.c_uint64),
        ('OutOctets', ctypes.c_uint64),
        ('OutUcastPkts', ctypes.c_uint64),
        ('OutNUcastPkts', ctypes.c_uint64),
        ('OutDiscards', ctypes.c_uint64),
        ('OutErrors', ctypes.c_uint64),
        ('OutQLen', ctypes.c_uint64),
        ('OutUcastOctets', ctypes.c_uint64),
        ('OutMulticastOctets', ctypes.c_uint64),
        ('OutBroadcastOctets', ctypes.c_uint64),
    ]


EnumChildProc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)


WNDPROC = ctypes.WINFUNCTYPE(ctypes.c_longlong, wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM)


class WNDCLASSEXW(ctypes.Structure):
    _fields_ = [
        ('cbSize', wintypes.UINT), ('style', wintypes.UINT), ('lpfnWndProc', WNDPROC),
        ('cbClsExtra', ctypes.c_int), ('cbWndExtra', ctypes.c_int), ('hInstance', wintypes.HINSTANCE),
        ('hIcon', wintypes.HICON), ('hCursor', wintypes.HANDLE), ('hbrBackground', wintypes.HBRUSH),
        ('lpszMenuName', wintypes.LPCWSTR), ('lpszClassName', wintypes.LPCWSTR), ('hIconSm', wintypes.HICON),
    ]


class NOTIFYICONDATAW(ctypes.Structure):
    _fields_ = [
        ('cbSize', wintypes.DWORD),
        ('hWnd', wintypes.HWND),
        ('uID', wintypes.UINT),
        ('uFlags', wintypes.UINT),
        ('uCallbackMessage', wintypes.UINT),
        ('hIcon', wintypes.HICON),
        ('szTip', wintypes.WCHAR * 128),
        ('dwState', wintypes.DWORD),
        ('dwStateMask', wintypes.DWORD),
        ('szInfo', wintypes.WCHAR * 256),
        ('uVersion', wintypes.UINT),
        ('szInfoTitle', wintypes.WCHAR * 64),
        ('dwInfoFlags', wintypes.DWORD),
        ('guidItem', GUID),
        ('hBalloonIcon', wintypes.HICON),
    ]


class OVERLAPPED(ctypes.Structure):
    _fields_ = [
        ('Internal', ctypes.c_void_p),
        ('InternalHigh', ctypes.c_void_p),
        ('Offset', wintypes.DWORD),
        ('OffsetHigh', wintypes.DWORD),
        ('hEvent', wintypes.HANDLE),
    ]


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [
        ('dx', wintypes.LONG),
        ('dy', wintypes.LONG),
        ('mouseData', wintypes.DWORD),
        ('dwFlags', wintypes.DWORD),
        ('time', wintypes.DWORD),
        ('dwExtraInfo', ctypes.c_size_t),
    ]


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [
        ('wVk', wintypes.WORD),
        ('wScan', wintypes.WORD),
        ('dwFlags', wintypes.DWORD),
        ('time', wintypes.DWORD),
        ('dwExtraInfo', ctypes.c_size_t),
    ]


class _INPUT_UNION(ctypes.Union):
    _fields_ = [('mi', MOUSEINPUT), ('ki', KEYBDINPUT)]


class INPUT(ctypes.Structure):
    _fields_ = [('type', wintypes.DWORD), ('u', _INPUT_UNION)]


setupapi.SetupDiGetClassDevsW.restype = ctypes.c_void_p
setupapi.SetupDiGetClassDevsW.argtypes = [ctypes.POINTER(GUID), wintypes.LPCWSTR, wintypes.HWND, wintypes.DWORD]
setupapi.SetupDiEnumDeviceInterfaces.restype = wintypes.BOOL
setupapi.SetupDiEnumDeviceInterfaces.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.POINTER(GUID), wintypes.DWORD, ctypes.POINTER(SP_DEVICE_INTERFACE_DATA)]
setupapi.SetupDiGetDeviceInterfaceDetailW.restype = wintypes.BOOL
setupapi.SetupDiGetDeviceInterfaceDetailW.argtypes = [ctypes.c_void_p, ctypes.POINTER(SP_DEVICE_INTERFACE_DATA), ctypes.c_void_p, wintypes.DWORD, ctypes.POINTER(wintypes.DWORD), ctypes.c_void_p]
setupapi.SetupDiDestroyDeviceInfoList.argtypes = [ctypes.c_void_p]

kernel32.CreateFileW.restype = wintypes.HANDLE
kernel32.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p, wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE]
kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
kernel32.GetSystemTimes.restype = wintypes.BOOL
kernel32.GetSystemTimes.argtypes = [ctypes.POINTER(FILETIME), ctypes.POINTER(FILETIME), ctypes.POINTER(FILETIME)]
kernel32.GlobalMemoryStatusEx.restype = wintypes.BOOL
kernel32.GlobalMemoryStatusEx.argtypes = [ctypes.POINTER(MEMORYSTATUSEX)]
kernel32.CreateMutexW.restype = wintypes.HANDLE
kernel32.CreateMutexW.argtypes = [ctypes.c_void_p, wintypes.BOOL, wintypes.LPCWSTR]
kernel32.CreateEventW.restype = wintypes.HANDLE
kernel32.CreateEventW.argtypes = [ctypes.c_void_p, wintypes.BOOL, wintypes.BOOL, wintypes.LPCWSTR]
kernel32.OpenEventW.restype = wintypes.HANDLE
kernel32.OpenEventW.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.LPCWSTR]
kernel32.SetEvent.restype = wintypes.BOOL
kernel32.SetEvent.argtypes = [wintypes.HANDLE]
kernel32.WaitForSingleObject.restype = wintypes.DWORD
kernel32.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
kernel32.ResetEvent.restype = wintypes.BOOL
kernel32.ResetEvent.argtypes = [wintypes.HANDLE]
kernel32.ReadFile.restype = wintypes.BOOL
kernel32.ReadFile.argtypes = [wintypes.HANDLE, ctypes.c_void_p, wintypes.DWORD, ctypes.POINTER(wintypes.DWORD), ctypes.POINTER(OVERLAPPED)]
kernel32.GetOverlappedResult.restype = wintypes.BOOL
kernel32.GetOverlappedResult.argtypes = [wintypes.HANDLE, ctypes.POINTER(OVERLAPPED), ctypes.POINTER(wintypes.DWORD), wintypes.BOOL]
kernel32.CancelIo.restype = wintypes.BOOL
kernel32.CancelIo.argtypes = [wintypes.HANDLE]
kernel32.GetModuleHandleW.restype = wintypes.HMODULE
kernel32.GetModuleHandleW.argtypes = [wintypes.LPCWSTR]

hid_dll.HidD_GetHidGuid.argtypes = [ctypes.POINTER(GUID)]
hid_dll.HidD_GetAttributes.restype = wintypes.BOOL
hid_dll.HidD_GetAttributes.argtypes = [wintypes.HANDLE, ctypes.POINTER(HIDD_ATTRIBUTES)]
hid_dll.HidD_GetPreparsedData.restype = wintypes.BOOL
hid_dll.HidD_GetPreparsedData.argtypes = [wintypes.HANDLE, ctypes.POINTER(ctypes.c_void_p)]
hid_dll.HidD_FreePreparsedData.restype = wintypes.BOOL
hid_dll.HidD_FreePreparsedData.argtypes = [ctypes.c_void_p]
hid_dll.HidP_GetCaps.restype = ctypes.c_long
hid_dll.HidP_GetCaps.argtypes = [ctypes.c_void_p, ctypes.POINTER(HIDP_CAPS)]
hid_dll.HidD_SetFeature.restype = wintypes.BOOL
hid_dll.HidD_SetFeature.argtypes = [wintypes.HANDLE, ctypes.c_void_p, wintypes.ULONG]

user32.DefWindowProcW.restype = ctypes.c_longlong
user32.DefWindowProcW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user32.RegisterClassExW.restype = wintypes.ATOM
user32.RegisterClassExW.argtypes = [ctypes.POINTER(WNDCLASSEXW)]
user32.CreateWindowExW.restype = wintypes.HWND
user32.CreateWindowExW.argtypes = [wintypes.DWORD, wintypes.LPCWSTR, wintypes.LPCWSTR, wintypes.DWORD, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wintypes.HWND, wintypes.HMENU, wintypes.HINSTANCE, ctypes.c_void_p]
user32.DestroyWindow.restype = wintypes.BOOL
user32.DestroyWindow.argtypes = [wintypes.HWND]
user32.PeekMessageW.restype = wintypes.BOOL
user32.PeekMessageW.argtypes = [ctypes.POINTER(wintypes.MSG), wintypes.HWND, wintypes.UINT, wintypes.UINT, wintypes.UINT]
user32.TranslateMessage.argtypes = [ctypes.POINTER(wintypes.MSG)]
user32.DispatchMessageW.argtypes = [ctypes.POINTER(wintypes.MSG)]
user32.PostMessageW.restype = wintypes.BOOL
user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user32.LoadImageW.restype = wintypes.HANDLE
user32.LoadImageW.argtypes = [wintypes.HINSTANCE, wintypes.LPCWSTR, wintypes.UINT, ctypes.c_int, ctypes.c_int, wintypes.UINT]
user32.GetSystemMetrics.restype = ctypes.c_int
user32.GetSystemMetrics.argtypes = [ctypes.c_int]
user32.SetProcessDPIAware.restype = wintypes.BOOL
user32.SetProcessDPIAware.argtypes = []
user32.PrivateExtractIconsW.restype = wintypes.UINT
user32.PrivateExtractIconsW.argtypes = [wintypes.LPCWSTR, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.POINTER(wintypes.HICON), ctypes.POINTER(wintypes.UINT), wintypes.UINT, wintypes.UINT]
user32.FindWindowW.restype = wintypes.HWND
user32.FindWindowW.argtypes = [wintypes.LPCWSTR, wintypes.LPCWSTR]
user32.DestroyIcon.restype = wintypes.BOOL
user32.DestroyIcon.argtypes = [wintypes.HICON]
user32.IsWindowVisible.restype = wintypes.BOOL
user32.IsWindowVisible.argtypes = [wintypes.HWND]
user32.IsIconic.restype = wintypes.BOOL
user32.IsIconic.argtypes = [wintypes.HWND]
user32.GetClientRect.restype = wintypes.BOOL
user32.GetClientRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
user32.GetWindowRect.restype = wintypes.BOOL
user32.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
user32.ClientToScreen.restype = wintypes.BOOL
user32.ClientToScreen.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.POINT)]
user32.GetWindow.restype = wintypes.HWND
user32.GetWindow.argtypes = [wintypes.HWND, wintypes.UINT]
user32.SetWindowPos.restype = wintypes.BOOL
user32.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wintypes.UINT]
user32.ShowWindow.restype = wintypes.BOOL
user32.ShowWindow.argtypes = [wintypes.HWND, ctypes.c_int]
user32.EnumChildWindows.restype = wintypes.BOOL
user32.EnumChildWindows.argtypes = [wintypes.HWND, EnumChildProc, wintypes.LPARAM]
user32.GetWindowThreadProcessId.restype = wintypes.DWORD
user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
user32.BeginPaint.restype = wintypes.HDC
user32.BeginPaint.argtypes = [wintypes.HWND, ctypes.POINTER(PAINTSTRUCT)]
user32.EndPaint.restype = wintypes.BOOL
user32.EndPaint.argtypes = [wintypes.HWND, ctypes.POINTER(PAINTSTRUCT)]
user32.InvalidateRect.restype = wintypes.BOOL
user32.InvalidateRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT), wintypes.BOOL]
kernel32.OpenProcess.restype = wintypes.HANDLE
kernel32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
kernel32.ReadProcessMemory.restype = wintypes.BOOL
kernel32.ReadProcessMemory.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t)]
kernel32.QueryFullProcessImageNameW.restype = wintypes.BOOL
kernel32.QueryFullProcessImageNameW.argtypes = [wintypes.HANDLE, wintypes.DWORD, wintypes.LPWSTR, ctypes.POINTER(wintypes.DWORD)]
user32.GetForegroundWindow.restype = wintypes.HWND
user32.GetForegroundWindow.argtypes = []
user32.GetClassNameW.restype = ctypes.c_int
user32.GetClassNameW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
user32.MonitorFromWindow.restype = wintypes.HMONITOR
user32.SendInput.restype = wintypes.UINT
user32.SendInput.argtypes = [wintypes.UINT, ctypes.POINTER(INPUT), ctypes.c_int]
user32.MapVirtualKeyW.restype = wintypes.UINT
user32.MapVirtualKeyW.argtypes = [wintypes.UINT, wintypes.UINT]
user32.MonitorFromWindow.argtypes = [wintypes.HWND, wintypes.DWORD]
user32.GetMonitorInfoW.restype = wintypes.BOOL
user32.GetMonitorInfoW.argtypes = [wintypes.HMONITOR, ctypes.POINTER(MONITORINFO)]
iphlpapi.GetIfTable2.restype = ctypes.c_long
iphlpapi.GetIfTable2.argtypes = [ctypes.POINTER(ctypes.c_void_p)]
iphlpapi.FreeMibTable.restype = None
iphlpapi.FreeMibTable.argtypes = [ctypes.c_void_p]
gdi32.SetStretchBltMode.restype = ctypes.c_int
gdi32.SetStretchBltMode.argtypes = [wintypes.HDC, ctypes.c_int]
gdi32.SetBrushOrgEx.restype = wintypes.BOOL
gdi32.SetBrushOrgEx.argtypes = [wintypes.HDC, ctypes.c_int, ctypes.c_int, ctypes.POINTER(wintypes.POINT)]
gdi32.StretchDIBits.restype = ctypes.c_int
gdi32.StretchDIBits.argtypes = [wintypes.HDC, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p, wintypes.UINT, wintypes.DWORD]
user32.DestroyIcon.argtypes = [wintypes.HICON]
user32.CreatePopupMenu.restype = wintypes.HMENU
user32.DestroyMenu.restype = wintypes.BOOL
user32.DestroyMenu.argtypes = [wintypes.HMENU]
user32.AppendMenuW.restype = wintypes.BOOL
user32.AppendMenuW.argtypes = [wintypes.HMENU, wintypes.UINT, wintypes.WPARAM, wintypes.LPCWSTR]
user32.GetCursorPos.restype = wintypes.BOOL
user32.GetCursorPos.argtypes = [ctypes.POINTER(wintypes.POINT)]
user32.SetForegroundWindow.restype = wintypes.BOOL
user32.SetForegroundWindow.argtypes = [wintypes.HWND]
user32.TrackPopupMenu.restype = wintypes.BOOL
user32.TrackPopupMenu.argtypes = [wintypes.HMENU, wintypes.UINT, ctypes.c_int, ctypes.c_int, ctypes.c_int, wintypes.HWND, ctypes.c_void_p]

shell32.Shell_NotifyIconW.restype = wintypes.BOOL
shell32.Shell_NotifyIconW.argtypes = [wintypes.DWORD, ctypes.POINTER(NOTIFYICONDATAW)]
shell32.ShellExecuteW.restype = wintypes.HINSTANCE
shell32.ShellExecuteW.argtypes = [wintypes.HWND, wintypes.LPCWSTR, wintypes.LPCWSTR, wintypes.LPCWSTR, wintypes.LPCWSTR, ctypes.c_int]


class GpuReader:
    """Reads GPU usage (%) and temperature (C) across NVIDIA (NVML), WDDM (PDH + D3DKMT), and AMD (ADL)."""

    def __init__(self):
        self.nvml = None
        self.dev = ctypes.c_void_p()
        self.ok = False
        self._last_sample_ts = 0
        self._samples_buf = (NVML_SAMPLE * 64)()
        self._stype = ctypes.c_int()
        self._scnt = ctypes.c_uint(64)
        self._has_samples = False

        self._pdh = None
        self._pdh_q = ctypes.c_void_p()
        self._pdh_c = ctypes.c_void_p()
        self._pdh_q_next = ctypes.c_void_p()
        self._pdh_c_next = ctypes.c_void_p()
        self._pdh_refresh_ts = time.time()
        self._pdh_buf = None
        self._pdh_buf_sz = 0
        self._hw_luids = set()

        self._d3d_ok = hasattr(gdi32, 'D3DKMTEnumAdapters2') and hasattr(gdi32, 'D3DKMTQueryAdapterInfo')
        self._adl = None
        self._adl_ctx = ctypes.c_void_p()
        self._adl_alloc_cb = None
        self._adl_checked = False
        self._adl_n = 0

        self._init_nvml()
        self._refresh_hw_luids()
        self._init_pdh()

    def _init_nvml(self):
        for path in (
            r'C:\Windows\System32\nvml.dll',
            r'C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll',
            'nvml.dll',
        ):
            try:
                nvml = ctypes.WinDLL(path)
                if nvml.nvmlInit_v2() == 0:
                    if nvml.nvmlDeviceGetHandleByIndex_v2(0, ctypes.byref(self.dev)) == 0:
                        self.nvml = nvml
                        self.ok = True
                        self._has_samples = hasattr(nvml, 'nvmlDeviceGetSamples')
                        return
                    nvml.nvmlShutdown()
            except Exception:
                pass

    def _refresh_hw_luids(self):
        if not self._d3d_ok:
            return
        try:
            ea = D3DKMT_ENUMADAPTERS2(0, None)
            if gdi32.D3DKMTEnumAdapters2(ctypes.byref(ea)) != 0 or ea.NumAdapters <= 0:
                return
            arr = (D3DKMT_ADAPTERINFO * ea.NumAdapters)()
            ea.pAdapters = arr
            if gdi32.D3DKMTEnumAdapters2(ctypes.byref(ea)) != 0:
                return
            luids = set()
            for i in range(ea.NumAdapters):
                a = arr[i]
                try:
                    atype = wintypes.UINT(0)
                    qai = D3DKMT_QUERYADAPTERINFO(a.hAdapter, 15, ctypes.addressof(atype), ctypes.sizeof(atype))
                    if gdi32.D3DKMTQueryAdapterInfo(ctypes.byref(qai)) == 0 and (atype.value & 0x4) == 0:
                        luids.add(f'luid_0x{(a.AdapterLuid.HighPart & 0xffffffff):08x}_0x{a.AdapterLuid.LowPart:08x}')
                finally:
                    ca = D3DKMT_CLOSEADAPTER(a.hAdapter)
                    gdi32.D3DKMTCloseAdapter(ctypes.byref(ca))
            if luids:
                self._hw_luids = luids
        except Exception:
            pass

    def _open_pdh_query(self):
        q = ctypes.c_void_p()
        c = ctypes.c_void_p()
        if self._pdh.PdhOpenQueryW(None, 0, ctypes.byref(q)) != 0:
            return None, None
        if self._pdh.PdhAddEnglishCounterW(q, r'\GPU Engine(*)\Utilization Percentage', 0, ctypes.byref(c)) != 0:
            self._pdh.PdhCloseQuery(q)
            return None, None
        self._pdh.PdhCollectQueryData(q)
        return q, c

    def _init_pdh(self):
        try:
            pdh = ctypes.WinDLL('pdh')
            pdh.PdhOpenQueryW.argtypes = [wintypes.LPCWSTR, ctypes.c_void_p, ctypes.POINTER(ctypes.c_void_p)]
            pdh.PdhAddEnglishCounterW.argtypes = [ctypes.c_void_p, wintypes.LPCWSTR, ctypes.c_void_p, ctypes.POINTER(ctypes.c_void_p)]
            pdh.PdhCollectQueryData.argtypes = [ctypes.c_void_p]
            pdh.PdhGetFormattedCounterArrayW.argtypes = [
                ctypes.c_void_p, wintypes.DWORD, ctypes.POINTER(wintypes.DWORD),
                ctypes.POINTER(wintypes.DWORD), ctypes.c_void_p,
            ]
            pdh.PdhCloseQuery.argtypes = [ctypes.c_void_p]
            self._pdh = pdh
            q, c = self._open_pdh_query()
            if q:
                self._pdh_q, self._pdh_c = q, c
                self._pdh_refresh_ts = time.time()
        except Exception:
            self._pdh = None

    def _read_pdh_util(self):
        if not self._pdh or not self._pdh_q:
            return 0
        try:
            now_t = time.time()
            # Stage a fresh wildcard query periodically so newly opened games/apps are tracked
            if self._pdh_q_next:
                self._pdh.PdhCollectQueryData(self._pdh_q_next)
                self._pdh.PdhCloseQuery(self._pdh_q)
                self._pdh_q, self._pdh_c = self._pdh_q_next, self._pdh_c_next
                self._pdh_q_next = ctypes.c_void_p()
                self._pdh_c_next = ctypes.c_void_p()
                self._pdh_refresh_ts = now_t
            else:
                if self._pdh.PdhCollectQueryData(self._pdh_q) != 0:
                    return 0
                if now_t - self._pdh_refresh_ts >= 10.0:
                    qn, cn = self._open_pdh_query()
                    if qn:
                        self._pdh_q_next, self._pdh_c_next = qn, cn

            sz = wintypes.DWORD(self._pdh_buf_sz)
            cnt = wintypes.DWORD(0)
            rc = self._pdh.PdhGetFormattedCounterArrayW(
                self._pdh_c, 0x00000200, ctypes.byref(sz), ctypes.byref(cnt),
                self._pdh_buf if self._pdh_buf_sz > 0 else None,
            )
            if (rc & 0xffffffff) == 0x800007d2 or sz.value > self._pdh_buf_sz:
                new_sz = max(sz.value + 4096, 32768)
                self._pdh_buf = ctypes.create_string_buffer(new_sz)
                self._pdh_buf_sz = new_sz
                sz.value = new_sz
                rc = self._pdh.PdhGetFormattedCounterArrayW(
                    self._pdh_c, 0x00000200, ctypes.byref(sz), ctypes.byref(cnt), self._pdh_buf,
                )
            if rc != 0 or cnt.value == 0:
                return 0

            items = ctypes.cast(self._pdh_buf, ctypes.POINTER(PDH_FMT_COUNTERVALUE_ITEM_W))
            eng_totals = {}
            for i in range(cnt.value):
                it = items[i]
                if it.CStatus != 0 or not it.szName:
                    continue
                val = it.FmtValue.doubleValue
                if val <= 0.0:
                    continue
                name_l = it.szName.lower()
                luid_pos = name_l.find('luid_')
                if luid_pos < 0:
                    continue
                phys_pos = name_l.find('_phys_', luid_pos)
                if phys_pos < 0:
                    continue
                luid_key = name_l[luid_pos:phys_pos]
                if self._hw_luids and luid_key not in self._hw_luids:
                    continue
                eng_key = name_l[luid_pos:]
                eng_totals[eng_key] = eng_totals.get(eng_key, 0.0) + val

            if not eng_totals:
                return 0
            best = max(eng_totals.values())
            return max(0, min(100, int(round(best))))
        except Exception:
            return 0

    def _read_d3dkmt_temp(self):
        if not self._d3d_ok:
            return 0
        try:
            ea = D3DKMT_ENUMADAPTERS2(0, None)
            if gdi32.D3DKMTEnumAdapters2(ctypes.byref(ea)) != 0 or ea.NumAdapters <= 0:
                return 0
            arr = (D3DKMT_ADAPTERINFO * ea.NumAdapters)()
            ea.pAdapters = arr
            if gdi32.D3DKMTEnumAdapters2(ctypes.byref(ea)) != 0:
                return 0
            best_t = 0
            for i in range(ea.NumAdapters):
                a = arr[i]
                try:
                    atype = wintypes.UINT(0)
                    q_type = D3DKMT_QUERYADAPTERINFO(a.hAdapter, 15, ctypes.addressof(atype), ctypes.sizeof(atype))
                    if gdi32.D3DKMTQueryAdapterInfo(ctypes.byref(q_type)) == 0 and (atype.value & 0x4) != 0:
                        continue
                    perf = D3DKMT_ADAPTER_PERFDATA()
                    q_perf = D3DKMT_QUERYADAPTERINFO(a.hAdapter, 62, ctypes.addressof(perf), ctypes.sizeof(perf))
                    if gdi32.D3DKMTQueryAdapterInfo(ctypes.byref(q_perf)) == 0 and 0 < perf.Temperature < 1500:
                        tc = int(round(perf.Temperature / 10.0))
                        if tc > best_t:
                            best_t = tc
                finally:
                    ca = D3DKMT_CLOSEADAPTER(a.hAdapter)
                    gdi32.D3DKMTCloseAdapter(ctypes.byref(ca))
            return best_t
        except Exception:
            return 0

    def _init_adl_once(self):
        if self._adl_checked:
            return
        self._adl_checked = True
        for name in (r'C:\Windows\System32\atiadlxx.dll', 'atiadlxx.dll'):
            try:
                adl = ctypes.CDLL(name)
                msvcrt = ctypes.CDLL('msvcrt')
                msvcrt.malloc.argtypes = [ctypes.c_size_t]
                msvcrt.malloc.restype = ctypes.c_void_p
                cb_type = ctypes.CFUNCTYPE(ctypes.c_void_p, ctypes.c_int)
                self._adl_alloc_cb = cb_type(lambda sz: msvcrt.malloc(sz))
                ctx = ctypes.c_void_p()
                if hasattr(adl, 'ADL2_Main_Control_Create') and adl.ADL2_Main_Control_Create(self._adl_alloc_cb, 1, ctypes.byref(ctx)) == 0:
                    n = ctypes.c_int(0)
                    if adl.ADL2_Adapter_NumberOfAdapters_Get(ctx, ctypes.byref(n)) == 0 and n.value > 0:
                        self._adl = adl
                        self._adl_ctx = ctx
                        self._adl_n = min(16, n.value)
                        return
                    adl.ADL2_Main_Control_Destroy(ctx)
            except Exception:
                pass

    def _read_adl_temp(self):
        self._init_adl_once()
        if not self._adl or not self._adl_ctx:
            return 0
        best_t = 0
        for idx in range(self._adl_n):
            try:
                if hasattr(self._adl, 'ADL2_OverdriveN_Temperature_Get'):
                    tmc = ctypes.c_int(0)
                    if self._adl.ADL2_OverdriveN_Temperature_Get(self._adl_ctx, idx, 1, ctypes.byref(tmc)) == 0 and tmc.value > 0:
                        tc = tmc.value // 1000 if tmc.value > 1000 else tmc.value
                        if 0 < tc < 150 and tc > best_t:
                            best_t = tc
                            continue
                if hasattr(self._adl, 'ADL2_Overdrive5_Temperature_Get'):
                    at = ADLTemperature(ctypes.sizeof(ADLTemperature), 0)
                    if self._adl.ADL2_Overdrive5_Temperature_Get(self._adl_ctx, idx, 0, ctypes.byref(at)) == 0 and at.iTemperature > 0:
                        tc = at.iTemperature // 1000
                        if 0 < tc < 150 and tc > best_t:
                            best_t = tc
            except Exception:
                pass
        return best_t

    def _read_nvml(self):
        if not self.ok:
            return 0, 0
        try:
            temp = ctypes.c_uint()
            util = NVML_UTIL()
            t_ok = self.nvml.nvmlDeviceGetTemperature(self.dev, 0, ctypes.byref(temp)) == 0
            u_ok = self.nvml.nvmlDeviceGetUtilizationRates(self.dev, ctypes.byref(util)) == 0
            gpu_pct = int(util.gpu) if u_ok else 0

            if self._has_samples:
                self._scnt.value = 64
                rc_s = self.nvml.nvmlDeviceGetSamples(
                    self.dev, 1, ctypes.c_ulonglong(self._last_sample_ts),
                    ctypes.byref(self._stype), ctypes.byref(self._scnt), self._samples_buf,
                )
                if rc_s == 0 and self._scnt.value > 0:
                    prev_ts = self._last_sample_ts
                    vals = []
                    for i in range(self._scnt.value):
                        ts = self._samples_buf[i].timeStamp
                        if ts > prev_ts:
                            vals.append(int(self._samples_buf[i].sampleValue.uiVal))
                            if ts > self._last_sample_ts:
                                self._last_sample_ts = ts
                    if vals:
                        recent = vals[-6:] if prev_ts == 0 else vals
                        gpu_pct = int(round(sum(recent) / float(len(recent))))

            gpu_pct = max(0, min(100, gpu_pct))
            return gpu_pct, (int(temp.value) if t_ok else 0)
        except Exception:
            return 0, 0

    def read(self):
        gpu_pct, gpu_temp = self._read_nvml()
        if not self.ok or gpu_pct <= 0:
            pdh_pct = self._read_pdh_util()
            if pdh_pct > gpu_pct:
                gpu_pct = pdh_pct
        if gpu_temp <= 0:
            gpu_temp = self._read_d3dkmt_temp()
        if gpu_temp <= 0:
            gpu_temp = self._read_adl_temp()
        return max(0, min(100, gpu_pct)), max(0, min(150, gpu_temp))

    def close(self):
        if self.ok and self.nvml:
            try:
                self.nvml.nvmlShutdown()
            except Exception:
                pass
            self.ok = False
        for q_attr in ('_pdh_q', '_pdh_q_next'):
            qh = getattr(self, q_attr, None)
            if self._pdh and qh:
                try:
                    self._pdh.PdhCloseQuery(qh)
                except Exception:
                    pass
                setattr(self, q_attr, ctypes.c_void_p())
        if self._adl and self._adl_ctx:
            try:
                self._adl.ADL2_Main_Control_Destroy(self._adl_ctx)
            except Exception:
                pass
            self._adl_ctx = ctypes.c_void_p()


class CpuRamReader:
    def __init__(self):
        self.prev = self._get_times()
        self.mem = MEMORYSTATUSEX()
        self.mem.dwLength = ctypes.sizeof(MEMORYSTATUSEX)
        self.last_ram_gb = 0.0

    @staticmethod
    def _get_times():
        i, k, u = FILETIME(), FILETIME(), FILETIME()
        kernel32.GetSystemTimes(ctypes.byref(i), ctypes.byref(k), ctypes.byref(u))
        return (
            (i.dwHighDateTime << 32) | i.dwLowDateTime,
            (k.dwHighDateTime << 32) | k.dwLowDateTime,
            (u.dwHighDateTime << 32) | u.dwLowDateTime,
        )

    def read(self):
        cur = self._get_times()
        di = cur[0] - self.prev[0]
        dk = cur[1] - self.prev[1]
        du = cur[2] - self.prev[2]
        self.prev = cur
        tot = dk + du
        cpu = int(round(100.0 * (tot - di) / tot)) if tot > 0 else 0
        cpu = max(0, min(100, cpu))
        kernel32.GlobalMemoryStatusEx(ctypes.byref(self.mem))
        used_bytes = max(0, self.mem.ullTotalPhys - self.mem.ullAvailPhys)
        self.last_ram_gb = used_bytes / float(1024 ** 3)
        return cpu, int(self.mem.dwMemoryLoad)


class NetReader:
    def __init__(self):
        self.prev_in = None
        self.prev_out = None
        self.prev_ts = 0.0

    @staticmethod
    def _sample_totals():
        tbl = ctypes.c_void_p()
        if iphlpapi.GetIfTable2(ctypes.byref(tbl)) != 0 or not tbl.value:
            return None
        try:
            cnt = ctypes.cast(tbl, ctypes.POINTER(wintypes.ULONG))[0]
            rows = ctypes.cast(tbl.value + 8, ctypes.POINTER(MIB_IF_ROW2))
            tin = 0
            tout = 0
            for i in range(cnt):
                rw = rows[i]
                if (rw.InterfaceAndOperStatusFlags & 1) and rw.Type != 24 and rw.OperStatus == 1:
                    tin += rw.InOctets
                    tout += rw.OutOctets
            return tin, tout
        finally:
            iphlpapi.FreeMibTable(tbl)

    def read(self):
        now = time.monotonic()
        tot = self._sample_totals()
        if tot is None:
            return 0.0, 0.0
        cur_in, cur_out = tot
        if self.prev_in is None:
            self.prev_in, self.prev_out, self.prev_ts = cur_in, cur_out, now
            return 0.0, 0.0
        dt = now - self.prev_ts
        if dt <= 0.05:
            return 0.0, 0.0
        rx_kbps = max(0.0, (cur_in - self.prev_in) / 1024.0 / dt)
        tx_kbps = max(0.0, (cur_out - self.prev_out) / 1024.0 / dt)
        self.prev_in, self.prev_out, self.prev_ts = cur_in, cur_out, now
        return rx_kbps, tx_kbps


class AutoGameDetector:
    _SKIP_CLASSES = {
        'Progman', 'WorkerW', 'Shell_TrayWnd', 'Shell_SecondaryTrayWnd',
        'NotifyIconOverflowWindow', 'Windows.UI.Core.CoreWindow', 'TopLevelWindowForOverflowXamlIsland',
    }
    _SKIP_EXES = {
        'explorer.exe', 'chrome.exe', 'msedge.exe', 'firefox.exe', 'brave.exe',
        'opera.exe', 'code.exe', 'antigravity.exe', 'windowsterminal.exe',
        'vlc.exe', 'mpv.exe', 'evga.exe', 'pythonw.exe', 'python.exe',
        'applicationframehost.exe', 'shellexperiencehost.exe', 'searchhost.exe',
    }

    def is_fullscreen_game(self):
        fg = user32.GetForegroundWindow()
        if not fg or user32.IsIconic(fg):
            return False
        cls = ctypes.create_unicode_buffer(128)
        if user32.GetClassNameW(fg, cls, 128) and cls.value in self._SKIP_CLASSES:
            return False
        hm = user32.MonitorFromWindow(fg, 2)
        if not hm:
            return False
        mi = MONITORINFO()
        mi.cbSize = ctypes.sizeof(MONITORINFO)
        if not user32.GetMonitorInfoW(hm, ctypes.byref(mi)):
            return False
        wr = wintypes.RECT()
        if not user32.GetWindowRect(fg, ctypes.byref(wr)):
            return False
        mr = mi.rcMonitor
        if not (wr.left <= mr.left + 2 and wr.top <= mr.top + 2 and wr.right >= mr.right - 2 and wr.bottom >= mr.bottom - 2):
            return False
        pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(fg, ctypes.byref(pid))
        if pid.value:
            hp = kernel32.OpenProcess(0x1000, False, pid.value)
            if hp:
                try:
                    pbuf = ctypes.create_unicode_buffer(260)
                    plen = wintypes.DWORD(260)
                    if kernel32.QueryFullProcessImageNameW(hp, 0, pbuf, ctypes.byref(plen)):
                        exe = os.path.basename(pbuf.value).lower()
                        if exe in self._SKIP_EXES:
                            return False
                finally:
                    kernel32.CloseHandle(hp)
        return True


def open_z10_hid(usage_page=0xff01, usage=0x01, access=0xC0000000, flags=0):
    guid = GUID()
    hid_dll.HidD_GetHidGuid(ctypes.byref(guid))
    hdev = setupapi.SetupDiGetClassDevsW(ctypes.byref(guid), None, None, 0x12)
    idx = 0
    ifd = SP_DEVICE_INTERFACE_DATA()
    ifd.cbSize = ctypes.sizeof(SP_DEVICE_INTERFACE_DATA)
    INVALID_HANDLE_VALUE = wintypes.HANDLE(-1).value
    try:
        while setupapi.SetupDiEnumDeviceInterfaces(hdev, None, ctypes.byref(guid), idx, ctypes.byref(ifd)):
            req = wintypes.DWORD(0)
            setupapi.SetupDiGetDeviceInterfaceDetailW(hdev, ctypes.byref(ifd), None, 0, ctypes.byref(req), None)
            buf = ctypes.create_string_buffer(req.value)
            ctypes.cast(buf, ctypes.POINTER(wintypes.DWORD))[0] = 8
            if setupapi.SetupDiGetDeviceInterfaceDetailW(hdev, ctypes.byref(ifd), buf, req.value, None, None):
                path = ctypes.wstring_at(ctypes.addressof(buf) + 4)
                if 'vid_3842' in path.lower() and 'pid_2601' in path.lower():
                    h = kernel32.CreateFileW(path, access, 3, None, 3, flags, None)
                    if h != INVALID_HANDLE_VALUE:
                        attrs = HIDD_ATTRIBUTES()
                        attrs.Size = ctypes.sizeof(HIDD_ATTRIBUTES)
                        hid_dll.HidD_GetAttributes(h, ctypes.byref(attrs))
                        ppd = ctypes.c_void_p()
                        caps = HIDP_CAPS()
                        ok = False
                        if hid_dll.HidD_GetPreparsedData(h, ctypes.byref(ppd)):
                            hid_dll.HidP_GetCaps(ppd, ctypes.byref(caps))
                            hid_dll.HidD_FreePreparsedData(ppd)
                            if attrs.VendorID == 0x3842 and attrs.ProductID == 0x2601 and caps.UsagePage == usage_page and caps.Usage == usage:
                                ok = True
                        if ok:
                            return h
                        kernel32.CloseHandle(h)
            idx += 1
    finally:
        setupapi.SetupDiDestroyDeviceInfoList(hdev)
    return None


def open_z10_lcd():
    return open_z10_hid(0xff01, 0x01, 0xC0000000, 0)


Z10_EVGA_TO_VK = {
    16: 192, 17: 49, 18: 81, 19: 9, 20: 65, 21: 27, 22: 90, 24: 112, 25: 50,
    26: 87, 27: 20, 28: 83, 30: 88, 32: 113, 33: 51, 34: 69, 35: 114, 36: 68,
    37: 115, 38: 67, 40: 53, 41: 52, 42: 82, 43: 84, 44: 70, 45: 71, 46: 86,
    47: 66, 48: 54, 49: 55, 50: 85, 51: 89, 52: 74, 53: 72, 54: 77, 55: 78,
    56: 187, 57: 56, 58: 73, 59: 221, 60: 75, 61: 117, 62: 188, 64: 119,
    65: 57, 66: 79, 67: 118, 68: 76, 70: 190, 72: 189, 73: 48, 74: 80,
    75: 219, 76: 186, 77: 222, 79: 191, 80: 120, 81: 121, 83: 8, 84: 220,
    85: 116, 86: 13, 87: 32, 88: 45, 89: 123, 90: 104, 91: 101, 92: 98,
    93: 96, 94: 111, 95: 39, 96: 46, 97: 122, 98: 103, 99: 100, 100: 97,
    102: 144, 103: 40, 104: 33, 105: 34, 106: 105, 107: 102, 108: 99,
    109: 110, 110: 106, 111: 109, 112: 36, 113: 35, 114: 107, 116: 108,
    117: 38, 118: 19, 119: 37, 121: 145, 122: 44, 125: 164, 127: 165,
    131: 160, 134: 161, 136: 162, 142: 163, 154: 93, 156: 91, 160: 92, 159: 251,
}

Z10_EXTENDED_VKS = {
    0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28,
    0x2C, 0x2D, 0x2E, 0x5B, 0x5C, 0x5D, 0x6F, 0x90, 0xA3, 0xA5,
}

Z10_MOUSE_FLAGS = {
    0xF0: (0x0002, 0x0004, 0),       # Left
    0xF1: (0x0008, 0x0010, 0),       # Right
    0xF2: (0x0020, 0x0040, 0),       # Middle
    0xF6: (0x0080, 0x0100, 1),       # X1
    0xF7: (0x0080, 0x0100, 2),       # X2
}

Z10_MATRIX_TO_KEY = {
    (1, 3): 0, (2, 6): 1, (3, 6): 2, (3, 1): 3, (3, 3): 4, (0, 7): 5,
    (6, 3): 6, (7, 1): 7, (7, 6): 8, (10, 6): 9, (10, 7): 10, (10, 3): 11,
    (10, 5): 12, (9, 7): 13, (9, 0): 14, (0, 0): 15, (1, 6): 16, (1, 7): 17,
    (2, 7): 18, (3, 7): 19, (4, 7): 20, (4, 6): 21, (5, 6): 22, (5, 7): 23,
    (6, 7): 24, (7, 7): 25, (8, 7): 26, (8, 6): 27, (6, 6): 28, (10, 1): 29,
    (12, 6): 30, (14, 6): 31, (13, 6): 32, (11, 4): 33, (12, 4): 34, (13, 4): 35,
    (13, 5): 36, (1, 1): 37, (1, 0): 38, (2, 0): 39, (3, 0): 40, (4, 0): 41,
    (4, 1): 42, (5, 1): 43, (5, 0): 44, (6, 0): 45, (7, 0): 46, (8, 0): 47,
    (8, 1): 48, (6, 1): 49, (10, 2): 50, (11, 6): 51, (14, 7): 52, (13, 7): 53,
    (11, 0): 54, (12, 0): 55, (13, 0): 56, (14, 0): 57, (2, 1): 58, (1, 2): 59,
    (2, 2): 60, (3, 2): 61, (4, 2): 62, (4, 3): 63, (5, 3): 64, (5, 2): 65,
    (6, 2): 66, (7, 2): 67, (8, 2): 68, (8, 3): 69, (10, 4): 70, (11, 1): 71,
    (12, 1): 72, (13, 1): 73, (15, 1): 74, (1, 4): 75, (2, 4): 76, (3, 4): 77,
    (4, 4): 78, (4, 5): 79, (5, 5): 80, (5, 4): 81, (6, 4): 82, (7, 4): 83,
    (8, 5): 84, (15, 2): 85, (14, 3): 86, (11, 2): 87, (12, 2): 88, (13, 2): 89,
    (14, 2): 90, (0, 6): 91, (15, 4): 92, (9, 3): 93, (11, 3): 94, (9, 5): 95,
    (15, 0): 96, (7, 5): 97, (0, 4): 98, (14, 5): 99, (11, 5): 100, (12, 5): 101,
    (12, 3): 102, (13, 3): 103, (9, 1): 104, (9, 2): 105, (9, 4): 106,
    (9, 6): 107, (10, 0): 108, (15, 5): 109, (15, 7): 110,
}


def _read_evga_ini(path):
    if not os.path.exists(path):
        return {}
    with open(path, 'rb') as f:
        raw = f.read()
    txt = raw.decode('utf-16-le', errors='replace') if b'\x00' in raw[:40] else raw.decode('latin-1', errors='replace')
    sections = {}
    cur = None
    for line in txt.splitlines():
        s = line.strip()
        if not s:
            continue
        if s.startswith('[') and s.endswith(']'):
            cur = s[1:-1]
            sections.setdefault(cur, {})
        elif '=' in s and cur is not None:
            k, v = s.split('=', 1)
            sections[cur][k.strip()] = v.strip()
    return sections


def parse_evga_macro_steps(hex_str):
    try:
        raw = bytes.fromhex(hex_str)
    except ValueError:
        return []
    steps = []
    for i in range(0, len(raw) - 3, 4):
        b0, b1, b2, b3 = raw[i], raw[i + 1], raw[i + 2], raw[i + 3]
        if b0 == 0 and b1 == 0 and b2 == 0 and b3 == 0:
            break
        if b0 == 0xFF:
            ms = b2 | (b3 << 8)
            if ms > 0:
                steps.append(('delay', ms))
        elif b0 in Z10_MOUSE_FLAGS:
            steps.append(('mouse', b0, b2 == 1))
        elif b0 in Z10_EVGA_TO_VK:
            steps.append(('key', Z10_EVGA_TO_VK[b0], b2 == 1))
    return steps


def _send_key_input(vk, is_down):
    inp = INPUT()
    inp.type = 1
    flags = (0x0001 if vk in Z10_EXTENDED_VKS else 0) | (0 if is_down else 0x0002)
    inp.u.ki = KEYBDINPUT(wVk=vk, wScan=user32.MapVirtualKeyW(vk, 0), dwFlags=flags, time=0, dwExtraInfo=0x5A10)
    user32.SendInput(1, ctypes.byref(inp), ctypes.sizeof(INPUT))


def _send_mouse_input(btn_code, is_down):
    down_f, up_f, xdata = Z10_MOUSE_FLAGS[btn_code]
    inp = INPUT()
    inp.type = 0
    inp.u.mi = MOUSEINPUT(dx=0, dy=0, mouseData=xdata, dwFlags=(down_f if is_down else up_f), time=0, dwExtraInfo=0x5A10)
    user32.SendInput(1, ctypes.byref(inp), ctypes.sizeof(INPUT))


def load_evga_macro_binding(key_idx):
    base = os.path.join(os.environ.get('APPDATA', ''), 'EVGA', 'GamingKeyboard')
    gk = _read_evga_ini(os.path.join(base, 'GamingKeyboard'))
    ms = _read_evga_ini(os.path.join(base, 'MacroSetting'))
    if not gk or not ms:
        return None
    try:
        prof = int(gk.get('Setting', {}).get('CurrentProfile', '0'))
    except ValueError:
        prof = 0
    psec = gk.get(f'Profile{prof}Setting', {})
    assign_hex = psec.get(f'KeyAssign_{key_idx}', '')
    if len(assign_hex) < 10:
        return None
    try:
        assign = bytes.fromhex(assign_hex[:16])
    except ValueError:
        return None
    if assign[1] != 0xA5:
        return None
    macro_idx = assign[4]
    macro_hex = ms.get(f'MacroProfile{macro_idx}', {}).get('Macro', '')
    steps = parse_evga_macro_steps(macro_hex)
    if not steps:
        return None
    repeat_set = 0
    loop_times = 1
    try:
        rs = bytes.fromhex(psec.get('RepeatSet', ''))
        if key_idx < len(rs):
            repeat_set = rs[key_idx]
    except ValueError:
        pass
    try:
        lt = bytes.fromhex(psec.get('LoopTimes', ''))
        if key_idx < len(lt) and lt[key_idx] > 0:
            loop_times = lt[key_idx]
    except ValueError:
        pass
    return {'steps': steps, 'repeat_set': repeat_set, 'loop_times': loop_times}


class Z10MacroRunner:
    """Listens to EVGA Z10 vendor input endpoint (col06) and executes E-key macros via SendInput."""

    def __init__(self, stop_event):
        self.stop_event = stop_event
        self._local_stop = threading.Event()
        self._lock = threading.Lock()
        self._held = {}
        self._toggle_active = None
        self._abort_play = threading.Event()
        self._play_thread = None
        self._thread = None

    def start(self):
        self._thread = threading.Thread(target=self._run, daemon=True)
        self._thread.start()

    def stop(self):
        self._local_stop.set()
        self._abort_play.set()
        if self._thread is not None:
            self._thread.join(timeout=1.0)

    def _should_stop(self):
        return self._local_stop.is_set() or (self.stop_event and kernel32.WaitForSingleObject(self.stop_event, 0) == 0)

    def _interruptible_sleep(self, ms):
        end_t = time.perf_counter() + (ms / 1000.0)
        while time.perf_counter() < end_t:
            if self._should_stop() or self._abort_play.is_set():
                return False
            time.sleep(min(0.015, max(0.001, end_t - time.perf_counter())))
        return True

    def _play_worker(self, rc, binding):
        steps = binding['steps']
        repeat_set = binding['repeat_set']
        loop_times = max(1, binding['loop_times'])
        held_vks = set()
        try:
            count = 0
            while not self._should_stop() and not self._abort_play.is_set():
                if repeat_set == 0 and count >= loop_times:
                    break
                if repeat_set == 2 and not self._held.get(rc, False):
                    break
                for st in steps:
                    if self._should_stop() or self._abort_play.is_set():
                        break
                    if repeat_set == 2 and not self._held.get(rc, False):
                        break
                    kind = st[0]
                    if kind == 'delay':
                        if not self._interruptible_sleep(st[1]):
                            break
                    elif kind == 'key':
                        _, vk, is_down = st
                        _send_key_input(vk, is_down)
                        if is_down:
                            held_vks.add(vk)
                        else:
                            held_vks.discard(vk)
                    elif kind == 'mouse':
                        _, btn, is_down = st
                        _send_mouse_input(btn, is_down)
                count += 1
                if repeat_set in (1, 2):
                    if not self._interruptible_sleep(10):
                        break
        finally:
            for vk in list(held_vks):
                try:
                    _send_key_input(vk, False)
                except Exception:
                    pass
            with self._lock:
                if self._toggle_active == rc:
                    self._toggle_active = None

    def _on_key_event(self, row, col, is_down):
        rc = (row, col)
        key_idx = Z10_MATRIX_TO_KEY.get(rc)
        if key_idx is None:
            return
        if not is_down:
            self._held[rc] = False
            return
        self._held[rc] = True
        with self._lock:
            if self._toggle_active is not None:
                prev = self._toggle_active
                self._toggle_active = None
                self._abort_play.set()
                if prev == rc:
                    return
            binding = load_evga_macro_binding(key_idx)
            if not binding:
                return
            self._abort_play.set()
            if self._play_thread is not None and self._play_thread.is_alive():
                self._play_thread.join(timeout=0.2)
            self._abort_play.clear()
            if binding['repeat_set'] == 1:
                self._toggle_active = rc
            self._play_thread = threading.Thread(target=self._play_worker, args=(rc, binding), daemon=True)
            self._play_thread.start()

    def _run(self):
        INVALID_HANDLE_VALUE = wintypes.HANDLE(-1).value
        ev = kernel32.CreateEventW(None, True, False, None)
        buf = (ctypes.c_ubyte * 9)()
        h = None
        try:
            while not self._should_stop():
                if h is None:
                    h = open_z10_hid(0xff00, 0xff00, 0x80000000, 0x40000000)
                    if h is None or h == INVALID_HANDLE_VALUE:
                        h = None
                        time.sleep(1.0)
                        continue
                ov = OVERLAPPED()
                ov.hEvent = ev
                kernel32.ResetEvent(ev)
                got = wintypes.DWORD(0)
                ok = kernel32.ReadFile(h, buf, 9, ctypes.byref(got), ctypes.byref(ov))
                if not ok:
                    err = ctypes.get_last_error()
                    if err != 997:
                        kernel32.CloseHandle(h)
                        h = None
                        time.sleep(1.0)
                        continue
                    while not self._should_stop():
                        w = kernel32.WaitForSingleObject(ev, 150)
                        if w == 0:
                            if kernel32.GetOverlappedResult(h, ctypes.byref(ov), ctypes.byref(got), False):
                                n = got.value
                                if n >= 6 and buf[0] == 0x09 and buf[1] == 0xE2:
                                    self._on_key_event(buf[2], buf[3], buf[5] == 1)
                            break
                        if w != 258:
                            kernel32.CancelIo(h)
                            kernel32.CloseHandle(h)
                            h = None
                            break
                    if self._should_stop() and h is not None:
                        kernel32.CancelIo(h)
                else:
                    n = got.value
                    if n >= 6 and buf[0] == 0x09 and buf[1] == 0xE2:
                        self._on_key_event(buf[2], buf[3], buf[5] == 1)
        finally:
            if h is not None:
                kernel32.CloseHandle(h)
            if ev:
                kernel32.CloseHandle(ev)


_last_lcd_send_ts = 0.0


def send_bands_to_lcd(handle, bands, prev_bands=None, force=False, band_delay=0.16):
    global _last_lcd_send_ts
    report = (ctypes.c_ubyte * 264)()
    report[0] = 0x07
    report[1] = 0x21
    new_prev = [bytes(bands[b]) for b in range(4)]
    any_changed = force or prev_bands is None or any(prev_bands[b] != new_prev[b] for b in range(4))
    for band in range(4):
        raw_b = new_prev[band]
        # Always send Band 0 (report[2]=3) whenever any lower band changed so Z10 MCU commits the update.
        if not force and prev_bands is not None and prev_bands[band] == raw_b and not (band == 0 and any_changed):
            continue
        gap = time.monotonic() - _last_lcd_send_ts
        if _last_lcd_send_ts > 0.0 and gap < band_delay:
            time.sleep(band_delay - gap)
        report[2] = 3 - band
        ctypes.memmove(ctypes.addressof(report) + 8, raw_b, 160)
        if not hid_dll.HidD_SetFeature(handle, ctypes.byref(report), 264):
            err = ctypes.get_last_error()
            raise OSError(f"HidD_SetFeature failed on line {3 - band}: err={err}")
        _last_lcd_send_ts = time.monotonic()
    return new_prev


_PIXEL_THRESH = None


def play_style_transition(handle, old_bands, new_bands, preview=None, pump_fn=None):
    # Direct 1-pass bottom-to-top reveal at hardware-safe 0.16s/band (~0.48s total, no blank lag).
    if preview is not None:
        preview.sync(new_bands)
    if pump_fn is not None:
        pump_fn()
    return send_bands_to_lcd(handle, new_bands, old_bands, force=True, band_delay=0.16)


WM_TRAYICON = 0x0401
WM_LBUTTONDBLCLK = 0x0203
WM_RBUTTONUP = 0x0205
WM_MBUTTONUP = 0x0208
ID_OPEN_EVGA = 1001
ID_REFRESH = 1002
ID_EXIT = 1003
ID_CLOSE_EVGA = 1004
ID_NEXT_STYLE = 1005
ID_AUTO_GAME = 1006
ID_STYLE_BASE = 2000
ID_GAME_STYLE_BASE = 2100


def _persist_state(state):
    save_config({
        'style': state['style'],
        'auto_game': state['auto_game'],
        'game_style': state['game_style'],
    })


def set_lcd_style(state, new_key):
    if new_key in STYLE_NAMES and new_key != state['style']:
        state['style'] = new_key
        _persist_state(state)
        state['force_refresh'] = True


def set_auto_game(state, enabled):
    state['auto_game'] = bool(enabled)
    _persist_state(state)
    state['force_refresh'] = True


def set_game_style(state, new_key):
    if new_key in GAME_STYLE_OPTIONS and new_key != state['game_style']:
        state['game_style'] = new_key
        _persist_state(state)
        state['force_refresh'] = True


def cycle_lcd_style(state):
    idx = STYLE_KEYS.index(state['style']) if state['style'] in STYLE_KEYS else 0
    nxt = STYLE_KEYS[(idx + 1) % len(STYLE_KEYS)]
    set_lcd_style(state, nxt)


_hid_grace_until = 0.0
_hid_was_running = False


def _remove_hid_autostart():
    try:
        import winreg
        for subkey in (
            r'Software\Microsoft\Windows\CurrentVersion\Run',
            r'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run',
        ):
            try:
                with winreg.OpenKey(winreg.HKEY_CURRENT_USER, subkey, 0, winreg.KEY_SET_VALUE) as k:
                    winreg.DeleteValue(k, 'EVGA Unleash Keyboard Tuning Utility')
            except FileNotFoundError:
                pass
            except OSError:
                pass
    except Exception:
        pass


def _ensure_hid_running():
    if not user32.FindWindowW(None, 'EVGA Unleash Keyboard Tuning Utility_Hid'):
        hid_exe = os.path.join(APP_DIR, 'hid.exe')
        if os.path.isfile(hid_exe):
            try:
                shell32.ShellExecuteW(None, 'open', hid_exe, None, APP_DIR, 0)
            except Exception:
                pass


def _sync_hid_lifecycle():
    global _hid_was_running
    hwnd_gui = user32.FindWindowW(None, 'EVGA Unleash Keyboard Tuning Utility')
    hwnd_hid = user32.FindWindowW(None, 'EVGA Unleash Keyboard Tuning Utility_Hid')
    if hwnd_gui and not hwnd_hid:
        _ensure_hid_running()
        _hid_was_running = True
    elif hwnd_hid and not hwnd_gui and time.monotonic() >= _hid_grace_until:
        user32.PostMessageW(hwnd_hid, 0x052A, 0, 0)
        _remove_hid_autostart()
        _hid_was_running = False
    elif hwnd_hid:
        _hid_was_running = True
    elif _hid_was_running:
        _remove_hid_autostart()
        _hid_was_running = False


def close_evga_gui():
    for title, msg in (('EVGA Unleash Keyboard Tuning Utility', 0x0010),
                       ('EVGA Unleash Keyboard Tuning Utility_Hid', 0x052A)):
        hwnd_t = user32.FindWindowW(None, title)
        if hwnd_t:
            user32.PostMessageW(hwnd_t, msg, 0, 0)


def launch_evga_gui():
    global _hid_grace_until
    _hid_grace_until = time.monotonic() + 8.0
    _ensure_hid_running()
    hwnd_gui = user32.FindWindowW(None, 'EVGA Unleash Keyboard Tuning Utility')
    if hwnd_gui:
        if user32.IsIconic(hwnd_gui):
            user32.ShowWindow(hwnd_gui, 9)
        user32.ShowWindow(hwnd_gui, 5)
        user32.SetForegroundWindow(hwnd_gui)
        return
    evga_exe = os.path.join(APP_DIR, 'EVGA.exe')
    if os.path.isfile(evga_exe):
        try:
            shell32.ShellExecuteW(None, 'open', evga_exe, None, APP_DIR, 1)
        except Exception:
            try:
                subprocess.Popen([evga_exe], cwd=APP_DIR, close_fds=True)
            except Exception:
                pass


def open_unified_app():
    """Ensure optimized LCD and hid.exe are running, then open EVGA Unleash."""
    m_lcd = kernel32.CreateMutexW(None, False, 'Local\\Z10OptimizadoLcdMutex')
    lcd_running = (ctypes.get_last_error() == 183)
    if m_lcd:
        kernel32.CloseHandle(m_lcd)
    if not lcd_running:
        script_path = os.path.abspath(__file__)
        exe = sys.executable
        if exe.lower().endswith('python.exe'):
            pyw = os.path.join(os.path.dirname(exe), 'pythonw.exe')
            if os.path.isfile(pyw):
                exe = pyw
        flags = getattr(subprocess, 'CREATE_NO_WINDOW', 0)
        subprocess.Popen([exe, script_path], cwd=LCD_DIR, close_fds=True, creationflags=flags)
        time.sleep(0.25)
    launch_evga_gui()


def create_window_and_tray(state):
    try:
        user32.SetProcessDPIAware()
    except Exception:
        pass
    hinst = kernel32.GetModuleHandleW(None)

    def show_menu(hwnd):
        hmenu = user32.CreatePopupMenu()
        if not hmenu:
            return
        style_sub = user32.CreatePopupMenu()
        game_sub = user32.CreatePopupMenu()
        try:
            evga_running = bool(
                user32.FindWindowW(None, 'EVGA Unleash Keyboard Tuning Utility')
                or user32.FindWindowW(None, 'EVGA Unleash Keyboard Tuning Utility_Hid')
            )
            cur_name = STYLE_NAMES.get(state['style'], state['style'])
            user32.AppendMenuW(hmenu, 0x0001, 0, f'Z10 LCD: {cur_name}')
            user32.AppendMenuW(hmenu, 0x0800, 0, None)
            if style_sub:
                for i, (key, label) in enumerate(STYLE_SPECS):
                    fl = 0x0008 if state['style'] == key else 0x0000
                    user32.AppendMenuW(style_sub, fl, ID_STYLE_BASE + i, f'{i + 1}. {label}')
                sub_id = ctypes.cast(style_sub, ctypes.c_void_p).value or 0
                user32.AppendMenuW(hmenu, 0x0010, sub_id, 'Estilo del LCD')
            user32.AppendMenuW(hmenu, 0x0000, ID_NEXT_STYLE, 'Siguiente estilo  (Clic central)')
            ag_flag = 0x0008 if state['auto_game'] else 0x0000
            user32.AppendMenuW(hmenu, ag_flag, ID_AUTO_GAME, 'Auto-cambiar al abrir juegos')
            if game_sub:
                for i, gk in enumerate(GAME_STYLE_OPTIONS):
                    gfl = 0x0008 if state['game_style'] == gk else 0x0000
                    user32.AppendMenuW(game_sub, gfl, ID_GAME_STYLE_BASE + i, STYLE_NAMES.get(gk, gk))
                gsub_id = ctypes.cast(game_sub, ctypes.c_void_p).value or 0
                user32.AppendMenuW(hmenu, 0x0010, gsub_id, 'Estilo al jugar')
            user32.AppendMenuW(hmenu, 0x0800, 0, None)
            user32.AppendMenuW(hmenu, 0x0000, ID_OPEN_EVGA, 'Abrir EVGA Unleash (Configurar)')
            if evga_running:
                user32.AppendMenuW(hmenu, 0x0000, ID_CLOSE_EVGA, 'Cerrar EVGA Unleash')
            user32.AppendMenuW(hmenu, 0x0000, ID_REFRESH, 'Refrescar LCD ahora')
            user32.AppendMenuW(hmenu, 0x0800, 0, None)
            user32.AppendMenuW(hmenu, 0x0000, ID_EXIT, 'Salir')
            pt = wintypes.POINT()
            user32.GetCursorPos(ctypes.byref(pt))
            user32.SetForegroundWindow(hwnd)
            cmd = user32.TrackPopupMenu(hmenu, 0x0100 | 0x0002, pt.x, pt.y, 0, hwnd, None)
            user32.PostMessageW(hwnd, 0, 0, 0)
            if ID_STYLE_BASE <= cmd < ID_STYLE_BASE + len(STYLE_SPECS):
                set_lcd_style(state, STYLE_KEYS[cmd - ID_STYLE_BASE])
            elif ID_GAME_STYLE_BASE <= cmd < ID_GAME_STYLE_BASE + len(GAME_STYLE_OPTIONS):
                set_game_style(state, GAME_STYLE_OPTIONS[cmd - ID_GAME_STYLE_BASE])
            elif cmd == ID_NEXT_STYLE:
                cycle_lcd_style(state)
            elif cmd == ID_AUTO_GAME:
                set_auto_game(state, not state['auto_game'])
            elif cmd == ID_OPEN_EVGA:
                launch_evga_gui()
            elif cmd == ID_CLOSE_EVGA:
                close_evga_gui()
            elif cmd == ID_REFRESH:
                state['force_refresh'] = True
            elif cmd == ID_EXIT:
                state['running'] = False
        finally:
            user32.DestroyMenu(hmenu)

    @WNDPROC
    def wndproc(hwnd, msg, wparam, lparam):
        if msg == WM_TRAYICON:
            ev = lparam & 0xFFFF
            if ev == WM_LBUTTONDBLCLK:
                launch_evga_gui()
            elif ev == WM_RBUTTONUP:
                show_menu(hwnd)
            elif ev == WM_MBUTTONUP:
                cycle_lcd_style(state)
            return 0
        return user32.DefWindowProcW(hwnd, msg, wparam, lparam)

    wc = WNDCLASSEXW()
    wc.cbSize = ctypes.sizeof(WNDCLASSEXW)
    wc.lpfnWndProc = wndproc
    wc.hInstance = hinst
    wc.lpszClassName = 'Z10LcdHiddenCls'
    user32.RegisterClassExW(ctypes.byref(wc))
    hwnd = user32.CreateWindowExW(0, 'Z10LcdHiddenCls', 'EVGA PrecisionX ', 0, 0, 0, 0, 0, None, None, hinst, None)

    cx = max(16, user32.GetSystemMetrics(49))
    cy = max(16, user32.GetSystemMetrics(50))
    hicon = None
    for exe_name in ('hid.exe', 'EVGA.exe'):
        exe_p = os.path.join(APP_DIR, exe_name)
        if os.path.isfile(exe_p):
            hi = wintypes.HICON()
            iid = wintypes.UINT()
            if user32.PrivateExtractIconsW(exe_p, 0, cx, cy, ctypes.byref(hi), ctypes.byref(iid), 1, 0) and hi:
                hicon = hi
                break
    if not hicon:
        ico_path = os.path.join(APP_DIR, 'icon.ico')
        if os.path.isfile(ico_path):
            hicon = user32.LoadImageW(None, ico_path, 1, cx, cy, 0x10)
    nid = None
    if hwnd and hicon:
        nid = NOTIFYICONDATAW()
        nid.cbSize = ctypes.sizeof(NOTIFYICONDATAW)
        nid.hWnd = hwnd
        nid.uID = 1
        nid.uFlags = 1 | 2 | 4
        nid.uCallbackMessage = WM_TRAYICON
        nid.hIcon = hicon
        nid.szTip = 'EVGA Z10 Optimizado - LCD Activo'
        if not shell32.Shell_NotifyIconW(0, ctypes.byref(nid)):
            nid = None
    return hwnd, wndproc, hicon, nid


class EvgaLcdPreview:
    """Renders live 160x32 LCD pixels inside EVGA.exe's Gestor LCD preview screen when Z10 LCD Optimizado is active."""

    def __init__(self):
        self.pw, self.ph = 480, 96
        self.pixels = (ctypes.c_uint32 * (self.pw * self.ph))()
        self.bmi = BITMAPINFOHEADER()
        self.bmi.biSize = ctypes.sizeof(BITMAPINFOHEADER)
        self.bmi.biWidth = self.pw
        self.bmi.biHeight = -self.ph  # top-down
        self.bmi.biPlanes = 1
        self.bmi.biBitCount = 32
        self.bmi.biCompression = 0

        # Precompute subtle dark glass background with top-left glossy diagonal reflection
        self._bg_main = [0] * (160 * 32)
        self._bg_sub = [0] * (160 * 32)
        for y in range(32):
            for x in range(160):
                # Diagonal sheen like LCD_Manager_normal.jpg: brighter top-left triangle
                d = (145 - x * 0.9 - y * 2.4)
                gloss = max(0, min(28, int(d * 0.20))) if d > 0 else 0
                r = 0x09 + gloss
                g = 0x0C + gloss
                b = 0x0F + gloss
                self._bg_main[y * 160 + x] = (r << 16) | (g << 8) | b
                sr, sg, sb = max(6, r - 2), max(8, g - 2), max(10, b - 2)
                self._bg_sub[y * 160 + x] = (sr << 16) | (sg << 8) | sb
        self._fg_main = 0x0042EAFF  # crisp EVGA cyan (2x2 center)
        self._fg_sub = 0x0030C2D6   # subtle uniform dot-matrix edge

        self._bands_key = None
        self._evga_hwnd = 0
        self._evga_pid = 0
        self._evga_proc = None
        self._e6_hwnd = 0
        self._prec_hwnd = 0
        self._screen_hwnds = []
        self._last_rect = None
        self.visible = False

        hinst = kernel32.GetModuleHandleW(None)

        @WNDPROC
        def _prev_wndproc(hwnd, msg, wparam, lparam):
            if msg == 0x000F:  # WM_PAINT
                ps = PAINTSTRUCT()
                hdc = user32.BeginPaint(hwnd, ctypes.byref(ps))
                if hdc:
                    rc = wintypes.RECT()
                    user32.GetClientRect(hwnd, ctypes.byref(rc))
                    gdi32.SetStretchBltMode(hdc, 4)  # HALFTONE for crisp uniform thin lines
                    gdi32.SetBrushOrgEx(hdc, 0, 0, None)
                    gdi32.StretchDIBits(
                        hdc, 0, 0, rc.right, rc.bottom,
                        0, 0, self.pw, self.ph,
                        ctypes.byref(self.pixels), ctypes.byref(self.bmi),
                        0, 0x00CC0020,
                    )
                user32.EndPaint(hwnd, ctypes.byref(ps))
                return 0
            elif msg == 0x0014:  # WM_ERASEBKGND
                return 1
            return user32.DefWindowProcW(hwnd, msg, wparam, lparam)

        self._wndproc_ref = _prev_wndproc
        wc = WNDCLASSEXW()
        wc.cbSize = ctypes.sizeof(WNDCLASSEXW)
        wc.lpfnWndProc = _prev_wndproc
        wc.hInstance = hinst
        wc.lpszClassName = 'Z10LcdPreviewCls'
        user32.RegisterClassExW(ctypes.byref(wc))
        # WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT = 0x080000A0, WS_POPUP = 0x80000000
        self.hwnd = user32.CreateWindowExW(
            0x080000A0, 'Z10LcdPreviewCls', '', 0x80000000,
            0, 0, 10, 10, None, None, hinst, None,
        )

    def _close_proc(self):
        if self._evga_proc:
            kernel32.CloseHandle(self._evga_proc)
            self._evga_proc = None

    def _cache_evga_children(self, hwnd_evga):
        self._close_proc()
        self._evga_hwnd = hwnd_evga
        pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd_evga, ctypes.byref(pid))
        self._evga_pid = pid.value
        if self._evga_pid:
            self._evga_proc = kernel32.OpenProcess(0x0010, False, self._evga_pid) or None

        cr = wintypes.RECT()
        user32.GetClientRect(hwnd_evga, ctypes.byref(cr))
        pt = wintypes.POINT(0, 0)
        user32.ClientToScreen(hwnd_evga, ctypes.byref(pt))
        sx = (cr.right / 940.0) if cr.right > 0 else 1.0
        sy = (cr.bottom / 521.0) if cr.bottom > 0 else 1.0

        self._e6_hwnd = 0
        self._prec_hwnd = 0
        self._screen_hwnds = []

        def _enum_cb(ch, _lp):
            r = wintypes.RECT()
            user32.GetWindowRect(ch, ctypes.byref(r))
            lx = (r.left - pt.x) / sx
            ly = (r.top - pt.y) / sy
            if 485 <= lx <= 515 and 412 <= ly <= 435:
                self._e6_hwnd = ch
            elif 208 <= lx <= 235 and 224 <= ly <= 240:
                self._prec_hwnd = ch
            elif 305 <= lx <= 660 and 330 <= ly <= 410:
                self._screen_hwnds.append(ch)
            return True

        cb = EnumChildProc(_enum_cb)
        user32.EnumChildWindows(hwnd_evga, cb, 0)

    def _read_evga_precision_active(self):
        if not self._evga_proc:
            return None
        prof = ctypes.c_uint32()
        flag = ctypes.c_uint32()
        rd = ctypes.c_size_t()
        if not kernel32.ReadProcessMemory(self._evga_proc, ctypes.c_void_p(0x0069F3A0), ctypes.byref(prof), 4, ctypes.byref(rd)):
            return None
        if prof.value >= 5:
            return None
        addr = 0x0069F6BC + prof.value * 0x1F474
        if not kernel32.ReadProcessMemory(self._evga_proc, ctypes.c_void_p(addr), ctypes.byref(flag), 4, ctypes.byref(rd)):
            return None
        return bool(flag.value)

    def _update_pixels(self, bands):
        key = tuple(bytes(b) for b in bands)
        if key == self._bands_key:
            return False
        self._bands_key = key
        px = self.pixels
        bg_m, bg_s = self._bg_main, self._bg_sub
        fg_m, fg_s = self._fg_main, self._fg_sub
        for y in range(32):
            band = bands[y >> 3]
            bit_mask = 1 << (7 - (y & 7))
            row0 = (y * 3) * 480
            row1 = row0 + 480
            row2 = row1 + 480
            src_row = y * 160
            for x in range(160):
                idx = src_row + x
                dx = x * 3
                if band[x] & bit_mask:
                    px[row0 + dx] = fg_m
                    px[row0 + dx + 1] = fg_m
                    px[row0 + dx + 2] = fg_s
                    px[row1 + dx] = fg_m
                    px[row1 + dx + 1] = fg_m
                    px[row1 + dx + 2] = fg_s
                    px[row2 + dx] = fg_s
                    px[row2 + dx + 1] = fg_s
                    px[row2 + dx + 2] = fg_s
                else:
                    bm = bg_m[idx]
                    bs = bg_s[idx]
                    px[row0 + dx] = bm
                    px[row0 + dx + 1] = bm
                    px[row0 + dx + 2] = bm
                    px[row1 + dx] = bm
                    px[row1 + dx + 1] = bm
                    px[row1 + dx + 2] = bs
                    px[row2 + dx] = bs
                    px[row2 + dx + 1] = bs
                    px[row2 + dx + 2] = bs
        return True

    def hide(self):
        if self.visible and self.hwnd:
            user32.ShowWindow(self.hwnd, 0)
            self.visible = False
            self._last_rect = None

    def sync(self, bands):
        if not self.hwnd:
            return False
        hwnd_evga = user32.FindWindowW('#32770', 'EVGA Unleash Keyboard Tuning Utility')
        if not hwnd_evga or not user32.IsWindowVisible(hwnd_evga) or user32.IsIconic(hwnd_evga):
            if hwnd_evga != self._evga_hwnd:
                self._evga_hwnd = 0
                self._close_proc()
            self.hide()
            return bool(hwnd_evga)

        if hwnd_evga != self._evga_hwnd or (not self._e6_hwnd and not self._prec_hwnd):
            self._cache_evga_children(hwnd_evga)

        tab_vis = (
            (self._e6_hwnd and user32.IsWindowVisible(self._e6_hwnd))
            or (self._prec_hwnd and user32.IsWindowVisible(self._prec_hwnd))
        )
        if not tab_vis:
            self.hide()
            return True

        prec = self._read_evga_precision_active()
        if prec is None:
            prec = not any(user32.IsWindowVisible(ch) for ch in self._screen_hwnds)
        if not prec:
            self.hide()
            return True

        cr = wintypes.RECT()
        user32.GetClientRect(hwnd_evga, ctypes.byref(cr))
        if cr.right <= 0 or cr.bottom <= 0:
            self.hide()
            return True
        pt = wintypes.POINT(0, 0)
        user32.ClientToScreen(hwnd_evga, ctypes.byref(pt))
        sx, sy = cr.right / 940.0, cr.bottom / 521.0
        x = pt.x + int(round(315 * sx))
        y = pt.y + int(round(337 * sy))
        w = max(80, int(round(376 * sx)))
        h = max(16, int(round(72 * sy)))
        rect_t = (x, y, w, h)

        dirty = self._update_pixels(bands)
        prev_win = user32.GetWindow(hwnd_evga, 3)  # GW_HWNDPREV
        need_pos = (not self.visible) or (rect_t != self._last_rect) or (prev_win != self.hwnd)
        if need_pos:
            insert_after = prev_win if (prev_win and prev_win != self.hwnd) else 0
            user32.SetWindowPos(self.hwnd, insert_after, x, y, w, h, 0x0010 | 0x0040)
            self.visible = True
            self._last_rect = rect_t
            dirty = True
        if dirty:
            user32.InvalidateRect(self.hwnd, None, False)
        return True

    def close(self):
        self.hide()
        self._close_proc()
        if self.hwnd:
            user32.DestroyWindow(self.hwnd)
            self.hwnd = None


def pump_messages():
    msg = wintypes.MSG()
    while user32.PeekMessageW(ctypes.byref(msg), None, 0, 0, 1):
        user32.TranslateMessage(ctypes.byref(msg))
        user32.DispatchMessageW(ctypes.byref(msg))


def run_daemon():
    prev_ev = kernel32.OpenEventW(0x0002, False, 'Local\\Z10OptimizadoStopEvent')
    if prev_ev:
        kernel32.SetEvent(prev_ev)
        kernel32.CloseHandle(prev_ev)
        for _ in range(25):
            time.sleep(0.1)
            m_test = kernel32.CreateMutexW(None, False, 'Local\\Z10OptimizadoLcdMutex')
            already = (ctypes.get_last_error() == 183)
            if not already:
                mutex = m_test
                break
            if m_test:
                kernel32.CloseHandle(m_test)
        else:
            return
    else:
        mutex = kernel32.CreateMutexW(None, False, 'Local\\Z10OptimizadoLcdMutex')
        if ctypes.get_last_error() == 183:
            return

    stop_event = kernel32.CreateEventW(None, True, False, 'Local\\Z10OptimizadoStopEvent')
    if stop_event:
        kernel32.ResetEvent(stop_event)
    cfg = load_config()
    state = {
        'running': True,
        'force_refresh': False,
        'style': cfg['style'],
        'auto_game': cfg['auto_game'],
        'game_style': cfg['game_style'],
    }
    hwnd, _wndproc_ref, hicon, nid = create_window_and_tray(state)
    preview = EvgaLcdPreview()
    canvas = Z10Canvas()
    cpu_ram = CpuRamReader()
    gpu = GpuReader()
    net = NetReader()
    game_det = AutoGameDetector()
    macro_runner = Z10MacroRunner(stop_event)
    macro_runner.start()
    handle = open_z10_lcd()
    prev_bands = None
    last_tick = time.time()
    last_gpu_read = 0.0
    gpu_u, gpu_t = gpu.read()
    rx_kbps, tx_kbps = net.read()
    cpu_hist = deque([0] * 40, maxlen=40)
    gpu_hist = deque([gpu_u] * 40, maxlen=40)
    net_hist = deque([0.0] * 52, maxlen=52)
    last_eff_style = state['style']
    _remove_hid_autostart()
    time.sleep(0.2)

    try:
        while state['running'] and kernel32.WaitForSingleObject(stop_event, 0) != 0:
            pump_messages()
            if not state['running'] or kernel32.WaitForSingleObject(stop_event, 0) == 0:
                break
            now_ts = time.time()
            woke_up = (now_ts - last_tick) > 5.0
            last_tick = now_ts
            _sync_hid_lifecycle()

            in_game = state['auto_game'] and game_det.is_fullscreen_game()
            eff_style = state['game_style'] if in_game else state['style']
            style_changed = (eff_style != last_eff_style)
            last_eff_style = eff_style

            if handle is None:
                handle = open_z10_lcd()
                prev_bands = None
                if handle is None:
                    bands_p = render_frame_bands(
                        canvas, 0, 0, gpu_u, gpu_t, datetime.datetime.now(),
                        style=eff_style, cpu_hist=cpu_hist, gpu_hist=gpu_hist,
                        net_hist=net_hist, ram_gb=cpu_ram.last_ram_gb,
                        rx_kbps=rx_kbps, tx_kbps=tx_kbps,
                    )
                    preview.sync(bands_p)
                    time.sleep(1.0)
                    continue

            cpu, ram = cpu_ram.read()
            if now_ts - last_gpu_read >= 0.9 or prev_bands is None:
                gpu_u, gpu_t = gpu.read()
                last_gpu_read = now_ts
            rx_kbps, tx_kbps = net.read()
            cpu_hist.append(cpu)
            gpu_hist.append(gpu_u)
            net_hist.append(rx_kbps + tx_kbps)

            bands = render_frame_bands(
                canvas, cpu, ram, gpu_u, gpu_t, datetime.datetime.now(),
                style=eff_style, cpu_hist=cpu_hist, gpu_hist=gpu_hist,
                net_hist=net_hist, ram_gb=cpu_ram.last_ram_gb,
                rx_kbps=rx_kbps, tx_kbps=tx_kbps,
            )
            preview.sync(bands)
            force = (prev_bands is None or woke_up or state['force_refresh'] or style_changed)
            state['force_refresh'] = False
            try:
                if style_changed and prev_bands is not None:
                    prev_bands = play_style_transition(handle, prev_bands, bands, preview=preview, pump_fn=pump_messages)
                else:
                    prev_bands = send_bands_to_lcd(handle, bands, prev_bands, force=force)
            except OSError:
                kernel32.CloseHandle(handle)
                handle = None
                prev_bands = None
                time.sleep(1.5)
                continue

            rem = (1.0 - (time.time() % 1.0)) + 0.05
            if rem < 0.2:
                rem = 0.2
            end_sleep = time.time() + rem
            while state['running'] and time.time() < end_sleep:
                if kernel32.WaitForSingleObject(stop_event, 0) == 0:
                    state['running'] = False
                    break
                evga_open = preview.sync(bands)
                pump_messages()
                if state['force_refresh']:
                    break
                step_dt = 0.03 if (preview.visible or evga_open) else 0.12
                time.sleep(min(step_dt, max(0.01, end_sleep - time.time())))
    except KeyboardInterrupt:
        pass
    except Exception:
        try:
            import traceback
            with open(os.path.join(LCD_DIR, 'z10_lcd.log'), 'a', encoding='utf-8') as lf:
                lf.write(datetime.datetime.now().isoformat() + '\n' + traceback.format_exc() + '\n')
        except Exception:
            pass
    finally:
        macro_runner.stop()
        preview.close()
        if nid is not None:
            shell32.Shell_NotifyIconW(2, ctypes.byref(nid))
        if hicon:
            user32.DestroyIcon(hicon)
        if handle is not None:
            kernel32.CloseHandle(handle)
        gpu.close()
        if hwnd:
            user32.DestroyWindow(hwnd)
        if stop_event:
            kernel32.CloseHandle(stop_event)
        if mutex:
            kernel32.CloseHandle(mutex)


if __name__ == '__main__':
    try:
        if '--open-ui' in sys.argv:
            open_unified_app()
        elif '--once' in sys.argv:
            cfg = load_config()
            st = cfg['style']
            for a in sys.argv[1:]:
                if a.startswith('--style='):
                    k = a.split('=', 1)[1]
                    if k in STYLE_NAMES:
                        st = k
            canvas = Z10Canvas()
            cr = CpuRamReader()
            gpu = GpuReader()
            net = NetReader()
            net.read()
            time.sleep(0.25)
            cpu, ram = cr.read()
            gpu_u, gpu_t = gpu.read()
            rx_kbps, tx_kbps = net.read()
            h = open_z10_lcd()
            if not h:
                sys.exit(1)
            try:
                bands = render_frame_bands(
                    canvas, cpu, ram, gpu_u, gpu_t, datetime.datetime.now(),
                    style=st, cpu_hist=[12, 18, 15, 22, 34, 28, cpu],
                    gpu_hist=[5, 8, 12, 10, 16, gpu_u],
                    net_hist=[120, 480, 950, 620, 310, rx_kbps + tx_kbps],
                    ram_gb=cr.last_ram_gb, rx_kbps=rx_kbps, tx_kbps=tx_kbps,
                )
                send_bands_to_lcd(h, bands, None, force=True)
                print(f"OK once ({st}): CPU={cpu}% GPU={gpu_t}C ({gpu_u}%) RAM={ram}% ({cr.last_ram_gb:.1f}G) NET={rx_kbps:.1f}/{tx_kbps:.1f}K")
            finally:
                kernel32.CloseHandle(h)
                gpu.close()
        else:
            run_daemon()
    except Exception:
        import traceback
        try:
            with open(os.path.join(LCD_DIR, 'z10_lcd_error.log'), 'w', encoding='utf-8') as ef:
                ef.write(traceback.format_exc())
        except Exception:
            pass
