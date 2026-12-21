// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Writes a report as an Excel, CSV or PDF file, from the figures the page shows
//! (docs/ARCHITECTURE.md 4.5, "Export").

use std::borrow::Cow;
use std::io::{Cursor, Write};

use laravel::http::Download;
use laravel::prelude::*;
use printpdf::{
    BuiltinFont, Mm, Op, PdfDocument, PdfFontHandle, PdfPage, PdfSaveOptions, Point, Pt, RawImage, RawImageData,
    RawImageFormat, TextItem, XObjectId, XObjectTransform,
};
use rust_xlsxwriter::{Format as CellFormat, Workbook, Worksheet};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use opencash_money::Cents;

use crate::models::Locale;
use crate::models::vereniging_logo::SIDE;

/// The file a report goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Xlsx,
    Csv,
    Pdf,
}

/// One cell of a report: text, an amount in cents, or nothing.
#[derive(Debug)]
pub enum Cell {
    Text(String),
    Cents(Cents),
    Empty,
}

/// A report as rows under named columns, in the language of the request.
#[derive(Debug)]
pub struct Table {
    /// The strings of `lang/<locale>/reports.json`.
    pub t: Value,
    pub locale: Locale,
    /// The report's name, also the start of the file name.
    pub title: String,
    pub boekjaar: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
    /// Whether the PDF ends with a page on which the bestuurders sign on paper.
    pub signed: bool,
    /// Tables that follow the main one: their own sheet in Excel, a section in CSV, a table in PDF.
    pub sections: Vec<Section>,
}

/// A table under its own title after the main one, such as the Reserveringen of the budget report.
#[derive(Debug)]
pub struct Section {
    pub title: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

impl Table {
    /// Starts an empty table with the strings of `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, title: &str, boekjaar: String) -> laravel::Result<Self> {
        let t: Value = serde_json::from_str(match locale {
            Locale::Nl => include_str!("../../../../lang/nl/reports.json"),
            Locale::En => include_str!("../../../../lang/en/reports.json"),
        })?;
        let title = t[title].as_str().or_abort(500)?.to_owned();

        Ok(Self {
            t,
            locale,
            title,
            boekjaar,
            columns: Vec::new(),
            rows: Vec::new(),
            signed: false,
            sections: Vec::new(),
        })
    }

    /// Returns the string under `key`, such as `kinds.baten`.
    ///
    /// # Errors
    ///
    /// Returns a `500` for a key the strings do not have.
    pub fn text(&self, key: &str) -> laravel::Result<String> {
        key.split('.')
            .try_fold(&self.t, |value, part| value.get(part))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_abort(500)
    }

    /// Names the columns by the keys of their strings.
    ///
    /// # Errors
    ///
    /// Returns a `500` for a key the strings do not have.
    pub fn columns(mut self, keys: &[&str]) -> laravel::Result<Self> {
        self.columns = keys.iter().map(|key| self.text(key)).collect::<laravel::Result<_>>()?;
        Ok(self)
    }

    /// Writes the table as a download in `format`.
    ///
    /// # Errors
    ///
    /// Returns the writer's error.
    pub fn download(&self, format: Format) -> laravel::Result<Download> {
        let (extension, contents) = match format {
            Format::Csv => ("csv", self.csv()?),
            Format::Xlsx => ("xlsx", self.xlsx()?),
            Format::Pdf => ("pdf", self.pdf_file()?),
        };
        let name = format!("{} {}.{extension}", self.title, self.boekjaar);

        Ok(Download::new(name, contents))
    }

    /// Writes the table as a PDF, with the signing lines labelled in its language.
    ///
    /// # Errors
    ///
    /// Returns a `500` when the strings lack a label.
    pub(crate) fn pdf_file(&self) -> laravel::Result<Vec<u8>> {
        Ok(PdfDocument::new(&self.heading())
            .with_pages(self.pages()?)
            .save(&PdfSaveOptions::default(), &mut Vec::new()))
    }

