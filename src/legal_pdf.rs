// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Lays a legal text of `docs/legal/` out from its Markdown as an A4 PDF in OpenCash's house style
//! (`assets/brand/README.md`): the lockup, Plus Jakarta Sans, cobalt headings and ink text.

use laravel::prelude::*;
use printpdf::{
    Color, FontId, Line, LineCapStyle, LineJoinStyle, LinePoint, Op, PaintMode, ParsedFont, PdfConformance,
    PdfDocument, PdfFontHandle, PdfPage, PdfSaveOptions, Point, Polygon, PolygonRing, Pt, Rect, Rgb, TextItem,
    WindingOrder,
};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

const REGULAR: &[u8] = include_bytes!("../assets/brand/fonts/PlusJakartaSans-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../assets/brand/fonts/PlusJakartaSans-Bold.ttf");
const LOCKUP: &str = include_str!("../assets/brand/opencash-lockup-light.svg");

// NOTE: assets/brand/tokens.css: cobalt for headings, ink for text, coral only as a fill, the
// ground behind a table head and the version line.
const COBALT: [u8; 3] = [0x18, 0x38, 0xf0];
const CORAL: [u8; 3] = [0xff, 0x6b, 0x4a];
const INK: [u8; 3] = [0x0a, 0x10, 0x33];
const GROUND: [u8; 3] = [0xec, 0xef, 0xfa];

/// A4 in points, the side margin, the top of the text and the bottom it stops at.
const WIDTH: f32 = 595.28;
const HEIGHT: f32 = 841.89;
const SIDE: f32 = 62.0;
const TOP: f32 = HEIGHT - 60.0;
const BOTTOM: f32 = 72.0;
const BODY: f32 = 10.0;
const LEADING: f32 = 1.45;
/// How far each level of a list moves its text in.
const INDENT: f32 = 18.0;

