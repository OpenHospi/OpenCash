// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! OpenCash's house style for the PDFs it writes (`assets/brand/README.md`): Plus Jakarta Sans,
//! cobalt headings, ink text, a ground fill behind a table head and a footer with the page number.

use laravel::prelude::*;
use printpdf::{
    Color, FontId, Line, LineCapStyle, LineJoinStyle, LinePoint, Op, PaintMode, ParsedFont, PdfConformance,
    PdfDocument, PdfFontHandle, Point, Pt, Rect, Rgb, TextItem,
};

const REGULAR: &[u8] = include_bytes!("../assets/brand/fonts/PlusJakartaSans-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../assets/brand/fonts/PlusJakartaSans-Bold.ttf");

// NOTE: assets/brand/tokens.css: cobalt for headings, ink for text, coral only as a fill, the
// ground behind a table head.
pub const COBALT: [u8; 3] = [0x18, 0x38, 0xf0];
pub const CORAL: [u8; 3] = [0xff, 0x6b, 0x4a];
pub const INK: [u8; 3] = [0x0a, 0x10, 0x33];
pub const GROUND: [u8; 3] = [0xec, 0xef, 0xfa];

/// The short and the long side of A4 in points.
pub const A4_SHORT: f32 = 595.28;
pub const A4_LONG: f32 = 841.89;
/// The baseline of the footer and how far above it the footer's rule runs.
const FOOTER: f32 = 40.0;
/// The lowest point text may reach above the footer.
pub const BOTTOM: f32 = 72.0;
pub const LEADING: f32 = 1.45;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Regular,
    Bold,
}

/// A piece of text in one face.
#[derive(Debug)]
pub struct Run(pub Face, pub String);

/// The pieces of one word, which may change face, and its width.
#[derive(Clone, Debug)]
pub struct Word {
    parts: Vec<(Face, String)>,
    width: f32,
}

/// A text block's lines at one size and leading, for one width.
pub struct Text {
    pub lines: Vec<Vec<Word>>,
    pub size: f32,
    pub leading: f32,
}

impl Text {
    pub fn height(&self) -> f32 {
        self.lines.len() as f32 * self.leading
    }
}

/// The two faces of Plus Jakarta Sans, embedded in one document.
pub struct Type {
    fonts: [ParsedFont; 2],
    ids: [FontId; 2],
}

impl Type {
    /// Embeds the regular and the bold face in `document`.
    ///
    /// # Errors
    ///
    /// Returns a `500` when a font in `assets/brand/fonts/` does not parse.
    pub fn new(document: &mut PdfDocument) -> laravel::Result<Self> {
        let regular = ParsedFont::from_bytes(REGULAR, 0, &mut Vec::new()).or_abort(500)?;
        let bold = ParsedFont::from_bytes(BOLD, 0, &mut Vec::new()).or_abort(500)?;
        let ids = [document.add_font(&regular), document.add_font(&bold)];

        Ok(Self {
            fonts: [regular, bold],
            ids,
        })
    }

    /// Returns the width of `text` in `face` at `size` points.
    pub fn measure(&self, face: Face, text: &str, size: f32) -> f32 {
        text.chars().map(|c| self.advance(face, c, size)).sum()
    }

    /// Returns the width of `c` in `face` at `size` points.
    fn advance(&self, face: Face, c: char, size: f32) -> f32 {
        let font = &self.fonts[face as usize];
        let glyph = font.codepoint_to_glyph.get(&u32::from(c)).copied().unwrap_or(0);
        f32::from(font.glyph_widths.get(&glyph).copied().unwrap_or(0)) / f32::from(font.units_per_em) * size
    }

