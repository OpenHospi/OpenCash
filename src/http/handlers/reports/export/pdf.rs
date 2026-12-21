// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Lays reports and texts out on A4 pages in OpenCash's house style (`crate::pdf`).

use printpdf::{
    LineCapStyle, Mm, Op, PdfDocument, PdfPage, PdfSaveOptions, Pt, RawImage, RawImageData, RawImageFormat, XObjectId,
    XObjectTransform,
};

use super::{Cell, Note, Table, amount_columns};
use crate::models::vereniging_logo::SIDE as LOGO_PIXELS;
use crate::pdf::{A4_LONG, A4_SHORT, BOTTOM, COBALT, Face, GROUND, INK, Run, Text, Type, fill, rgb, stroke};

/// The side margin, the gap above the first line, the body size and the room of an amount column,
/// in points.
const SIDE: f32 = 42.5;
const TOP: f32 = 50.0;
const SIZE: f32 = 9.0;
const AMOUNT: f32 = 85.0;
/// The space between a cell's text and its row's edges.
const PAD: f32 = 2.5;
/// The width of the logo on a cover.
const LOGO: f32 = 85.0;

/// A page being laid out: its size and what is drawn on it.
struct Page {
    width: f32,
    height: f32,
    ops: Vec<Op>,
}

/// The pages of one PDF, written from the top of the current page down.
pub(super) struct Layout {
    kind: Type,
    pages: Vec<Page>,
    /// The top of the next line on the last page, from the bottom of the page.
    y: f32,
}

impl Layout {
    /// Starts a layout whose fonts are embedded in `document`.
    ///
    /// # Errors
    ///
    /// Returns a `500` when a font does not parse.
    pub(super) fn new(document: &mut PdfDocument) -> laravel::Result<Self> {
        Ok(Self {
            kind: Type::new(document)?,
            pages: Vec::new(),
            y: 0.0,
        })
    }

    fn open(&mut self, width: f32, height: f32) {
        self.pages.push(Page {
            width,
            height,
            ops: Vec::new(),
        });
        self.y = height - TOP;
    }

    /// The size of the last page, portrait A4 before the first.
    fn size(&self) -> (f32, f32) {
        self.pages
            .last()
            .map_or((A4_SHORT, A4_LONG), |page| (page.width, page.height))
    }

    /// Starts a page of the same size when `height` points no longer fit above the bottom margin.
    fn room(&mut self, height: f32) -> bool {
        let fits = self.y - height >= BOTTOM;
        if !fits {
            let (width, page_height) = self.size();
            self.open(width, page_height);
        }
        fits
    }

    fn draw(&mut self, text: &Text, x: f32, color: [u8; 3]) {
        if let Some(page) = self.pages.last_mut() {
            self.kind.draw(&mut page.ops, text, x, self.y, color);
        }
    }

    fn extend(&mut self, ops: impl IntoIterator<Item = Op>) {
        if let Some(page) = self.pages.last_mut() {
            page.ops.extend(ops);
        }
    }

    fn heading(&mut self, heading: &str, size: f32) {
        let (width, _) = self.size();
        let text = self
            .kind
            .wrap(&[Run(Face::Bold, heading.to_owned())], width - 2.0 * SIDE, size);
        self.room(text.height() + 3.0 * SIZE * 1.45);
        self.draw(&text, SIDE, COBALT);
        self.y -= text.height() + 8.0;
    }

    /// Lays out `table` with its sections from a new page, landscape when its amounts leave less
    /// than a third of a portrait page for text, and the signing page when it is signed.
    ///
    /// # Errors
    ///
    /// Returns a `500` when the strings lack a label.
    pub(super) fn table(&mut self, table: &Table) -> laravel::Result<()> {
        let amounts = amount_columns(table.columns.len(), &table.rows)
            .iter()
            .filter(|amount| **amount)
            .count();
        if AMOUNT * amounts as f32 > (A4_SHORT - 2.0 * SIDE) * 2.0 / 3.0 {
            self.open(A4_LONG, A4_SHORT);
        } else {
            self.open(A4_SHORT, A4_LONG);
        }
        self.block(table, &table.heading(), &table.columns, &table.rows);
        for section in &table.sections {
            self.y -= 12.0;
            let heading = format!("{} {}", section.title, table.boekjaar);
            self.block(table, &heading, &section.columns, &section.rows);
        }
        if table.signed {
            self.signing(table)?;
        }

        Ok(())
    }