/// Writes `markdown` as a PDF whose footer names its title and `version` on every page.
///
/// # Errors
///
/// Returns a `500` when a font in `assets/brand/fonts/` or the lockup does not parse.
pub fn render(markdown: &str, version: &str) -> laravel::Result<Vec<u8>> {
    let blocks = blocks(markdown);
    let title = blocks
        .iter()
        .find_map(|block| match block {
            Block::Heading(1, runs) => Some(plain(runs)),
            _ => None,
        })
        .unwrap_or_default();

    let mut document = PdfDocument::new(&title);
    let regular = ParsedFont::from_bytes(REGULAR, 0, &mut Vec::new()).or_abort(500)?;
    let bold = ParsedFont::from_bytes(BOLD, 0, &mut Vec::new()).or_abort(500)?;
    let ids = [document.add_font(&regular), document.add_font(&bold)];
    let mut writer = Writer {
        fonts: [regular, bold],
        ids,
        pages: Vec::new(),
        ops: lockup().or_abort(500)?,
        y: TOP - 36.0,
        bookmarks: Vec::new(),
    };
    for (index, block) in blocks.iter().enumerate() {
        let table_follows = matches!(blocks.get(index + 1), Some(Block::Table(_)));
        writer.block(block, table_follows);
    }
    writer.footers(&format!("{title} · versie {version}"));

    let info = &mut document.metadata.info;
    // NOTE: ISO 19005-2 (PDF/A-2b), which printpdf 0.13 writes and checks against veraPDF; it
    // writes no structure tree, so the file is not tagged (PDF/UA).
    info.conformance = PdfConformance::A2B_2011_PDF_1_7;
    info.author = "Stichting OpenHospi".to_owned();
    info.creator = "OpenCash".to_owned();
    info.creation_date = printpdf::OffsetDateTime::now_utc();
    info.modification_date = info.creation_date;
    info.metadata_date = info.creation_date;
    for (name, page) in &writer.bookmarks {
        document.add_bookmark(name, *page);
    }
    let pages = writer
        .pages
        .into_iter()
        .map(|ops| PdfPage::new(printpdf::Mm::from(Pt(WIDTH)), printpdf::Mm::from(Pt(HEIGHT)), ops))
        .collect();

    Ok(document
        .with_pages(pages)
        .save(&PdfSaveOptions::default(), &mut Vec::new()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Face {
    Regular,
    Bold,
}

/// A piece of text in one face.
#[derive(Debug)]
struct Run(Face, String);

#[derive(Debug)]
enum Block {
    Heading(u8, Vec<Run>),
    /// Text at a list depth, with the number or bullet of its item when it opens one.
    Paragraph {
        depth: usize,
        marker: Option<String>,
        runs: Vec<Run>,
    },
    Quote(Vec<Run>),
    Rule,
    /// The rows of a table, its head first.
    Table(Vec<Vec<Vec<Run>>>),
}

/// The runs of a heading or a table head, all in bold.
fn bold(runs: &[Run]) -> Vec<Run> {
    runs.iter().map(|Run(_, text)| Run(Face::Bold, text.clone())).collect()
}

fn plain(runs: &[Run]) -> String {
    runs.iter().map(|Run(_, text)| text.as_str()).collect()
}

/// Reads the blocks of `markdown`; HTML such as the SPDX comments is left out.
fn blocks(markdown: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut runs: Vec<Run> = Vec::new();
    let mut face = Face::Regular;
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut marker = None;
    let mut quote = false;
    let mut rows: Vec<Vec<Vec<Run>>> = Vec::new();

    let flush = |blocks: &mut Vec<Block>, runs: &mut Vec<Run>, marker: &mut Option<String>, depth, quote| {
        if runs.is_empty() {
            return;
        }
        let runs = std::mem::take(runs);
        blocks.push(if quote {
            Block::Quote(runs)
        } else {
            Block::Paragraph {
                depth,
                marker: marker.take(),
                runs,
            }
        });
    };
    for event in Parser::new_ext(markdown, Options::ENABLE_TABLES) {
        match event {
            Event::Start(Tag::Strong) => face = Face::Bold,
            Event::End(TagEnd::Strong) => face = Face::Regular,
            Event::Text(text) | Event::Code(text) => match runs.last_mut() {
                Some(Run(last, existing)) if *last == face => existing.push_str(&text),
                _ => runs.push(Run(face, text.into_string())),
            },
            Event::SoftBreak | Event::HardBreak => runs.push(Run(face, " ".to_owned())),
            Event::Start(Tag::BlockQuote(_)) => quote = true,
            Event::End(TagEnd::BlockQuote(_)) => quote = false,
            Event::Start(Tag::List(start)) => {
                flush(&mut blocks, &mut runs, &mut marker, lists.len(), quote);
                lists.push(start);
            }
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                marker = Some(match lists.last_mut() {
                    Some(Some(number)) => {
                        *number += 1;
                        format!("{}.", *number - 1)
                    }
                    _ => "•".to_owned(),
                });
            }
            Event::End(TagEnd::Paragraph | TagEnd::Item) => {
                flush(&mut blocks, &mut runs, &mut marker, lists.len(), quote);
            }
            Event::End(TagEnd::Heading(level)) => {
                let level = match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    _ => 3,
                };
                blocks.push(Block::Heading(level, std::mem::take(&mut runs)));
            }
            Event::Rule => blocks.push(Block::Rule),
            Event::Start(Tag::TableHead | Tag::TableRow) => rows.push(Vec::new()),
            Event::End(TagEnd::TableCell) => {
                if let Some(row) = rows.last_mut() {
                    row.push(std::mem::take(&mut runs));
                }
            }
            Event::End(TagEnd::Table) => blocks.push(Block::Table(std::mem::take(&mut rows))),
            _ => {}
        }
    }

    blocks
}

/// The pieces of one word, which may change face, and its width.
#[derive(Clone, Debug)]
struct Word {
    parts: Vec<(Face, String)>,
    width: f32,
}

/// A text block's lines at one size and leading, for one width.
struct Text {
    lines: Vec<Vec<Word>>,
    size: f32,
    leading: f32,
}

impl Text {
    fn height(&self) -> f32 {
        self.lines.len() as f32 * self.leading
    }
}

struct Writer {
    fonts: [ParsedFont; 2],
    ids: [FontId; 2],
    pages: Vec<Vec<Op>>,
    ops: Vec<Op>,
    /// The top of the next line, from the bottom of the page.
    y: f32,
    bookmarks: Vec<(String, usize)>,
}

impl Writer {
    fn font(&self, face: Face) -> &ParsedFont {
        &self.fonts[face as usize]
    }

    fn measure(&self, face: Face, text: &str, size: f32) -> f32 {
        let font = self.font(face);
        let units: u32 = text
            .chars()
            .map(|c| {
                let glyph = font.codepoint_to_glyph.get(&u32::from(c)).copied().unwrap_or(0);
                u32::from(font.glyph_widths.get(&glyph).copied().unwrap_or(0))
            })
            .sum();
        units as f32 / f32::from(font.units_per_em) * size
    }

    /// Breaks `runs` into lines of at most `width` points at the spaces; a word wider than a line
    /// is cut where it fills one.
    fn wrap(&self, runs: &[Run], width: f32, size: f32) -> Text {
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

    /// Draws the lines of `text` from `x` down from the top `y`, in `color`.
    fn draw(&mut self, text: &Text, x: f32, y: f32, color: [u8; 3]) {
        let space = " ";
        let mut ops = vec![Op::SetFillColor { col: rgb(color) }];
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
                    let lead = if number > 0 && part == 0 { space } else { "" };
                    ops.push(Op::ShowText {
                        items: vec![TextItem::Text(format!("{lead}{piece}"))],
                    });
                }
            }
            ops.push(Op::EndTextSection);
        }
        self.ops.extend(ops);
    }

    /// Starts a new page when `height` points no longer fit above the bottom margin.
    fn room(&mut self, height: f32) {
        if self.y - height < BOTTOM {
            self.page();
        }
    }

    fn page(&mut self) {
        self.pages.push(std::mem::take(&mut self.ops));
        self.y = TOP;
    }

    /// Draws `block`; text that introduces a table keeps room for the table's first rows.
    fn block(&mut self, block: &Block, table_follows: bool) {
        let column = WIDTH - 2.0 * SIDE;
        match block {
            Block::Heading(1, runs) => {
                let text = self.wrap(&bold(runs), column, 24.0);
                self.draw(&text, SIDE, self.y, COBALT);
                self.y -= text.height() + 12.0;
            }
            Block::Heading(level, runs) => {
                let size = if *level == 2 { 13.0 } else { 11.0 };
                let text = self.wrap(&bold(runs), column, size);
                // Keeps a heading with the first lines under it.
                self.room(14.0 + text.height() + 3.0 * BODY * LEADING);
                if self.y < TOP {
                    self.y -= 14.0;
                }
                if *level == 2 {
                    self.bookmarks.push((plain(runs), self.pages.len() + 1));
                }
                self.draw(&text, SIDE, self.y, COBALT);
                self.y -= text.height() + 4.0;
            }
            Block::Paragraph { depth, marker, runs } => {
                let x = SIDE + *depth as f32 * INDENT;
                let text = self.wrap(runs, WIDTH - SIDE - x, BODY);
                if table_follows {
                    self.room(text.height() + 60.0);
                }
                let mut lines = text.lines.iter().peekable();
                let mut first = true;
                while lines.peek().is_some() {
                    self.room(text.leading);
                    let fit = (((self.y - BOTTOM) / text.leading).floor() as usize).max(1);
                    let part = Text {
                        lines: lines.by_ref().take(fit).cloned().collect(),
                        size: text.size,
                        leading: text.leading,
                    };
                    if first && let Some(marker) = marker {
                        let marker = self.wrap(&[Run(Face::Regular, marker.clone())], INDENT, BODY);
                        self.draw(&marker, x - INDENT, self.y, INK);
                    }
                    first = false;
                    self.draw(&part, x, self.y, INK);
                    self.y -= part.height();
                }
                self.y -= if *depth > 0 { 3.0 } else { 6.0 };
            }
            Block::Quote(runs) => {
                let pad = 9.0;
                let text = self.wrap(runs, column - 2.0 * pad - 3.0, 9.5);
                let height = text.height() + 2.0 * pad;
                self.room(height);
                self.ops.extend([
                    Op::SetFillColor { col: rgb(GROUND) },
                    fill(SIDE, self.y - height, column, height),
                    Op::SetFillColor { col: rgb(COBALT) },
                    fill(SIDE, self.y - height, 3.0, height),
                ]);
                self.draw(&text, SIDE + 3.0 + pad, self.y - pad, INK);
                self.y -= height + 14.0;
            }
            Block::Rule => {
                if self.y < TOP {
                    self.page();
                }
            }
            Block::Table(rows) => self.table(rows),
        }
    }

    /// Draws a table with its head on a ground fill, repeated on every page it runs onto.
    fn table(&mut self, rows: &[Vec<Vec<Run>>]) {
        const SIZE: f32 = 8.5;
        const PAD: f32 = 4.0;
        let column = WIDTH - 2.0 * SIDE;
        let count = rows.iter().map(Vec::len).max().unwrap_or(1);
        // NOTE: our own design: a column gets a share of the width by the square root of its widest
        // cell, so a column of short labels stays narrow and long text shares the rest.
        let natural: Vec<f32> = (0..count)
            .map(|index| {
                rows.iter()
                    .filter_map(|row| row.get(index))
                    .map(|cell| {
                        cell.iter()
                            .map(|Run(face, text)| self.measure(*face, text, SIZE))
                            .sum::<f32>()
                    })
                    .fold(24.0_f32, f32::max)
                    .sqrt()
            })
            .collect();
        let total: f32 = natural.iter().sum();
        let widths: Vec<f32> = natural.iter().map(|share| column * share / total).collect();
        let laid: Vec<Vec<Text>> = rows
            .iter()
            .enumerate()
            .map(|(number, row)| {
                row.iter()
                    .zip(&widths)
                    .map(|(cell, width)| {
                        if number == 0 {
                            self.wrap(&bold(cell), width - 2.0 * PAD, SIZE)
                        } else {
                            self.wrap(cell, width - 2.0 * PAD, SIZE)
                        }
                    })
                    .collect()
            })
            .collect();
        let height = |row: &[Text]| row.iter().map(Text::height).fold(0.0, f32::max) + 2.0 * PAD;

        let Some((head, body)) = laid.split_first() else {
            return;
        };
        self.y -= 4.0;
        self.room(height(head) + body.first().map_or(0.0, |row| height(row)));
        self.row(head, &widths, height(head), true);
        for row in body {
            let tall = height(row);
            if self.y - tall < BOTTOM {
                self.page();
                self.row(head, &widths, height(head), true);
            }
            self.row(row, &widths, tall, false);
        }
        self.y -= 12.0;
    }

    fn row(&mut self, cells: &[Text], widths: &[f32], height: f32, head: bool) {
        let column = WIDTH - 2.0 * SIDE;
        let bottom = self.y - height;
        if head {
            self.ops.extend([
                Op::SetFillColor { col: rgb(GROUND) },
                fill(SIDE, bottom, column, height),
            ]);
        }
        let mut x = SIDE;
        for (cell, width) in cells.iter().zip(widths) {
            self.draw(cell, x + 4.0, self.y - 4.0, INK);
            x += width;
        }
        let (color, thickness) = if head { (COBALT, 0.8) } else { (GROUND, 0.8) };
        self.ops.extend(stroke(
            &[(SIDE, bottom), (SIDE + column, bottom)],
            color,
            thickness,
            LineCapStyle::Butt,
        ));
        self.y = bottom;
    }

    /// Closes the last page and puts the document's name and the page number in every footer.
    fn footers(&mut self, name: &str) {
        self.pages.push(std::mem::take(&mut self.ops));
        let count = self.pages.len();
        let size = 8.0;
        let baseline = 40.0;
        for (index, page) in std::mem::take(&mut self.pages).into_iter().enumerate() {
            self.ops = page;
            self.ops.extend(stroke(
                &[(SIDE, baseline + 14.0), (WIDTH - SIDE, baseline + 14.0)],
                GROUND,
                0.8,
                LineCapStyle::Butt,
            ));
            // NOTE: the texts exist in Dutch only, and the Dutch text binds (docs/ARCHITECTURE.md 4.13).
            let number = format!("Pagina {} van {count}", index + 1);
            let right = WIDTH - SIDE - self.measure(Face::Regular, &number, size);
            for (x, text) in [(SIDE, name.to_owned()), (right, number)] {
                let line = Text {
                    lines: vec![vec![Word {
                        parts: vec![(Face::Regular, text)],
                        width: 0.0,
                    }]],
                    size,
                    leading: size,
                };
                self.draw(&line, x, baseline + size, INK);
            }
            self.pages.push(std::mem::take(&mut self.ops));
        }
    }
}