    /// Lays the table out as PDF pages, with the signing lines labelled in its language.
    fn pages(&self) -> laravel::Result<Vec<PdfPage>> {
        let mut pages = self.pdf();
        if self.signed {
            pages.push(self.signing_page()?);
        }
        Ok(pages)
    }

    /// Lays out the page the bestuurders sign: eight blank lines for a name, a function, a date and
    /// a signature, and room for the reason a bestuurder does not sign.
    // NOTE: BW 2:48 lid 1: the bestuurders sign the balans and the staat van baten en lasten, and
    // a missing signature is explained. OpenCash does not know who sits on the bestuur (#1377).
    fn signing_page(&self) -> laravel::Result<PdfPage> {
        const SIGNERS: usize = 8;
        let [name, function, date, signature] =
            ["name", "function", "date", "signature"].map(|key| self.text(key).map(|label| format!("{label} ")));
        let (name, function, date, signature) = (name?, function?, date?, signature?);
        let mut ops = Vec::new();
        let mut y = LONG - MARGIN;
        write(
            &mut ops,
            MARGIN,
            y,
            BuiltinFont::HelveticaBold,
            &self.text("signatures")?,
        );
        y -= LINE;
        for _ in 0..SIGNERS {
            y -= 2.0 * LINE;
            write(
                &mut ops,
                MARGIN,
                y,
                BuiltinFont::Helvetica,
                &format!("{name}{BLANK}{BLANK}"),
            );
            write(
                &mut ops,
                MARGIN + 95.0,
                y,
                BuiltinFont::Helvetica,
                &format!("{function}{BLANK}"),
            );
            y -= 2.0 * LINE;
            write(&mut ops, MARGIN, y, BuiltinFont::Helvetica, &format!("{date}{BLANK}"));
            write(
                &mut ops,
                MARGIN + 95.0,
                y,
                BuiltinFont::Helvetica,
                &format!("{signature}{BLANK}"),
            );
        }
        y -= 3.0 * LINE;
        write(&mut ops, MARGIN, y, BuiltinFont::Helvetica, &self.text("reason")?);
        for _ in 0..2 {
            y -= 2.0 * LINE;
            write(&mut ops, MARGIN, y, BuiltinFont::Helvetica, &BLANK.repeat(5));
        }

        Ok(PdfPage::new(Mm(SHORT), Mm(LONG), ops))
    }

    /// The title line above the table: the report and its boekjaar.
    pub(crate) fn heading(&self) -> String {
        format!("{} {}", self.title, self.boekjaar)
    }

    // NOTE: RFC 4180 section 2: comma-separated fields, quoted where a field holds a comma, a
    // quote or a line break; the csv crate quotes them. Amounts are decimal euros with a point.
    fn csv(&self) -> laravel::Result<Vec<u8>> {
        // A section follows after an empty record, under a record with its title; every record is
        // padded to the widest table, as RFC 4180 section 2 asks the same fields of each.
        let width = self
            .sections
            .iter()
            .map(|section| section.columns.len())
            .fold(self.columns.len(), usize::max);
        let mut writer = csv::Writer::from_writer(Vec::new());
        let mut write = |columns: &[String], rows: &[Vec<Cell>]| -> laravel::Result<()> {
            let padded = |fields: Vec<String>| {
                let missing = width.saturating_sub(fields.len());
                fields.into_iter().chain(std::iter::repeat_n(String::new(), missing))
            };
            writer.write_record(padded(
                columns.iter().map(|column| neutralised(column).into_owned()).collect(),
            ))?;
            for row in rows {
                writer.write_record(padded(
                    row.iter()
                        .map(|cell| match cell {
                            Cell::Text(text) => neutralised(text).into_owned(),
                            Cell::Cents(cents) => cents.decimal(),
                            Cell::Empty => String::new(),
                        })
                        .collect(),
                ))?;
            }
            Ok(())
        };
        write(&self.columns, &self.rows)?;
        for section in &self.sections {
            write(&[], &[])?;
            write(std::slice::from_ref(&section.title), &[])?;
            write(&section.columns, &section.rows)?;
        }

        writer
            .into_inner()
            .map_err(|error| laravel::Error::from(error.into_error()))
    }

