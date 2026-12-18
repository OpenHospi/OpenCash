# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
"""Writes the limits and hourly norms of the vrijwilligersregeling from the vendored sources.

Usage: python3 -I scripts/rules/vrijwilligersregeling.py

Reads every docs/specs/wetten-overheid/BWBR0002471_<toestand>.xml (the Wet op de loonbelasting
1964) for article 2 lid 6: the amounts per month and per calendar year. Lid 7 replaces them at the
start of every calendar year, so a toestand's amounts hold for the calendar year of the article's
`inwerking` date only; a year no toestand starts has no limits and stays unknown. Reads the
Belastingdienst page "Vrijwilligersregeling" of each year
(docs/specs/belastingdienst/pages/sv-vrijwilligersregeling*.html) for the hourly norms, which no
law states, and checks the page's limits against the law's. Writes src/rules/vrijwilligersregeling.rs
with the sha256 of every file read. Years before 2024 are left out: OpenCash supports the rules
from tax year 2024 on. Python's standard library only.
"""
import hashlib
import html
import re
import sys
import xml.etree.ElementTree as ET
from datetime import date
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LAWS = ROOT / "docs/specs/wetten-overheid"
PAGES = ROOT / "docs/specs/belastingdienst/pages"
RUST = ROOT / "src/rules/vrijwilligersregeling.rs"
FIRST_YEAR = 2024


def fail(message):
    sys.exit(f"vrijwilligersregeling: {message}")


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def euros(text):
    """Returns the cents of an amount written as `2.200` or `5,75`."""
    whole, _, cents = text.replace(".", "").partition(",")
    return int(whole) * 100 + int(cents.ljust(2, "0") or 0)


def lid_six(path):
    """Returns the text of article 2 lid 6 and the article's `inwerking` date."""
    tree = ET.parse(path)
    found = [node for node in tree.iter("artikel") if node.get("label") == "Artikel 2"]
    if len(found) != 1:
        fail(f"{path.name} has {len(found)} articles 2")
    for lid in found[0].iter("lid"):
        number = lid.find("lidnr")
        if number is not None and "".join(number.itertext()).strip().rstrip(".") == "6":
            text = " ".join(" ".join("".join(al.itertext()).split()) for al in lid.iter("al"))
            return text, date.fromisoformat(found[0].get("inwerking"))
    fail(f"{path.name}: article 2 has no lid 6")


def page_text(path):
    raw = path.read_text(encoding="utf-8")
    raw = re.sub(r"<script.*?</script>|<style.*?</style>", " ", raw, flags=re.S)
    return " ".join(html.unescape(re.sub(r"<[^>]+>", " ", raw)).split())


def main():
    sources = []
    limits = {}
    files = sorted(LAWS.glob("BWBR0002471_*.xml"))
    if not files:
        fail("no vendored Wet LB 1964")
    for path in files:
        text, since = lid_six(path)
        found = re.search(
            r"gezamenlijke waarde van ten hoogste € ([\d.,]+) per maand en € ([\d.,]+) per kalenderjaar", text
        )
        if not found:
            fail(f"{path.name}: lid 6 names no amounts in the words this generator reads")
        sources.append((path.relative_to(ROOT).as_posix(), sha256(path)))
        if since.year < FIRST_YEAR:
            continue
        amounts = (euros(found.group(1)), euros(found.group(2)))
        known = limits.get(since.year)
        if known and known["amounts"] != amounts:
            fail(f"{path.name} names other amounts for {since.year} than {known['file']}")
        if not known:
            limits[since.year] = {"amounts": amounts, "file": path.name}

    norms = {}
    pages = sorted(PAGES.glob("sv-vrijwilligersregeling*.html"))
    if not pages:
        fail("no vendored page Vrijwilligersregeling")
    for path in pages:
        text = page_text(path)
        year = re.search(
            r"In (\d{4}) is de vergoeding aan een vrijwilliger niet hoger dan € ([\d.,]+) per maand "
            r"en niet hoger dan € ([\d.,]+) per jaar\.",
            text,
        )
        norm = re.search(
            r"mag het uurloon niet hoger zijn dan € ([\d.,]+) als de vrijwilliger 21 jaar of ouder is\. "
            r"Voor vrijwilligers die jonger zijn dan 21 jaar, geldt een maximumuurloon van € ([\d.,]+)\.",
            text,
        )
        if not year or not norm:
            fail(f"{path.name}: the page names no year, limits or hourly norms in the words this generator reads")
        sources.append((path.relative_to(ROOT).as_posix(), sha256(path)))
        calendar_year = int(year.group(1))
        law = limits.get(calendar_year)
        if law and law["amounts"] != (euros(year.group(2)), euros(year.group(3))):
            fail(f"{path.name} names other limits for {calendar_year} than {law['file']}")
        if calendar_year in norms:
            fail(f"{path.name} and {norms[calendar_year]['file']} both describe {calendar_year}")
        if calendar_year >= FIRST_YEAR:
            norms[calendar_year] = {"adult": euros(norm.group(1)), "young": euros(norm.group(2)), "file": path.name}

    lines = [
        "// @generated by scripts/rules/vrijwilligersregeling.py from the vendored Wet LB 1964 and"
        " Belastingdienst pages; do not edit.",
        "",
        "//! The limits of the vrijwilligersregeling (Wet LB 1964 art. 2 lid 6 and 7) and the hourly norms",
        "//! the Belastingdienst publishes for it, per calendar year from 2024 on.",
        "",
        "use super::{Uurnorm, VrijwilligersGrenzen};",
        "",
        "/// Every file the generator read, with its sha256.",
        "pub static SOURCES: &[(&str, &str)] = &[",
    ]
    for path, digest in sources:
        lines.append(f'    ("{path}", "{digest}"),')
    lines += ["];", "", "/// The limits of each calendar year a toestand of the law starts, the oldest first.",
              "pub static GRENZEN: &[VrijwilligersGrenzen] = &["]
    for year in sorted(limits):
        month, per_year = limits[year]["amounts"]
        lines += [
            "    VrijwilligersGrenzen {",
            f"        year: {year},",
            f"        month_cents: {month},",
            f"        year_cents: {per_year},",
            f'        source: "Wet LB 1964 art. 2 lid 6 ({limits[year]["file"]})",',
            "    },",
        ]
    lines += ["];", "", "/// The hourly norms of each calendar year a vendored page describes, the oldest first.",
              "pub static UURNORMEN: &[Uurnorm] = &["]
    for year in sorted(norms):
        lines += [
            "    Uurnorm {",
            f"        year: {year},",
            f"        adult_cents: {norms[year]['adult']},",
            f"        young_cents: {norms[year]['young']},",
            f'        source: "Belastingdienst, Vrijwilligersregeling ({norms[year]["file"]})",',
            "    },",
        ]
    lines += ["];", ""]
    RUST.write_text("\n".join(lines), encoding="utf-8")


main()