fn rgb([r, g, b]: [u8; 3]) -> Color {
    Color::Rgb(Rgb::new(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        None,
    ))
}

fn fill(x: f32, y: f32, width: f32, height: f32) -> Op {
    Op::DrawRectangle {
        rectangle: Rect {
            mode: Some(PaintMode::Fill),
            ..Rect::from_xywh(Pt(x), Pt(y), Pt(width), Pt(height))
        },
    }
}

fn stroke(points: &[(f32, f32)], color: [u8; 3], thickness: f32, cap: LineCapStyle) -> [Op; 5] {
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

/// Draws the light lockup at the top left of the first page, 28 points tall.
// NOTE: assets/brand/README.md, "The mark": on the 48 grid of the lockup, moved by (4, 4), the ring
// is an arc of radius 15 around (24, 24) from (35.5, 14.4) to (35.5, 33.6) the long way round,
// stroked 8 wide with round caps, and the bars are 23 by 4.5 with fully rounded ends.
fn lockup() -> Option<Vec<Op>> {
    let scale = 0.5;
    let (left, top) = (SIDE - 2.0, HEIGHT - 40.0);
    let at = |x: f32, y: f32| (left + x * scale, top - y * scale);

    let start = (-9.6_f32).atan2(11.5);
    let sweep = 2.0 * std::f32::consts::PI - 2.0 * start.abs();
    let ring: Vec<(f32, f32)> = (0..=64)
        .map(|step| {
            let angle = start - sweep * step as f32 / 64.0;
            at(28.0 + 15.0 * angle.cos(), 28.0 + 15.0 * angle.sin())
        })
        .collect();
    let mut ops = Vec::new();
    ops.extend(stroke(&ring, COBALT, 8.0 * scale, LineCapStyle::Round));
    for y in [24.25, 31.75] {
        ops.extend(stroke(
            &[at(9.25, y), at(27.75, y)],
            CORAL,
            4.5 * scale,
            LineCapStyle::Round,
        ));
    }

    let rings = wordmark(|x, y| at(x + 64.0, y + 39.2))?;
    ops.push(Op::SetFillColor { col: rgb(INK) });
    ops.push(Op::DrawPolygon {
        polygon: Polygon {
            rings,
            mode: PaintMode::Fill,
            winding_order: WindingOrder::EvenOdd,
        },
    });

    Some(ops)
}

/// The outlined wordmark of the lockup as closed rings placed by `at`, a quadratic curve turned
/// into the two control points of a cubic one.
fn wordmark(at: impl Fn(f32, f32) -> (f32, f32)) -> Option<Vec<PolygonRing>> {
    let point = |(x, y): (f32, f32), bezier| {
        let (x, y) = at(x, y);
        LinePoint {
            p: Point { x: Pt(x), y: Pt(y) },
            bezier,
        }
    };
    let path = LOCKUP
        .split("class=\"word\"")
        .nth(1)
        .and_then(|rest| rest.split(" d=\"").nth(1))
        .and_then(|rest| rest.split('"').next())?;
    let mut spaced = String::with_capacity(path.len() * 2);
    for c in path.chars() {
        if c.is_ascii_alphabetic() || c == '-' {
            spaced.push(' ');
        }
        spaced.push(c);
        if c.is_ascii_alphabetic() {
            spaced.push(' ');
        }
    }
    let mut tokens = spaced.split_whitespace().peekable();
    let number = |tokens: &mut std::iter::Peekable<std::str::SplitWhitespace<'_>>| tokens.next()?.parse::<f32>().ok();

    let mut rings = Vec::new();
    let mut ring = Vec::new();
    let mut command = "M";
    let mut pen = (0.0_f32, 0.0_f32);
    while let Some(&token) = tokens.peek() {
        if token.starts_with(|c: char| c.is_ascii_alphabetic()) {
            tokens.next();
            command = token;
            if token == "Z" {
                rings.push(PolygonRing {
                    points: std::mem::take(&mut ring),
                });
            }
            continue;
        }
        match command {
            "M" | "L" => {
                pen = (number(&mut tokens)?, number(&mut tokens)?);
                command = "L";
            }
            "H" => pen.0 = number(&mut tokens)?,
            "V" => pen.1 = number(&mut tokens)?,
            "Q" => {
                let control = (number(&mut tokens)?, number(&mut tokens)?);
                let end = (number(&mut tokens)?, number(&mut tokens)?);
                let third = |from: f32, to: f32| from + 2.0 / 3.0 * (to - from);
                ring.push(point((third(pen.0, control.0), third(pen.1, control.1)), true));
                ring.push(point((third(end.0, control.0), third(end.1, control.1)), true));
                pen = end;
            }
            _ => return None,
        }
        ring.push(point(pen, false));
    }

    Some(rings)
}
