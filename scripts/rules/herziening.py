# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
"""Writes the herziening of the btw on fixed assets and their bewaartermijn from the vendored law.

Usage: python3 -I scripts/rules/herziening.py

Reads every docs/specs/wetten-overheid/BWBR0002634_<toestand>.xml (the Uitvoeringsbeschikking
omzetbelasting 1968) for article 13: the number of boekjaren after the year of ingebruikname in
which the deduction is herzien and the share of each year (lid 2 for an onroerende zaak, lid 3 for a
roerende zaak or an investeringsdienst), the least vergoeding of an investeringsdienst (lid 1 onder
c), and the tolerance and the KOR floor of lid 4, each valid from the article's `inwerking` date.
Reads BWBR0002629_<toestand>.xml (the Wet OB 1968) for article 34a, the years the records of an
onroerende zaak are kept after the year of ingebruikname. Writes src/rules/herziening.rs with the
sha256 of every file read. A rule stays valid until the next toestand that changes it; the last one
has no end. Python's standard library only.
"""
import hashlib
import re
import sys
import xml.etree.ElementTree as ET
from datetime import date
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LAWS = ROOT / "docs/specs/wetten-overheid"
RUST = ROOT / "src/rules/herziening.rs"

NUMBERS = {"vier": 4, "negen": 9}
SHARES = {"vijfde": 5, "tiende": 10}


def fail(message):
    sys.exit(f"herziening: {message}")


def article(path, label):
    """Returns the text and the `inwerking` date of the article `label` of the law at `path`."""
    tree = ET.parse(path)
    found = [node for node in tree.iter("artikel") if node.get("label") == label]
    if len(found) != 1:
        fail(f"{path.name} has {len(found)} articles {label!r}")
    node = found[0]
    # The text of the leden only, without the publication data the XML appends.
    parts = [" ".join("".join(al.itertext()).split()) for al in node.iter("al")]
    return " ".join(parts), date.fromisoformat(node.get("inwerking"))


def toestanden(bwb):
    files = sorted(LAWS.glob(f"{bwb}_*.xml"))
    if not files:
        fail(f"no vendored {bwb}")
    return files


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def euros(text):
    return int(text.replace(".", "")) * 100


def search(pattern, text, path, what):
    found = re.search(pattern, text)
    if not found:
        fail(f"{path.name}: {what} is not in the words this generator reads")
    return found


