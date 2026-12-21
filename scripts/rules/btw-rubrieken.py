# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
"""Writes the rubrieken of the aangifte omzetbelasting from the vendored ODB packages.

Usage: python3 -I scripts/rules/btw-rubrieken.py

Reads every docs/specs/belastingdienst/odb/Omzetbelasting-Aangifte-<year>-* package: the sections,
rubrieken, labels and element numbers of its Berichtpresentatie (sheet "OB A&S"), each element checked
against the package's gegevensspecificatie (GSP CSV). Writes src/rules/btw_rubrieken.rs, one form per
package, valid for the tijdvakken of the year the package names, with the sha256 of every file read;
and resources/js/lib/btw-rubrieken.ts, the Dutch labels the UI shows, which must agree across packages.
Also checks that the Belastingdienst page on filling in the rubrieken still lets the aangifte round every
amount to whole euros in the vereniging's favour, and records that page's sha256. A label keeps the source's text with its first letter upper-cased. Python's standard library only.
"""
import csv
import hashlib
import html
import io
import re
import sys
import zipfile
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ODB = ROOT / "docs/specs/belastingdienst/odb"
PRESENTATION = "Servicedocumenten/Berichtpresentatie OB Aangifte en Suppletie.xlsx"
GSP = "Bericht- en Gegevensspecificaties/GSP_OBA+S_OB A+S 2025_3_OB aangifte & Suppletie.csv"
SHEET = "OB A&S"
ROUNDING_PAGE = "pages/sv-invullen-rubrieken.html"
ROUNDING = ("Als je de btw-aangifte invult, rond je alle bedragen af op hele euro’s. "
            "Dit mag je in het voordeel van de stichting of vereniging doen.")
RUST = ROOT / "src/rules/btw_rubrieken.rs"
TS = ROOT / "resources/js/lib/btw-rubrieken.ts"
M = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
R = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}"


def fail(message):
    sys.exit(f"btw-rubrieken: {message}")


def sheet_cells(xlsx, name):
    """Returns {"A30": "1a", ...} for the sheet `name` of the workbook at `xlsx`."""
    book = zipfile.ZipFile(xlsx)
    strings = []
    if "xl/sharedStrings.xml" in book.namelist():
        for item in ET.fromstring(book.read("xl/sharedStrings.xml")).iter(M + "si"):
            strings.append("".join(t.text or "" for t in item.iter(M + "t")))
    targets = {rel.get("Id"): rel.get("Target") for rel in ET.fromstring(book.read("xl/_rels/workbook.xml.rels"))}
    sheet = next((s for s in ET.fromstring(book.read("xl/workbook.xml")).iter(M + "sheet") if s.get("name") == name), None)
    if sheet is None:
        fail(f"{xlsx} has no sheet {name!r}")
    cells = {}
    for cell in ET.fromstring(book.read("xl/" + targets[sheet.get(R + "id")])).iter(M + "c"):
        value = cell.find(M + "v")
        if value is not None:
            cells[cell.get("r")] = strings[int(value.text)] if cell.get("t") == "s" else value.text
    return cells


def sentence(label):
    label = " ".join(label.split())
    return label[:1].upper() + label[1:]


def read_form(package):
    year = re.fullmatch(r"Omzetbelasting-Aangifte-(\d{4})-.+", package.name)
    if not year:
        fail(f"{package.name} names no tax year")
    elements = {row["identificatienummer"] for row in csv.DictReader(
        io.StringIO((package / GSP).read_text(encoding="utf-8")), delimiter=";")}
    cells = sheet_cells(package / PRESENTATION, SHEET)
    rows = sorted({int(ref[1:]) for ref in cells if ref[0] == "A" and ref[1:].isdigit()})
    sections = []
    for row in rows:
        code, label = cells[f"A{row}"].strip(), cells.get(f"B{row}", "")
        if re.fullmatch(r"\d", code):
            sections.append({"number": code, "label": sentence(label), "rubrieken": []})
        elif re.fullmatch(r"\d[a-z]", code):
            if not sections or sections[-1]["number"] != code[0]:
                fail(f"{package.name}: rubriek {code} stands outside its section")
            fields = {}
            for column, field in (("C", "omzet"), ("D", "btw")):
                element = cells.get(f"{column}{row}", "").strip()
                if element and element not in elements:
                    fail(f"{package.name}: element {element} of rubriek {code} is not in the GSP")
                fields[field] = element or None
            sections[-1]["rubrieken"].append({"code": code, "label": sentence(label), **fields})
        else:
            fail(f"{package.name}: cell A{row} holds {code!r}, neither a section nor a rubriek")
    if not sections or any(not s["rubrieken"] for s in sections):
        fail(f"{package.name}: a section without rubrieken")
    sources = [(f"{package.name}/{member}", hashlib.sha256((package / member).read_bytes()).hexdigest())
               for member in (PRESENTATION, GSP)]
    return {"package": package.name, "year": int(year.group(1)), "sources": sources, "sections": sections}


