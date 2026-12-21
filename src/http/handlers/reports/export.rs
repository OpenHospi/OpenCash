// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Writes a report as an Excel, CSV or PDF file, from the figures the page shows
//! (docs/ARCHITECTURE.md 4.5, "Export").

use std::borrow::Cow;
use std::io::{Cursor, Write};

use laravel::http::Download;
use laravel::prelude::*;
use laravel::time::civil::Date;
use printpdf::PdfDocument;
use rust_xlsxwriter::{Format as CellFormat, Workbook, Worksheet};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use opencash_money::Cents;

use crate::models::Locale;

mod pdf;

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

    /// Writes a date in full in the table's language: "1 september 2026".
    ///
    /// # Errors
    ///
    /// Returns a `500` when the strings lack the month's name.
    pub fn long_date(&self, date: Date) -> laravel::Result<String> {
        Ok(format!(
            "{} {} {}",
            date.day(),
            self.text(&format!("monthNames.{}", date.month()))?,
            date.year()
        ))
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

    /// Writes the table as a PDF in OpenCash's house style, with the signing page when signed.
    ///
    /// # Errors
    ///
    /// Returns a `500` when a font does not parse or the strings lack a label.
    pub(crate) fn pdf_file(&self) -> laravel::Result<Vec<u8>> {
        let mut document = PdfDocument::new(&self.heading());
        let mut layout = pdf::Layout::new(&mut document)?;
        layout.table(self)?;
        let page = self.text("page")?;

        Ok(layout.finish(document, &self.heading(), |number, count| {
            numbered(&page, number, count)
        }))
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
    /// Writes the title and the text on a sheet of their own, the text wrapped in one wide cell.
    fn sheet(&self, workbook: &mut Workbook) -> laravel::Result<()> {
        let sheet = workbook.add_worksheet().set_name(sheet_name(&self.title))?;
        sheet.write_string_with_format(0, 0, neutralised(&self.title), &CellFormat::new().set_bold())?;
        sheet.write_string_with_format(2, 0, neutralised(&self.text), &CellFormat::new().set_text_wrap())?;
        sheet.set_column_width(0, 100)?;

        Ok(())
    }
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
                let mut layout = pdf::Layout::new(&mut document)?;
                let mut page = None;
                for (index, part) in self.parts.iter().enumerate() {
                    match part {
                        Part::Table(table) => {
                            layout.table(table)?;
                            page.get_or_insert(table.text("page")?);
                        }
                        Part::Note(note) => {
                            let logo = match &note.logo {
                                Some(webp) => Some(document.add_image(&pdf::raw_image(webp)?)),
                                None => None,
                            };
                            layout.note(note, logo, index == 0);
                        }
                    }
                }
                let page = page.or_abort(500)?;
                let pdf = layout.finish(document, &heading, |number, count| numbered(&page, number, count));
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

/// Fills the page number and the page count into a footer label such as "Pagina :page van :pages".
fn numbered(label: &str, number: usize, count: usize) -> String {
    label
        .replace(":pages", &count.to_string())
        .replace(":page", &number.to_string())
}

#[cfg(test)]
mod tests;