    fn xlsx(&self) -> laravel::Result<Vec<u8>> {
        let mut workbook = Workbook::new();
        self.sheets(&mut workbook, None)?;

        Ok(workbook.save_to_buffer()?)
    }

    /// Writes the table on a sheet named `name`, or the default name, and each section on a sheet
    /// of its own.
    fn sheets(&self, workbook: &mut Workbook, name: Option<String>) -> laravel::Result<()> {
        let sheet = workbook.add_worksheet();
        if let Some(name) = name {
            sheet.set_name(name)?;
        }
        write_sheet(sheet, &self.heading(), &self.columns, &self.rows)?;
        for section in &self.sections {
            let sheet = workbook.add_worksheet().set_name(sheet_name(&section.title))?;
            write_sheet(
                sheet,
                &format!("{} {}", section.title, self.boekjaar),
                &section.columns,
                &section.rows,
            )?;
        }

        Ok(())
    }

    /// Lays the table out on A4 pages in Helvetica, the amounts right-aligned in Courier.
    // NOTE: ISO 32000-1 9.6.2.2: the 14 standard fonts need no embedding; Courier's glyphs are all
    // 600 units wide, which right-aligns an amount without font metrics.
    fn pdf(&self) -> Vec<PdfPage> {
        // A Courier glyph is 0.6 of the font size wide; one point is 0.3528 mm.
        const COURIER: f32 = 0.6 * SIZE * 0.3528;
        const AMOUNT: f32 = 30.0;

        let amounts = self.columns.len().saturating_sub(self.text_columns());
        // A4 in landscape when the amounts would leave less than a third of a portrait page for text.
        let (width, height) = if AMOUNT * amounts as f32 > (SHORT - 2.0 * MARGIN) * 2.0 / 3.0 {
            (LONG, SHORT)
        } else {
            (SHORT, LONG)
        };
        // The first column (the account, the description) takes two shares of the room for text.
        let shares = self.text_columns() + 1;
        let share = (width - 2.0 * MARGIN - AMOUNT * amounts as f32) / shares as f32;
        let mut pages = Vec::new();
        let mut ops = Vec::new();
        let mut y = height - MARGIN;
        let row = |ops: &mut Vec<Op>, y: f32, cells: &[Cow<'_, str>], amount: &[bool], bold: bool| {
            let mut x = MARGIN;
            for (index, (cell, &is_amount)) in cells.iter().zip(amount).enumerate() {
                if is_amount {
                    let width = COURIER * cell.chars().count() as f32;
                    write(ops, x + AMOUNT - width, y, BuiltinFont::Courier, cell);
                    x += AMOUNT;
                } else {
                    let font = if bold {
                        BuiltinFont::HelveticaBold
                    } else {
                        BuiltinFont::Helvetica
                    };
                    let width = if index == 0 { 2.0 * share } else { share };
                    write(ops, x, y, font, &shortened(cell, fits(width)));
                    x += width;
                }
            }
        };
        let headings: Vec<String> = std::iter::once(self.heading())
            .chain(
                self.sections
                    .iter()
                    .map(|section| format!("{} {}", section.title, self.boekjaar)),
            )
            .collect();
        let blocks = std::iter::once((&self.columns, &self.rows))
            .chain(self.sections.iter().map(|section| (&section.columns, &section.rows)));
        for (index, (heading, (columns, rows))) in headings.iter().zip(blocks).enumerate() {
            if index > 0 {
                y -= 3.0 * LINE;
                if y - 3.0 * LINE < MARGIN {
                    pages.push(PdfPage::new(Mm(width), Mm(height), std::mem::take(&mut ops)));
                    y = height - MARGIN;
                }
            }
            let kinds = amount_columns(columns.len(), rows);
            write(&mut ops, MARGIN, y, BuiltinFont::HelveticaBold, heading);
            y -= 2.0 * LINE;
            // A heading wider than its column wraps at the words, its lines under each other.
            let lines: Vec<Vec<String>> = columns
                .iter()
                .zip(&kinds)
                .enumerate()
                .map(|(index, (column, &is_amount))| {
                    let room = match (is_amount, index) {
                        (true, _) => (AMOUNT / COURIER) as usize - 1,
                        (false, 0) => fits(2.0 * share),
                        (false, _) => fits(share),
                    };
                    wrapped(column, room)
                })
                .collect();
            let depth = lines.iter().map(Vec::len).max().unwrap_or(1);
            for line in 0..depth {
                let header: Vec<Cow<'_, str>> = lines
                    .iter()
                    .map(|column| Cow::Borrowed(column.get(line).map_or("", String::as_str)))
                    .collect();
                row(&mut ops, y, &header, &kinds, true);
                if line + 1 < depth {
                    y -= LINE;
                }
            }
            for cells in rows {
                y -= LINE;
                if y < MARGIN {
                    pages.push(PdfPage::new(Mm(width), Mm(height), std::mem::take(&mut ops)));
                    y = height - MARGIN;
                }
                let shown: Vec<Cow<'_, str>> = cells
                    .iter()
                    .map(|cell| match cell {
                        Cell::Text(text) => Cow::Borrowed(text.as_str()),
                        Cell::Cents(cents) => Cow::Owned(self.locale.money(*cents)),
                        Cell::Empty => Cow::Borrowed(""),
                    })
                    .collect();
                row(&mut ops, y, &shown, &kinds, false);
            }
        }
        pages.push(PdfPage::new(Mm(width), Mm(height), ops));

        pages
    }