def main():
    rules = []
    sources = []
    for path in toestanden("BWBR0002634"):
        text, since = article(path, "Artikel 13")
        onroerend = search(r"wordt de aftrek herzien in elk van de (\w+) boekjaren, volgende op dat waarin de "
                           r"ondernemer het goed is gaan gebruiken\. De herziening geschiedt telkens voor een (\w+) "
                           r"gedeelte", text, path, "lid 2")
        roerend = search(r"wordt de aftrek herzien in elk van de (\w+) boekjaren, volgende op dat waarin de "
                         r"ondernemer het goed of de investeringsdienst is gaan gebruiken\. De herziening geschiedt "
                         r"telkens voor een (\w+) gedeelte", text, path, "lid 3")
        dienst = search(r"investeringsdiensten waarvan de vergoeding ten minste € ([\d.]+) bedraagt", text, path,
                        "lid 1 onder c")
        tolerance = search(r"niet meer dan (\w+) percent verschilt van de in aftrek gebrachte belasting", text, path,
                           "the tolerance of lid 4")
        kor = search(r"achterwege blijft wanneer het bedrag van de herziening in dat boekjaar minder is dan € ([\d.]+)\.",
                     text, path, "the KOR floor of lid 4")
        if tolerance.group(1) != "tien":
            fail(f"{path.name}: lid 4 names a tolerance of {tolerance.group(1)} percent")
        words = [onroerend.group(1), onroerend.group(2), roerend.group(1), roerend.group(2)]
        if words[0] not in NUMBERS or words[2] not in NUMBERS or words[1] not in SHARES or words[3] not in SHARES:
            fail(f"{path.name}: article 13 counts in words this generator does not know: {words}")
        current = {
            "onroerend_years": NUMBERS[words[0]],
            "onroerend_share": SHARES[words[1]],
            "roerend_years": NUMBERS[words[2]],
            "roerend_share": SHARES[words[3]],
            "dienst_cents": euros(dienst.group(1)),
            "tolerance_percent": 10,
            "kor_cents": euros(kor.group(1)),
        }
        sources.append((path.relative_to(ROOT).as_posix(), sha256(path)))
        if rules and {k: rules[-1][k] for k in current} == current:
            continue
        if rules:
            rules[-1]["until"] = since
        rules.append({**current, "from": since, "until": None,
                      "source": f"Uitvoeringsbeschikking OB 1968 art. 13 ({path.name})"})

    bewaren = []
    for path in toestanden("BWBR0002629"):
        text, since = article(path, "Artikel 34a")
        years = search(r"onroerende zaken en rechten waaraan deze zijn onderworpen gedurende (\w+) jaren, volgende op "
                       r"het jaar waarin hij het goed is gaan gebruiken, te bewaren", text, path, "article 34a")
        if years.group(1) not in NUMBERS:
            fail(f"{path.name}: article 34a counts {years.group(1)!r} years")
        sources.append((path.relative_to(ROOT).as_posix(), sha256(path)))
        if bewaren and bewaren[-1]["years"] == NUMBERS[years.group(1)]:
            continue
        if bewaren:
            bewaren[-1]["until"] = since
        bewaren.append({"years": NUMBERS[years.group(1)], "from": since, "until": None,
                        "source": f"Wet OB 1968 art. 34a ({path.name})"})

    def rust_date(day):
        return f"date({day.year}, {day.month}, {day.day})"

    def until(rule):
        return f"Some({rust_date(rule['until'])})" if rule["until"] else "None"

    lines = [
        "// @generated by scripts/rules/herziening.py from the vendored Uitvoeringsbeschikking OB 1968 and",
        "// Wet OB 1968; do not edit.",
        "",
        "//! The herziening of the btw on fixed assets (Uitvoeringsbeschikking OB 1968 art. 13) and the",
        "//! bewaartermijn of the records of an onroerende zaak (Wet OB 1968 art. 34a).",
        "",
        "use laravel::time::civil::date;",
        "",
        "use super::{Herziening, OnroerendBewaren};",
        "",
        "/// Every file the generator read, with its sha256.",
        "pub static SOURCES: &[(&str, &str)] = &[",
    ]
    for path, digest in sources:
        lines.append(f'    ("{path}", "{digest}"),')
    lines += ["];", "", "/// Every version of the herziening with its validity, the oldest first.",
              "pub static HERZIENING: &[Herziening] = &["]
    for rule in rules:
        lines += [
            "    Herziening {",
            f"        onroerend_years: {rule['onroerend_years']},",
            f"        onroerend_share: {rule['onroerend_share']},",
            f"        roerend_years: {rule['roerend_years']},",
            f"        roerend_share: {rule['roerend_share']},",
            f"        investeringsdienst_cents: {rule['dienst_cents']},",
            f"        tolerance_percent: {rule['tolerance_percent']},",
            f"        kor_cents: {rule['kor_cents']},",
            f"        valid_from: {rust_date(rule['from'])},",
            f"        valid_until: {until(rule)},",
            f'        source: "{rule["source"]}",',
            "    },",
        ]
    lines += ["];", "", "/// Every version of the bewaartermijn of art. 34a with its validity, the oldest first.",
              "pub static ONROEREND_BEWAREN: &[OnroerendBewaren] = &["]
    for rule in bewaren:
        lines += [
            "    OnroerendBewaren {",
            f"        years: {rule['years']},",
            f"        valid_from: {rust_date(rule['from'])},",
            f"        valid_until: {until(rule)},",
            f'        source: "{rule["source"]}",',
            "    },",
        ]
    lines += ["];", ""]
    RUST.write_text("\n".join(lines), encoding="utf-8")


main()
