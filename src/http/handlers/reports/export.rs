// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Writes a report as an Excel, CSV or PDF file, from the figures the page shows
//! (docs/ARCHITECTURE.md 4.5, "Export").

use std::borrow::Cow;
use std::io::{Cursor, Write};

use laravel::http::Download;
use laravel::prelude::*;
use printpdf::{BuiltinFont, Mm, Op, PdfDocument, PdfFontHandle, PdfPage, PdfSaveOptions, Point, Pt, TextItem};
use rust_xlsxwriter::{Format as CellFormat, Workbook, Worksheet};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use opencash_money::decimal;

use crate::http::handlers::language::Locale;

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
    Cents(i64),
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
    /// The people who sign the report on paper; the PDF ends with a line for each.
    pub signers: Vec<String>,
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
            signers: Vec::new(),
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
        Ok(self.pdf([self.text("signatures")?, self.text("signature")?, self.text("date")?]))
    }

    /// The title line above the table: the report and its boekjaar.
    pub(crate) fn heading(&self) -> String {
        format!("{} {}", self.title, self.boekjaar)
    }

    // NOTE: RFC 4180 section 2: comma-separated fields, quoted where a field holds a comma, a
    // quote or a line break; the csv crate quotes them. Amounts are decimal euros with a point.
    fn csv(&self) -> laravel::Result<Vec<u8>> {
        let mut writer = csv::Writer::from_writer(Vec::new());
        writer.write_record(self.columns.iter().map(|column| neutralised(column).into_owned()))?;
        for row in &self.rows {
            writer.write_record(row.iter().map(|cell| match cell {
                Cell::Text(text) => neutralised(text).into_owned(),
                Cell::Cents(cents) => decimal(*cents),
                Cell::Empty => String::new(),
            }))?;
        }

        writer
            .into_inner()
            .map_err(|error| laravel::Error::from(error.into_error()))
    }

    fn xlsx(&self) -> laravel::Result<Vec<u8>> {
        let mut workbook = Workbook::new();
        self.sheet(workbook.add_worksheet())?;

        Ok(workbook.save_to_buffer()?)
    }

    /// Writes the table on `sheet`, under its heading.
    fn sheet(&self, sheet: &mut Worksheet) -> laravel::Result<()> {
        let bold = CellFormat::new().set_bold();
        let money = CellFormat::new().set_num_format("#,##0.00");
        sheet.write_string_with_format(0, 0, neutralised(&self.heading()), &bold)?;
        for (column, name) in (0_u16..).zip(&self.columns) {
            sheet.write_string_with_format(2, column, neutralised(name), &bold)?;
            sheet.set_column_width(column, if column == 0 { 40 } else { 16 })?;
        }
        for (row, cells) in (3_u32..).zip(&self.rows) {
            for (column, cell) in (0_u16..).zip(cells) {
                match cell {
                    Cell::Text(text) => {
                        sheet.write_string(row, column, neutralised(text))?;
                    }
                    // NOTE: ECMA-376 Part 1, 18.3.1.96: a cell value is an IEEE 754 double. Every
                    // amount below 2^53 cents reads back as the same two decimals.
                    Cell::Cents(cents) => {
                        sheet.write_number_with_format(row, column, euros(*cents), &money)?;
                    }
                    Cell::Empty => {}
                }
            }
        }

        Ok(())
    }

    /// Lays the table out on A4 pages in Helvetica, the amounts right-aligned in Courier, and ends
    /// with a line per signer under the three labels given.
    // NOTE: ISO 32000-1 9.6.2.2: the 14 standard fonts need no embedding; Courier's glyphs are all
    // 600 units wide, which right-aligns an amount without font metrics.
    fn pdf(&self, [signatures, signature, date]: [String; 3]) -> Vec<PdfPage> {
        const SHORT: f32 = 210.0;
        const LONG: f32 = 297.0;
        const MARGIN: f32 = 15.0;
        const SIZE: f32 = 9.0;
        const LINE: f32 = 5.0;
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
        // Helvetica averages about half the font size per character; one stays free.
        let fits = |width: f32| ((width / (0.5 * SIZE * 0.3528)) as usize).saturating_sub(1);
        let mut pages = Vec::new();
        let mut ops = Vec::new();
        let mut y = height - MARGIN;
        let text = |ops: &mut Vec<Op>, x: f32, y: f32, font: BuiltinFont, value: &str| {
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
        };
        let row = |ops: &mut Vec<Op>, y: f32, cells: &[Cow<'_, str>], amount: &[bool], bold: bool| {
            let mut x = MARGIN;
            for (index, (cell, &is_amount)) in cells.iter().zip(amount).enumerate() {
                if is_amount {
                    let width = COURIER * cell.chars().count() as f32;
                    text(ops, x + AMOUNT - width, y, BuiltinFont::Courier, cell);
                    x += AMOUNT;
                } else {
                    let font = if bold {
                        BuiltinFont::HelveticaBold
                    } else {
                        BuiltinFont::Helvetica
                    };
                    let width = if index == 0 { 2.0 * share } else { share };
                    text(ops, x, y, font, &shortened(cell, fits(width)));
                    x += width;
                }
            }
        };
        let kinds = self.amount_columns();
        text(&mut ops, MARGIN, y, BuiltinFont::HelveticaBold, &self.heading());
        y -= 2.0 * LINE;
        let header: Vec<Cow<'_, str>> = self
            .columns
            .iter()
            .map(|column| Cow::Borrowed(column.as_str()))
            .collect();
        row(&mut ops, y, &header, &kinds, true);
        for cells in &self.rows {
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
        if !self.signers.is_empty() {
            if y - 3.0 * LINE * (self.signers.len() as f32 + 1.0) < MARGIN {
                pages.push(PdfPage::new(Mm(width), Mm(height), std::mem::take(&mut ops)));
                y = height - MARGIN;
            } else {
                y -= 3.0 * LINE;
            }
            text(&mut ops, MARGIN, y, BuiltinFont::HelveticaBold, &signatures);
            for signer in &self.signers {
                y -= 3.0 * LINE;
                text(
                    &mut ops,
                    MARGIN,
                    y,
                    BuiltinFont::Helvetica,
                    &shortened(signer, fits(60.0)),
                );
                text(
                    &mut ops,
                    MARGIN + 65.0,
                    y,
                    BuiltinFont::Helvetica,
                    &format!("{signature} ______________________"),
                );
                text(
                    &mut ops,
                    MARGIN + 135.0,
                    y,
                    BuiltinFont::Helvetica,
                    &format!("{date} ____________"),
                );
            }
        }
        pages.push(PdfPage::new(Mm(width), Mm(height), ops));

        pages
    }

    /// Tells per column whether it holds amounts: any row with cents in it.
    fn amount_columns(&self) -> Vec<bool> {
        (0..self.columns.len())
            .map(|column| {
                self.rows
                    .iter()
                    .any(|row| matches!(row.get(column), Some(Cell::Cents(_))))
            })
            .collect()
    }

    fn text_columns(&self) -> usize {
        self.amount_columns().iter().filter(|amount| !**amount).count()
    }
}

/// Several reports of one boekjaar as one download: one PDF, one workbook with a sheet per
/// report, or a ZIP with a CSV per report.
#[derive(Debug)]
pub struct Bundle {
    pub title: String,
    pub boekjaar: String,
    pub tables: Vec<Table>,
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
                let mut pages = Vec::new();
                for table in &self.tables {
                    pages.extend(table.pages()?);
                }
                let pdf = PdfDocument::new(&heading)
                    .with_pages(pages)
                    .save(&PdfSaveOptions::default(), &mut Vec::new());
                ("pdf", pdf)
            }
            Format::Xlsx => {
                let mut workbook = Workbook::new();
                for table in &self.tables {
                    // A sheet name is at most 31 characters (Excel, "Rename a worksheet").
                    let name: String = table.title.chars().take(31).collect();
                    table.sheet(workbook.add_worksheet().set_name(name)?)?;
                }
                ("xlsx", workbook.save_to_buffer()?)
            }
            // NOTE: RFC 4180 section 2: every record of a file has the same fields, so each report
            // is a file of its own.
            Format::Csv => {
                let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
                for table in &self.tables {
                    zip.start_file(format!("{}.csv", table.heading()), SimpleFileOptions::default())?;
                    zip.write_all(&table.csv()?)?;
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