    /// Lays out one table under its heading; its head repeats on every page it runs onto.
    fn block(&mut self, table: &Table, heading: &str, columns: &[String], rows: &[Vec<Cell>]) {
        let kinds = amount_columns(columns.len(), rows);
        let (width, _) = self.size();
        let amounts = kinds.iter().filter(|amount| **amount).count();
        // The first column (the account, the description) takes two shares of the room for text.
        let shares = kinds.len() - amounts + 1;
        let share = (width - 2.0 * SIDE - AMOUNT * amounts as f32) / shares as f32;
        let widths: Vec<f32> = kinds
            .iter()
            .enumerate()
            .map(|(index, &amount)| match (amount, index) {
                (true, _) => AMOUNT,
                (false, 0) => 2.0 * share,
                (false, _) => share,
            })
            .collect();
        let head: Vec<Text> = columns
            .iter()
            .zip(&widths)
            .map(|(column, width)| {
                self.kind
                    .wrap(&[Run(Face::Bold, column.clone())], width - 2.0 * PAD, SIZE)
            })
            .collect();
        let head_height = head.iter().map(Text::height).fold(0.0, f32::max) + 2.0 * PAD;
        let row_height = SIZE * 1.45 + 2.0 * PAD;

        self.heading(heading, 13.0);
        self.room(head_height + row_height);
        self.row(&head, &widths, &kinds, head_height, true);
        for cells in rows {
            if !self.room(row_height) {
                self.row(&head, &widths, &kinds, head_height, true);
            }
            let texts: Vec<Text> = cells
                .iter()
                .zip(&widths)
                .map(|(cell, width)| {
                    let shown = match cell {
                        Cell::Text(text) => text.clone(),
                        Cell::Cents(cents) => table.locale.money(*cents),
                        Cell::Empty => String::new(),
                    };
                    self.kind.line(Face::Regular, &shown, SIZE, width - 2.0 * PAD)
                })
                .collect();
            self.row(&texts, &widths, &kinds, row_height, false);
        }
    }

    /// Draws a row of cells, amounts to the right, with a ground fill and a cobalt rule for a head.
    fn row(&mut self, cells: &[Text], widths: &[f32], kinds: &[bool], height: f32, head: bool) {
        let (width, _) = self.size();
        let bottom = self.y - height;
        if head {
            self.extend([
                Op::SetFillColor { col: rgb(GROUND) },
                fill(SIDE, bottom, width - 2.0 * SIDE, height),
            ]);
        }
        let mut x = SIDE;
        let top = self.y - PAD;
        for ((cell, column), &amount) in cells.iter().zip(widths).zip(kinds) {
            if let Some(page) = self.pages.last_mut() {
                if amount {
                    self.kind.draw_right(&mut page.ops, cell, x + column - PAD, top, INK);
                } else {
                    self.kind.draw(&mut page.ops, cell, x + PAD, top, INK);
                }
            }
            x += column;
        }
        let color = if head { COBALT } else { GROUND };
        self.extend(stroke(
            &[(SIDE, bottom), (width - SIDE, bottom)],
            color,
            0.8,
            LineCapStyle::Butt,
        ));
        self.y = bottom;
    }

    /// Lays out the page the bestuurders sign: eight blank lines for a name, a function, a date and
    /// a signature, and room for the reason a bestuurder does not sign.
    // NOTE: BW 2:48 lid 1: the bestuurders sign the balans and the staat van baten en lasten, and
    // a missing signature is explained. OpenCash does not know who sits on the bestuur (#1377).
    fn signing(&mut self, table: &Table) -> laravel::Result<()> {
        const SIGNERS: usize = 8;
        const FIELD: f32 = 26.0;
        const GAP: f32 = 8.0;
        let [name, function, date, signature, reason] =
            ["name", "function", "date", "signature", "reason"].map(|key| table.text(key));
        let rows = [[name?, function?], [date?, signature?]];
        let reason = reason?;
        let column = A4_SHORT - 2.0 * SIDE;
        let half = (column - 24.0) / 2.0;

        self.open(A4_SHORT, A4_LONG);
        self.heading(&table.text("signatures")?, 13.0);
        for _ in 0..SIGNERS {
            self.room(2.0 * (FIELD + GAP));
            for labels in &rows {
                for (label, x) in labels.iter().zip([SIDE, SIDE + half + 24.0]) {
                    let text = self.kind.line(Face::Regular, label, 8.0, half);
                    self.draw(&text, x, INK);
                    self.extend(stroke(
                        &[(x, self.y - FIELD), (x + half, self.y - FIELD)],
                        INK,
                        0.5,
                        LineCapStyle::Butt,
                    ));
                }
                self.y -= FIELD + GAP;
            }
            self.y -= 6.0;
        }
        self.room(3.0 * FIELD);
        let text = self.kind.wrap(&[Run(Face::Regular, reason)], column, 8.0);
        self.draw(&text, SIDE, INK);
        for _ in 0..2 {
            self.y -= FIELD;
            self.extend(stroke(
                &[(SIDE, self.y), (SIDE + column, self.y)],
                INK,
                0.5,
                LineCapStyle::Butt,
            ));
        }

        Ok(())
    }