    fn text_columns(&self) -> usize {
        amount_columns(self.columns.len(), &self.rows)
            .iter()
            .filter(|amount| !**amount)
            .count()
    }
}

/// A blank of twelve underscores to write on by hand.
const BLANK: &str = "____________";

/// Writes `value` at `x`, `y` millimetres in `font`.
fn write(ops: &mut Vec<Op>, x: f32, y: f32, font: BuiltinFont, value: &str) {
    ops.extend([
        Op::StartTextSection,
        Op::SetFont {
            font: PdfFontHandle::Builtin(font),
            size: Pt(SIZE),
        },
        Op::SetTextCursor {
            pos: Point::new(Mm(x), Mm(y)),
        },
        Op::ShowText {
            items: vec![TextItem::Text(value.to_owned())],
        },
        Op::EndTextSection,
    ]);
}

/// Tells per column of `width` whether it holds amounts: any row with cents in it.
fn amount_columns(width: usize, rows: &[Vec<Cell>]) -> Vec<bool> {
    (0..width)
        .map(|column| rows.iter().any(|row| matches!(row.get(column), Some(Cell::Cents(_)))))
        .collect()
}

/// Writes a table on `sheet`, under its heading.
fn write_sheet(sheet: &mut Worksheet, heading: &str, columns: &[String], rows: &[Vec<Cell>]) -> laravel::Result<()> {
    let bold = CellFormat::new().set_bold();
    let money = CellFormat::new().set_num_format("#,##0.00");
    sheet.write_string_with_format(0, 0, neutralised(heading), &bold)?;
    for (column, name) in (0_u16..).zip(columns) {
        sheet.write_string_with_format(2, column, neutralised(name), &bold)?;
        sheet.set_column_width(column, if column == 0 { 40 } else { 16 })?;
    }
    for (row, cells) in (3_u32..).zip(rows) {
        for (column, cell) in (0_u16..).zip(cells) {
            match cell {
                Cell::Text(text) => {
                    sheet.write_string(row, column, neutralised(text))?;
                }
                // NOTE: ECMA-376 Part 1, 18.3.1.96: a cell value is an IEEE 754 double. Every
                // amount below 2^53 cents reads back as the same two decimals.
                Cell::Cents(cents) => {
                    sheet.write_number_with_format(row, column, euros(cents.get()), &money)?;
                }
                Cell::Empty => {}
            }
        }
    }

    Ok(())
}

