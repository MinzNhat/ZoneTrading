//! A small PDF writer for text documents: A4 pages of headings, paragraphs and code lines in
//! one embedded TrueType font, so any language the font covers reads and copies correctly
//! (each glyph carries its character, which text tools and AI readers extract).
mod font;

pub use font::Font;
use std::collections::BTreeMap;

const PAGE_WIDTH: f64 = 595.28;
const PAGE_HEIGHT: f64 = 841.89;
const MARGIN: f64 = 50.0;
const FOOTER: f64 = 30.0;

/// What a line of the document is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    /// The document's title, 20 pt.
    Title,
    /// A section heading, 15 pt.
    Heading,
    /// A sub-heading, 11.5 pt.
    Subheading,
    /// Body text, 10 pt.
    Text,
    /// Grey body text, 10 pt.
    Muted,
    /// Code, 8.8 pt.
    Code,
}

impl Style {
    fn size(self) -> f64 {
        match self {
            Self::Title => 20.0,
            Self::Heading => 15.0,
            Self::Subheading => 11.5,
            Self::Text | Self::Muted => 10.0,
            Self::Code => 8.8,
        }
    }

    fn colour(self) -> &'static str {
        match self {
            Self::Title | Self::Heading => "0.04 0.27 0.62",
            Self::Subheading => "0.12 0.12 0.14",
            Self::Text => "0.16 0.16 0.18",
            Self::Muted => "0.42 0.42 0.46",
            Self::Code => "0.10 0.26 0.20",
        }
    }

    /// Room above a block of this style.
    fn before(self) -> f64 {
        match self {
            Self::Title => 0.0,
            Self::Heading => 16.0,
            Self::Subheading => 9.0,
            Self::Text | Self::Muted => 4.0,
            Self::Code => 1.0,
        }
    }

    fn indent(self) -> f64 {
        match self {
            Self::Code => 12.0,
            _ => 0.0,
        }
    }
}

/// A PDF being written, page by page.
pub struct Document {
    font: Font,
    title: String,
    pages: Vec<String>,
    page: String,
    /// The top of the next line, from the page's bottom.
    y: f64,
    /// Glyphs used, with the character each shows.
    used: BTreeMap<u16, char>,
    /// A heading starts a new page when less than this is left below it.
    keep: f64,
}

impl Document {
    /// An empty document with this font and title.
    pub fn new(font: Font, title: &str) -> Self {
        Self {
            font,
            title: title.to_string(),
            pages: Vec::new(),
            page: String::new(),
            y: PAGE_HEIGHT - MARGIN,
            used: BTreeMap::new(),
            keep: 80.0,
        }
    }

    fn new_page(&mut self) {
        self.pages.push(std::mem::take(&mut self.page));
        self.y = PAGE_HEIGHT - MARGIN;
    }