    /// Returns `text` as one line, cut with an ellipsis where it is wider than `width`.
    // NOTE: ASVS 5.0 15.2.2: one pass over the text, so a long cell costs time in its length.
    pub fn line(&self, face: Face, text: &str, size: f32, width: f32) -> Text {
        let room = width - self.advance(face, '…', size);
        let mut used = 0.0;
        let mut fits = 0;
        let mut shown = text.to_owned();
        for (index, c) in text.char_indices() {
            used += self.advance(face, c, size);
            if used <= room {
                fits = index + c.len_utf8();
            }
            if used > width {
                shown = format!("{}…", &text[..fits]);
                break;
            }
        }
        Text {
            lines: vec![vec![Word {
                width: self.measure(face, &shown, size),
                parts: vec![(face, shown)],
            }]],
            size,
            leading: size * LEADING,
        }
    }

    /// Breaks `runs` into lines of at most `width` points at the spaces; a word wider than a line
    /// is cut where it fills one.
    pub fn wrap(&self, runs: &[Run], width: f32, size: f32) -> Text {
        let mut words: Vec<Word> = Vec::new();
        let mut open = false;
        for Run(face, text) in runs {
            for (index, piece) in text.split(' ').enumerate() {
                if index > 0 {
                    open = false;
                }
                if piece.is_empty() {
                    continue;
                }
                let piece_width = self.measure(*face, piece, size);
                match words.last_mut() {
                    Some(word) if open => {
                        word.parts.push((*face, piece.to_owned()));
                        word.width += piece_width;
                    }
                    _ => words.push(Word {
                        parts: vec![(*face, piece.to_owned())],
                        width: piece_width,
                    }),
                }
                open = true;
            }
        }

        let space = self.measure(Face::Regular, " ", size);
        let mut lines: Vec<Vec<Word>> = Vec::new();
        let mut line: Vec<Word> = Vec::new();
        let mut used = 0.0;
        for word in words.into_iter().flat_map(|word| self.cut(word, width, size)) {
            if !line.is_empty() && used + space + word.width > width {
                lines.push(std::mem::take(&mut line));
                used = 0.0;
            }
            used += if line.is_empty() { 0.0 } else { space } + word.width;
            line.push(word);
        }
        if !line.is_empty() {
            lines.push(line);
        }

        Text {
            lines,
            size,
            leading: size * LEADING,
        }
    }

    /// Cuts a word wider than `width`, such as a long URL in a table cell, into pieces that fit.
    fn cut(&self, word: Word, width: f32, size: f32) -> Vec<Word> {
        if word.width <= width {
            return vec![word];
        }
        let mut pieces = Vec::new();
        let mut piece = Word {
            parts: Vec::new(),
            width: 0.0,
        };
        for (face, text) in word.parts {
            for c in text.chars() {
                let glyph = self.measure(face, c.encode_utf8(&mut [0; 4]), size);
                if piece.width + glyph > width && !piece.parts.is_empty() {
                    pieces.push(std::mem::replace(
                        &mut piece,
                        Word {
                            parts: Vec::new(),
                            width: 0.0,
                        },
                    ));
                }
                match piece.parts.last_mut() {
                    Some((last, existing)) if *last == face => existing.push(c),
                    _ => piece.parts.push((face, c.to_string())),
                }
                piece.width += glyph;
            }
        }
        pieces.push(piece);

        pieces
    }

    /// Draws the lines of `text` on `ops` from `x` down from the top `y`, in `color`.
    pub fn draw(&self, ops: &mut Vec<Op>, text: &Text, x: f32, y: f32, color: [u8; 3]) {
        ops.push(Op::SetFillColor { col: rgb(color) });
        for (index, line) in text.lines.iter().enumerate() {
            let baseline = y - index as f32 * text.leading - text.size;
            ops.push(Op::StartTextSection);
            ops.push(Op::SetTextCursor {
                pos: Point {
                    x: Pt(x),
                    y: Pt(baseline),
                },
            });
            let mut current = None;
            for (number, word) in line.iter().enumerate() {
                for (part, (face, piece)) in word.parts.iter().enumerate() {
                    if current != Some(*face) {
                        ops.push(Op::SetFont {
                            font: PdfFontHandle::External(self.ids[*face as usize].clone()),
                            size: Pt(text.size),
                        });
                        current = Some(*face);
                    }
                    let lead = if number > 0 && part == 0 { " " } else { "" };
                    ops.push(Op::ShowText {
                        items: vec![TextItem::Text(format!("{lead}{piece}"))],
                    });
                }
            }
            ops.push(Op::EndTextSection);
        }
    }