/// The width and height of A4 in millimetres, the margin around a page, the font size in points
/// and the height of a line in millimetres.
const SHORT: f32 = 210.0;
const LONG: f32 = 297.0;
const MARGIN: f32 = 15.0;
const SIZE: f32 = 9.0;
const LINE: f32 = 5.0;

/// How many characters of Helvetica fit in `width` millimetres: about half the font size per
/// character, with one kept free.
fn fits(width: f32) -> usize {
    ((width / (0.5 * SIZE * 0.3528)) as usize).saturating_sub(1)
}

/// Cuts a sheet name to the 31 characters Excel allows (Excel, "Rename a worksheet").
fn sheet_name(title: &str) -> String {
    title.chars().take(31).collect()
}

/// Several reports of one boekjaar as one download: one PDF, one workbook with a sheet per part,
/// or a ZIP with a file per part.
#[derive(Debug)]
pub struct Bundle {
    pub title: String,
    pub boekjaar: String,
    pub parts: Vec<Part>,
}

/// A part of a [`Bundle`]: a report, or a text such as the grondslagen of a toelichting.
#[derive(Debug)]
pub enum Part {
    Table(Table),
    Note(Note),
}

/// A text under a title, its paragraphs apart by line breaks.
#[derive(Debug)]
pub struct Note {
    pub title: String,
    pub text: String,
    /// A logo as a WebP image, drawn above the title in the PDF.
    pub logo: Option<Vec<u8>>,
}

impl Note {
    /// Lays the text out on portrait A4 pages in Helvetica, wrapped at the words, under the image
    /// `logo` when given.
    fn pages(&self, logo: Option<XObjectId>) -> Vec<PdfPage> {
        // The logo is a square drawn LOGO millimetres wide: its pixels at the dpi that makes it so.
        const LOGO: f32 = 30.0;
        let mut pages = Vec::new();
        let mut ops = Vec::new();
        let mut y = LONG - MARGIN;
        if let Some(id) = logo {
            y -= LOGO;
            ops.push(Op::UseXobject {
                id,
                transform: XObjectTransform {
                    translate_x: Some(Mm(MARGIN).into()),
                    translate_y: Some(Mm(y).into()),
                    dpi: Some(SIDE as f32 * 25.4 / LOGO),
                    ..Default::default()
                },
            });
            y -= 2.0 * LINE;
        }
        let lines = std::iter::once((BuiltinFont::HelveticaBold, self.title.clone()))
            .chain(std::iter::once((BuiltinFont::Helvetica, String::new())))
            .chain(
                wrapped(&self.text, fits(SHORT - 2.0 * MARGIN))
                    .into_iter()
                    .map(|line| (BuiltinFont::Helvetica, line)),
            );
        for (font, line) in lines {
            if y < MARGIN {
                pages.push(PdfPage::new(Mm(SHORT), Mm(LONG), std::mem::take(&mut ops)));
                y = LONG - MARGIN;
            }
            ops.extend([
                Op::StartTextSection,
                Op::SetFont {
                    font: PdfFontHandle::Builtin(font),
                    size: Pt(SIZE),
                },
                Op::SetTextCursor {
                    pos: Point::new(Mm(MARGIN), Mm(y)),
                },
                Op::ShowText {
                    items: vec![TextItem::Text(line)],
                },
                Op::EndTextSection,
            ]);
            y -= LINE;
        }
        pages.push(PdfPage::new(Mm(SHORT), Mm(LONG), ops));

        pages
    }

    /// Writes the title and the text on a sheet of their own, the text wrapped in one wide cell.
    fn sheet(&self, workbook: &mut Workbook) -> laravel::Result<()> {
        let sheet = workbook.add_worksheet().set_name(sheet_name(&self.title))?;
        sheet.write_string_with_format(0, 0, neutralised(&self.title), &CellFormat::new().set_bold())?;
        sheet.write_string_with_format(2, 0, neutralised(&self.text), &CellFormat::new().set_text_wrap())?;
        sheet.set_column_width(0, 100)?;

        Ok(())
    }
}