def rounding_source():
    """Returns the page and sha256 of the rule that the aangifte takes whole euros, rounded in the
    vereniging's favour, after checking the page still says so."""
    page = ODB.parent / ROUNDING_PAGE
    raw = page.read_bytes()
    text = html.unescape(re.sub(r"<[^>]+>", " ", raw.decode("utf-8")))
    if ROUNDING not in " ".join(text.split()):
        fail(f"{ROUNDING_PAGE} no longer rounds the aangifte to whole euros as this generator reads it")
    return ROUNDING_PAGE, hashlib.sha256(raw).hexdigest()


def rust_str(text):
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'


def ts_str(text):
    return "'" + text.replace("\\", "\\\\").replace("'", "\\'") + "'"


def rust(forms, rounding):
    out = ["// @generated by scripts/rules/btw-rubrieken.py from the ODB OB-aangifte packages; do not edit.",
           "",
           "//! The rubrieken of the aangifte omzetbelasting, one form per ODB package.",
           "",
           "use laravel::time::civil::date;",
           "",
           "use super::{BtwForm, BtwRubriek, BtwSection};",
           "",
           "/// Every form version, the oldest first.",
           "pub static FORMS: &[BtwForm] = &["]
    for form in forms:
        out += ["    BtwForm {",
                f"        package: {rust_str(form['package'])},",
                f"        valid_from: date({form['year']}, 1, 1),",
                f"        valid_until: date({form['year']}, 12, 31),",
                "        sources: &["]
        out += [f"            ({rust_str(path)}, {rust_str(sha)})," for path, sha in form["sources"]]
        out += ["        ],", "        sections: &["]
        for section in form["sections"]:
            out += ["            BtwSection {",
                    f"                number: {rust_str(section['number'])},",
                    f"                label: {rust_str(section['label'])},",
                    "                rubrieken: &["]
            for rubriek in section["rubrieken"]:
                fields = ", ".join(f"{field}: {f'Some({rubriek[field]})' if rubriek[field] else 'None'}"
                                   for field in ("omzet", "btw"))
                out.append(f"                    BtwRubriek {{ code: {rust_str(rubriek['code'])}, "
                           f"label: {rust_str(rubriek['label'])}, {fields} }},")
            out += ["                ],", "            },"]
        out += ["        ],", "    },"]
    out.append("];")
    out += ["",
            "/// The page that lets the aangifte round every amount to whole euros in the vereniging's favour,",
            "/// with its sha256.",
            f"pub const ROUNDING_SOURCE: (&str, &str) = ({rust_str(rounding[0])}, {rust_str(rounding[1])});"]
    return "\n".join(out) + "\n"


def typescript(forms):
    labels = {(s["number"], s["label"], tuple((r["code"], r["label"]) for r in s["rubrieken"]))
              for f in forms for s in f["sections"]}
    first = forms[-1]["sections"]
    if len(labels) != len(first):
        fail("the packages label their rubrieken differently; the UI needs a label per form version")
    out = ["// @generated by scripts/rules/btw-rubrieken.py from the ODB OB-aangifte packages; do not edit.",
           "// Sources: " + ", ".join(dict.fromkeys(sha for f in forms for _, sha in f["sources"])),
           "",
           "/** The Dutch label of every rubriek of the aangifte omzetbelasting. */",
           "export const rubrieken = {"]
    out += [f"    '{r['code']}': {ts_str(r['label'])}," for s in first for r in s["rubrieken"]]
    out += ["};", "", "/** The Dutch heading of every section of the aangifte omzetbelasting. */",
            "export const sections = {"]
    out += [f"    {s['number']}: {ts_str(s['label'])}," for s in first]
    out.append("};")
    return "\n".join(out) + "\n"


def main():
    packages = sorted(p for p in ODB.glob("Omzetbelasting-Aangifte-*") if p.is_dir())
    if not packages:
        fail(f"no OB-aangifte package under {ODB}")
    forms = sorted((read_form(p) for p in packages), key=lambda f: f["year"])
    if len({f["year"] for f in forms}) != len(forms):
        fail("two packages serve the same tax year")
    RUST.write_text(rust(forms, rounding_source()), encoding="utf-8")
    TS.write_text(typescript(forms), encoding="utf-8")


if __name__ == "__main__":
    main()