    /// Draws each line of `text` on `ops` with its right end at `right`, down from the top `y`.
    pub fn draw_right(&self, ops: &mut Vec<Op>, text: &Text, right: f32, y: f32, color: [u8; 3]) {
        let space = self.measure(Face::Regular, " ", text.size);
        for (index, line) in text.lines.iter().enumerate() {
            let width = line.iter().map(|word| word.width).sum::<f32>() + space * line.len().saturating_sub(1) as f32;
            let one = Text {
                lines: vec![line.clone()],
                size: text.size,
                leading: text.leading,
            };
            self.draw(ops, &one, right - width, y - index as f32 * text.leading, color);
        }
    }

    /// Draws the footer of a page `width` points wide with `side` margins: a rule, `name` on the
    /// left and `number`, such as "Pagina 2 van 5", on the right.
    pub fn footer(&self, ops: &mut Vec<Op>, width: f32, side: f32, name: &str, number: &str) {
        const SIZE: f32 = 8.0;
        ops.extend(stroke(
            &[(side, FOOTER + 14.0), (width - side, FOOTER + 14.0)],
            GROUND,
            0.8,
            LineCapStyle::Butt,
        ));
        let name = self.line(Face::Regular, name, SIZE, (width - 2.0 * side) * 0.75);
        self.draw(ops, &name, side, FOOTER + SIZE, INK);
        let number = self.line(Face::Regular, number, SIZE, width);
        self.draw_right(ops, &number, width - side, FOOTER + SIZE, INK);
    }
}

/// Marks `document` as PDF/A-2b, made by OpenCash now.
// NOTE: ISO 19005-2 (PDF/A-2b), which printpdf 0.13 writes and checks against veraPDF; it writes
// no structure tree, so the file is not tagged (PDF/UA).
pub fn conform(document: &mut PdfDocument) {
    let info = &mut document.metadata.info;
    info.conformance = PdfConformance::A2B_2011_PDF_1_7;
    info.creator = "OpenCash".to_owned();
    info.creation_date = printpdf::OffsetDateTime::now_utc();
    info.modification_date = info.creation_date;
    info.metadata_date = info.creation_date;
}

pub fn rgb([r, g, b]: [u8; 3]) -> Color {
    Color::Rgb(Rgb::new(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        None,
    ))
}

/// Fills a rectangle from its bottom left corner in the current fill colour.
pub fn fill(x: f32, y: f32, width: f32, height: f32) -> Op {
    Op::DrawRectangle {
        rectangle: Rect {
            mode: Some(PaintMode::Fill),
            ..Rect::from_xywh(Pt(x), Pt(y), Pt(width), Pt(height))
        },
    }
}

/// Strokes a line through `points` in `color`.
pub fn stroke(points: &[(f32, f32)], color: [u8; 3], thickness: f32, cap: LineCapStyle) -> [Op; 5] {
    [
        Op::SetOutlineColor { col: rgb(color) },
        Op::SetOutlineThickness { pt: Pt(thickness) },
        Op::SetLineCapStyle { cap },
        Op::SetLineJoinStyle {
            join: LineJoinStyle::Round,
        },
        Op::DrawLine {
            line: Line {
                points: points
                    .iter()
                    .map(|&(x, y)| LinePoint {
                        p: Point { x: Pt(x), y: Pt(y) },
                        bezier: false,
                    })
                    .collect(),
                is_closed: false,
            },
        },
    ]
}

#[cfg(test)]
mod tests;