/// Decodes a WebP image to the pixels a PDF holds, its transparency kept.
fn raw_image(webp: &[u8]) -> laravel::Result<RawImage> {
    let image = image::load_from_memory_with_format(webp, image::ImageFormat::WebP)?.to_rgba8();
    Ok(RawImage {
        width: usize::try_from(image.width())?,
        height: usize::try_from(image.height())?,
        pixels: RawImageData::U8(image.into_raw()),
        data_format: RawImageFormat::RGBA8,
        tag: Vec::new(),
    })
}

/// Breaks `text` into lines of at most `fits` characters at the spaces, keeping its line breaks; a
/// word longer than a line gets a line of its own.
fn wrapped(text: &str, fits: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > fits {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(line);
    }

    lines
}

impl Bundle {
    /// Writes the reports as a download in `format`.
    ///
    /// # Errors
    ///
    /// Returns the writer's error, and a `500` when the strings lack a label.
    pub fn download(&self, format: Format) -> laravel::Result<Download> {
        let heading = format!("{} {}", self.title, self.boekjaar);
        let (extension, contents) = match format {
            Format::Pdf => {
                let mut document = PdfDocument::new(&heading);
                let mut pages = Vec::new();
                for part in &self.parts {
                    match part {
                        Part::Table(table) => pages.extend(table.pages()?),
                        Part::Note(note) => {
                            let logo = match &note.logo {
                                Some(webp) => Some(document.add_image(&raw_image(webp)?)),
                                None => None,
                            };
                            pages.extend(note.pages(logo));
                        }
                    }
                }
                let pdf = document
                    .with_pages(pages)
                    .save(&PdfSaveOptions::default(), &mut Vec::new());
                ("pdf", pdf)
            }
            Format::Xlsx => {
                let mut workbook = Workbook::new();
                for part in &self.parts {
                    match part {
                        Part::Table(table) => table.sheets(&mut workbook, Some(sheet_name(&table.title)))?,
                        Part::Note(note) => note.sheet(&mut workbook)?,
                    }
                }
                ("xlsx", workbook.save_to_buffer()?)
            }
            // NOTE: RFC 4180 section 2: every record of a file has the same fields, so each report
            // is a file of its own; a text is no table and goes in a plain text file.
            Format::Csv => {
                let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
                for part in &self.parts {
                    match part {
                        Part::Table(table) => {
                            zip.start_file(format!("{}.csv", table.heading()), SimpleFileOptions::default())?;
                            zip.write_all(&table.csv()?)?;
                        }
                        Part::Note(note) => {
                            zip.start_file(
                                format!("{} {}.txt", note.title, self.boekjaar),
                                SimpleFileOptions::default(),
                            )?;
                            zip.write_all(format!("{}\n", note.text).as_bytes())?;
                        }
                    }
                }
                ("zip", zip.finish()?.into_inner())
            }
        };

        Ok(Download::new(format!("{heading}.{extension}"), contents))
    }
}

/// Puts a quote before text that a spreadsheet would read as a formula.
// NOTE: ASVS 5.0 1.2.10 and the OWASP CSV Injection page: a field that starts with =, +, -, @,
// a tab, a carriage return or a null is escaped with a single quote. Amounts are numbers we write.
pub(crate) fn neutralised(text: &str) -> Cow<'_, str> {
    if text.starts_with(['=', '+', '-', '@', '\t', '\r', '\0']) {
        Cow::Owned(format!("'{text}"))
    } else {
        Cow::Borrowed(text)
    }
}

/// Writes cents as the euros a spreadsheet cell holds: the double nearest to the decimal amount.
fn euros(cents: i64) -> f64 {
    cents as f64 / 100.0
}

/// Cuts text to `fits` characters, with an ellipsis when it was longer.
fn shortened(text: &str, fits: usize) -> Cow<'_, str> {
    if text.chars().count() <= fits {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.chars().take(fits.saturating_sub(1)).chain(['…']).collect())
    }
}

#[cfg(test)]
mod tests;