    fn hex(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len() * 4 + 2);
        out.push('<');
        for c in text.chars() {
            let glyph = self.font.glyph(c);
            self.used.entry(glyph).or_insert(c);
            out.push_str(&format!("{glyph:04X}"));
        }
        out.push('>');
        out
    }

    fn put(&mut self, x: f64, y: f64, size: f64, colour: &str, text: &str) {
        let hex = self.hex(text);
        self.page.push_str(&format!(
            "BT {colour} rg /F1 {size:.2} Tf {x:.2} {y:.2} Td {hex} Tj ET\n"
        ));
    }

    /// Lines of at most `wide` points, broken at spaces (or anywhere inside a long word).
    fn wrap(&self, text: &str, size: f64, wide: f64) -> Vec<String> {
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split(' ') {
                let joined = if line.is_empty() {
                    word.to_string()
                } else {
                    format!("{line} {word}")
                };
                if self.font.width(&joined, size) <= wide {
                    line = joined;
                    continue;
                }
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                let mut piece = String::new();
                for c in word.chars() {
                    piece.push(c);
                    if self.font.width(&piece, size) > wide {
                        piece.pop();
                        lines.push(std::mem::take(&mut piece));
                        piece.push(c);
                    }
                }
                line = piece;
            }
            lines.push(line);
        }
        lines
    }

    /// Adds text in a style, on as many lines and pages as it needs.
    pub fn add(&mut self, style: Style, text: &str) {
        let size = style.size();
        let leading = size * 1.42;
        let indent = style.indent();
        let wide = PAGE_WIDTH - 2.0 * MARGIN - indent;
        let lines = self.wrap(text, size, wide);
        let headed = matches!(style, Style::Heading | Style::Subheading);
        let need = style.before() + leading + if headed { self.keep } else { 0.0 };
        if self.y - need < MARGIN + FOOTER && !self.page.is_empty() {
            self.new_page();
        } else if !self.page.is_empty() {
            self.y -= style.before();
        }
        for line in lines {
            if self.y - leading < MARGIN + FOOTER {
                self.new_page();
            }
            self.y -= leading;
            self.put(
                MARGIN + indent,
                self.y + size * 0.25,
                size,
                style.colour(),
                &line,
            );
        }
        if style == Style::Heading {
            let y = self.y - 3.0;
            let right = PAGE_WIDTH - MARGIN;
            self.page.push_str(&format!(
                "0.82 0.85 0.9 RG 0.6 w {MARGIN:.2} {y:.2} m {right:.2} {y:.2} l S\n"
            ));
            self.y -= 5.0;
        }
    }

    /// Starts the next text on a new page.
    pub fn page_break(&mut self) {
        if !self.page.is_empty() {
            self.new_page();
        }
    }

    fn utf16(text: &str) -> String {
        let mut out = String::from("<FEFF");
        for unit in text.encode_utf16() {
            out.push_str(&format!("{unit:04X}"));
        }
        out.push('>');
        out
    }

    /// The document as the bytes of a PDF file, with page numbers `{n} / {total}`.
    pub fn finish(mut self, page_word: &str) -> Vec<u8> {
        if !self.page.is_empty() || self.pages.is_empty() {
            self.pages.push(std::mem::take(&mut self.page));
        }
        let total = self.pages.len();
        let mut contents = Vec::with_capacity(total);
        for (at, page) in std::mem::take(&mut self.pages).into_iter().enumerate() {
            let number = format!("{page_word} {} / {total}", at + 1);
            let width = self.font.width(&number, 8.0);
            let hex = self.hex(&number);
            let x = (PAGE_WIDTH - width) / 2.0;
            contents.push(format!(
                "{page}BT 0.55 0.55 0.6 rg /F1 8 Tf {x:.2} {FOOTER:.2} Td {hex} Tj ET\n"
            ));
        }
        let mut objects: Vec<Vec<u8>> = Vec::new();
        // 1 catalog, 2 pages, 3 font, 4 cid font, 5 descriptor, 6 font file, 7 to-unicode,
        // 8 info, then a page and its content for each page.
        let kids: Vec<String> = (0..total).map(|i| format!("{} 0 R", 9 + 2 * i)).collect();
        objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
        objects.push(
            format!(
                "<< /Type /Pages /Kids [{}] /Count {total} >>",
                kids.join(" ")
            )
            .into_bytes(),
        );
        let name = "IBMPlexSans-Text";
        objects.push(
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H \
                 /DescendantFonts [4 0 R] /ToUnicode 7 0 R >>"
            )
            .into_bytes(),
        );
        let widths: Vec<String> = self
            .used
            .keys()
            .map(|glyph| format!("{glyph} [{}]", self.font.advance(*glyph).round()))
            .collect();
        objects.push(
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
                 /FontDescriptor 5 0 R /CIDToGIDMap /Identity /DW 500 /W [{}] >>",
                widths.join(" ")
            )
            .into_bytes(),
        );
        let f = &self.font;
        let bbox = f.bbox.map(|v| f.scaled(v));
        objects.push(
            format!(
                "<< /Type /FontDescriptor /FontName /{name} /Flags 32 \
                 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} \
                 /CapHeight {} /StemV 80 /FontFile2 6 0 R >>",
                bbox[0],
                bbox[1],
                bbox[2],
                bbox[3],
                f.scaled(f.ascent),
                f.scaled(f.descent),
                f.scaled(f.cap_height)
            )
            .into_bytes(),
        );
        objects.push(stream(&format!("/Length1 {}", f.bytes.len()), f.bytes));
        objects.push(stream("", self.to_unicode().as_bytes()));
        objects.push(
            format!(
                "<< /Title {} /Producer (ZoneTrading) >>",
                Self::utf16(&self.title)
            )
            .into_bytes(),
        );
        for (at, content) in contents.iter().enumerate() {
            objects.push(
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH} {PAGE_HEIGHT}] \
                     /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
                    10 + 2 * at
                )
                .into_bytes(),
            );
            objects.push(stream("", content.as_bytes()));
        }
        let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::with_capacity(objects.len());
        for (at, object) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", at + 1).as_bytes());
            out.extend_from_slice(object);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R /Info 8 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        out
    }

    /// Which character each used glyph shows, so the text can be copied and read.
    fn to_unicode(&self) -> String {
        let mut out = String::from(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
             /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
             /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
             1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
        );
        let pairs: Vec<(&u16, &char)> = self.used.iter().filter(|(g, _)| **g != 0).collect();
        for chunk in pairs.chunks(100) {
            out.push_str(&format!("{} beginbfchar\n", chunk.len()));
            for (glyph, c) in chunk {
                let mut units = [0u16; 2];
                let hex: String = c
                    .encode_utf16(&mut units)
                    .iter()
                    .map(|u| format!("{u:04X}"))
                    .collect();
                out.push_str(&format!("<{glyph:04X}> <{hex}>\n"));
            }
            out.push_str("endbfchar\n");
        }
        out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        out
    }
}