    /// Lays `note` out from a new portrait page, under the image `logo` when given; the `cover` of
    /// a bundle gets a large title and its first line, the name, in bold.
    pub(super) fn note(&mut self, note: &Note, logo: Option<XObjectId>, cover: bool) {
        self.open(A4_SHORT, A4_LONG);
        if let Some(id) = logo {
            self.y -= LOGO;
            let y = self.y;
            self.extend([Op::UseXobject {
                id,
                transform: XObjectTransform {
                    translate_x: Some(Pt(SIDE)),
                    translate_y: Some(Pt(y)),
                    dpi: Some(LOGO_PIXELS as f32 * 72.0 / LOGO),
                    ..Default::default()
                },
            }]);
            self.y -= 24.0;
        }
        self.heading(&note.title, if cover { 24.0 } else { 13.0 });
        let column = A4_SHORT - 2.0 * SIDE;
        for (index, paragraph) in note.text.lines().enumerate() {
            // The first line of a cover is the vereniging's name.
            let (face, size) = if cover && index == 0 {
                (Face::Bold, 14.0)
            } else {
                (Face::Regular, 10.0)
            };
            let text = self.kind.wrap(&[Run(face, paragraph.to_owned())], column, size);
            for line in text.lines {
                let one = Text {
                    lines: vec![line],
                    size: text.size,
                    leading: text.leading,
                };
                self.room(one.leading);
                self.draw(&one, SIDE, INK);
                self.y -= one.leading;
            }
            self.y -= 4.0;
        }
    }

    /// Puts `name` and the page number from `numbered` (page, count) in every footer and writes
    /// the document as PDF/A-2b.
    pub(super) fn finish(
        self,
        mut document: PdfDocument,
        name: &str,
        numbered: impl Fn(usize, usize) -> String,
    ) -> Vec<u8> {
        let Self { kind, pages, .. } = self;
        let count = pages.len();
        let pages = pages
            .into_iter()
            .enumerate()
            .map(|(index, mut page)| {
                let number = numbered(index + 1, count);
                kind.footer(&mut page.ops, page.width, SIDE, name, &number);
                PdfPage::new(Mm::from(Pt(page.width)), Mm::from(Pt(page.height)), page.ops)
            })
            .collect();
        crate::pdf::conform(&mut document);

        document
            .with_pages(pages)
            .save(&PdfSaveOptions::default(), &mut Vec::new())
    }
}

/// Decodes a stored logo, a WebP of `LOGO_PIXELS` square, to the pixels a PDF holds, its
/// transparency kept; any other image is refused.
// NOTE: ASVS 5.0 15.2.2: the decoder may take no more than one logo's pixels.
pub(super) fn raw_image(webp: &[u8]) -> laravel::Result<RawImage> {
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(webp), image::ImageFormat::WebP);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(LOGO_PIXELS);
    limits.max_image_height = Some(LOGO_PIXELS);
    limits.max_alloc = Some(u64::from(LOGO_PIXELS) * u64::from(LOGO_PIXELS) * 4 * 2);
    reader.limits(limits);
    let image = reader.decode()?.to_rgba8();
    if image.dimensions() != (LOGO_PIXELS, LOGO_PIXELS) {
        return Err(laravel::Error::from(image::ImageError::Limits(
            image::error::LimitError::from_kind(image::error::LimitErrorKind::DimensionError),
        )));
    }

    Ok(RawImage {
        width: usize::try_from(image.width())?,
        height: usize::try_from(image.height())?,
        pixels: RawImageData::U8(image.into_raw()),
        data_format: RawImageFormat::RGBA8,
        tag: Vec::new(),
    })
}
