//! What a PDF needs from a TrueType font: the glyph of each character, how wide glyphs are
//! and the font's measures. The font itself is embedded whole.

/// A range of characters `(first, last, format, delta, at)`: format 4 segments read by
/// delta or a glyph array; format 12 groups by the first glyph.
type Range = (u32, u32, u16, i32, u32);

/// A TrueType font read for embedding in a PDF.
pub struct Font {
    /// The whole font file.
    pub bytes: &'static [u8],
    /// Font units per em.
    pub units: f64,
    /// Ascent, in font units.
    pub ascent: i16,
    /// Descent, in font units (negative).
    pub descent: i16,
    /// Height of capital letters, in font units.
    pub cap_height: i16,
    /// Bounding box of all glyphs: left, bottom, right, top, in font units.
    pub bbox: [i16; 4],
    advances: Vec<u16>,
    map: Vec<Range>,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*b.get(at)?, *b.get(at + 1)?]))
}

fn i16_at(b: &[u8], at: usize) -> Option<i16> {
    u16_at(b, at).map(|v| v as i16)
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes([
        *b.get(at)?,
        *b.get(at + 1)?,
        *b.get(at + 2)?,
        *b.get(at + 3)?,
    ]))
}

fn table(b: &[u8], tag: &[u8; 4]) -> Option<usize> {
    let count = u16_at(b, 4)? as usize;
    (0..count).find_map(|i| {
        let at = 12 + 16 * i;
        (b.get(at..at + 4)? == tag).then(|| u32_at(b, at + 8).map(|off| off as usize))?
    })
}

impl Font {
    /// Reads the tables a PDF needs; `None` when one is missing or broken.
    pub fn parse(bytes: &'static [u8]) -> Option<Font> {
        let head = table(bytes, b"head")?;
        let hhea = table(bytes, b"hhea")?;
        let hmtx = table(bytes, b"hmtx")?;
        let maxp = table(bytes, b"maxp")?;
        let units = u16_at(bytes, head + 18)? as f64;
        let bbox = [
            i16_at(bytes, head + 36)?,
            i16_at(bytes, head + 38)?,
            i16_at(bytes, head + 40)?,
            i16_at(bytes, head + 42)?,
        ];
        let ascent = i16_at(bytes, hhea + 4)?;
        let descent = i16_at(bytes, hhea + 6)?;
        let metrics = u16_at(bytes, hhea + 34)? as usize;
        let glyphs = u16_at(bytes, maxp + 4)? as usize;
        let mut advances = Vec::with_capacity(glyphs);
        for g in 0..glyphs {
            let at = hmtx + 4 * g.min(metrics.saturating_sub(1));
            advances.push(u16_at(bytes, at)?);
        }
        let cap_height = table(bytes, b"OS/2")
            .and_then(|os2| {
                let version = u16_at(bytes, os2)?;
                (version >= 2).then(|| i16_at(bytes, os2 + 88))?
            })
            .unwrap_or(ascent);
        let map = Self::cmap(bytes)?;
        Some(Font {
            bytes,
            units,
            ascent,
            descent,
            cap_height,
            bbox,
            advances,
            map,
        })
    }

    fn cmap(b: &[u8]) -> Option<Vec<Range>> {
        let cmap = table(b, b"cmap")?;
        let count = u16_at(b, cmap + 2)? as usize;
        let mut best: Option<(usize, u16)> = None;
        for i in 0..count {
            let at = cmap + 4 + 8 * i;
            let (platform, encoding) = (u16_at(b, at)?, u16_at(b, at + 2)?);
            let sub = cmap + u32_at(b, at + 4)? as usize;
            let format = u16_at(b, sub)?;
            let unicode = platform == 0 || (platform == 3 && (encoding == 1 || encoding == 10));
            if unicode && (format == 12 || (format == 4 && best.is_none_or(|(_, f)| f != 12))) {
                best = Some((sub, format));
            }
        }
        let (sub, format) = best?;
        let mut out = Vec::new();
        if format == 12 {
            let groups = u32_at(b, sub + 12)? as usize;
            for g in 0..groups {
                let at = sub + 16 + 12 * g;
                let (first, last, glyph) = (u32_at(b, at)?, u32_at(b, at + 4)?, u32_at(b, at + 8)?);
                out.push((first, last, 12, glyph as i32, 0));
            }
        } else {
            let segments = u16_at(b, sub + 6)? as usize / 2;
            let ends = sub + 14;
            let starts = ends + 2 * segments + 2;
            let deltas = starts + 2 * segments;
            let offsets = deltas + 2 * segments;
            for s in 0..segments {
                let last = u16_at(b, ends + 2 * s)? as u32;
                let first = u16_at(b, starts + 2 * s)? as u32;
                let delta = i16_at(b, deltas + 2 * s)? as i32;
                let offset = u16_at(b, offsets + 2 * s)? as u32;
                let at = if offset == 0 {
                    0
                } else {
                    (offsets + 2 * s) as u32 + offset
                };
                out.push((first, last, 4, delta, at));
            }
        }
        Some(out)
    }

    /// The glyph of a character; 0 when the font has none.
    pub fn glyph(&self, c: char) -> u16 {
        let code = c as u32;
        let Some(&(first, _, format, delta, at)) = self
            .map
            .iter()
            .find(|(first, last, ..)| code >= *first && code <= *last)
        else {
            return 0;
        };
        if format == 12 {
            return (delta as u32 + code - first) as u16;
        }
        if at == 0 {
            return (code as i32 + delta) as u16;
        }
        let place = at as usize + 2 * (code - first) as usize;
        match u16_at(self.bytes, place) {
            Some(0) | None => 0,
            Some(glyph) => (glyph as i32 + delta) as u16,
        }
    }

    /// A glyph's advance in thousandths of the text size.
    pub fn advance(&self, glyph: u16) -> f64 {
        let units = self.advances.get(glyph as usize).copied().unwrap_or(0);
        units as f64 * 1000.0 / self.units
    }

    /// How wide `text` is at `size` points.
    pub fn width(&self, text: &str, size: f64) -> f64 {
        text.chars()
            .map(|c| self.advance(self.glyph(c)))
            .sum::<f64>()
            * size
            / 1000.0
    }

    /// A measure in thousandths of the text size.
    pub fn scaled(&self, units: i16) -> i32 {
        (units as f64 * 1000.0 / self.units).round() as i32
    }
}