fn stream(extra: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< /Length {} {extra} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::{Document, Font, Style};

    const PLEX: &[u8] = include_bytes!(
        "../../../../third_party/makepad/sdk/widgets/resources/IBMPlexSans-Text.ttf"
    );

    #[test]
    fn vietnamese_text_finds_its_glyphs() {
        let font = Font::parse(PLEX).expect("font");
        for c in "Tiếng Việt ươđ ạảấ".chars() {
            assert!(c == ' ' || font.glyph(c) != 0, "{c}");
        }
        assert!(font.width("Pine", 10.0) > 10.0);
    }

    #[test]
    fn a_document_has_pages_cross_references_and_copyable_text() {
        let mut doc = Document::new(Font::parse(PLEX).unwrap(), "Tài liệu Pine");
        doc.add(Style::Title, "Tài liệu Pine");
        for at in 0..120 {
            doc.add(Style::Heading, &format!("Mục {at}"));
            doc.add(
                Style::Text,
                "Hàm ta.sma tính trung bình động đơn giản của nguồn dữ liệu trước đó.",
            );
            doc.add(Style::Code, "ta.sma(source, length)");
        }
        let bytes = doc.finish("Trang");
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/Count "));
        let pages: usize = text
            .split("/Count ")
            .nth(1)
            .and_then(|rest| rest.split(' ').next())
            .and_then(|n| n.parse().ok())
            .unwrap();
        assert!(pages > 5, "{pages}");
        // Every cross reference points at its object.
        let xref = text.rfind("xref\n").unwrap();
        let entries: Vec<&str> = text[xref..]
            .lines()
            .skip(3)
            .take_while(|l| l.ends_with(" n "))
            .collect();
        for (at, entry) in entries.iter().enumerate() {
            let offset: usize = entry[..10].parse().unwrap();
            let head = format!("{} 0 obj", at + 1);
            assert_eq!(&bytes[offset..offset + head.len()], head.as_bytes());
        }
        // 'ư' and 'ệ' can be copied out.
        assert!(text.contains("<01B0>") && text.contains("<1EC7>"));
    }
}
