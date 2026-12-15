# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
"""Checks default-chart.csv against the RGS 3.9 workbook.

Usage: python3 -I scripts/rgs/check-default-chart.py <Definitieve_versie_RGS_3.9.xlsx> docs/research/default-chart-of-accounts.csv

Per row: the code exists and is active (an Inactief cell holding only whitespace counts
as active); the referentienummer, the short omschrijving, D/C and B/W match the workbook;
the level is bookable (4 or 5; a W code must be a leaf; a B code at level 4 may carry
level-5 mutatie codes); the number is 4 digits, unique, and its first digit fits the side
(0-3 balans, 4-9 W&V); Voorwaarde and Standaard aan hold a known value. The accounts on by
default number 50 to 80. Also prints the RGS selection flags.
"""
import csv, sys
import openpyxl

CONDITIONS = {"altijd", "btw-plichtig", "vpb-plichtig", "voorraad", "boekverkoop"}

def filled(v):
    return v is not None and str(v).strip() not in ("", "0")

def norm_ref(v):
    if v is None:
        return ""
    if isinstance(v, (int, float)) and float(v).is_integer():
        return f"{int(v):07d}"
    s = str(v).strip()
    return s.zfill(7) if s.isdigit() else s

def main(xlsx, chart):
    wb = openpyxl.load_workbook(xlsx, read_only=True)
    ws = wb["Totaal-RGS3.9-def"]
    mkb = {str(r[0]).strip() for r in wb["MKB-RGS3.9-def"].iter_rows(min_row=3, values_only=True) if r[0]}
    rows = list(ws.iter_rows(values_only=True))
    hdr = [str(h).strip() if h else "" for h in rows[1]]
    # Header names repeat (EZ/VOF, WoCo, Zorg): address columns by position.
    rgs = {}
    for r in rows[2:]:
        if not r[0]:
            continue
        rgs[str(r[0]).strip()] = r
    flag_cols = {i: hdr[i] for i in range(8, len(hdr))}
    inactive_col = hdr.index("Inactief")

    def children(code, level):
        return [c for c, r in rgs.items() if c != code and c.startswith(code) and r[7] == level + 1]

    fails, seen, per_rubriek = 0, set(), {}
    with open(chart, encoding="utf-8") as f:
        data = list(csv.DictReader(f))
    for row in data:
        n, code = row["Nummer"], row["RGS code"]
        problems, notes = [], []
        if not (n.isdigit() and len(n) == 4):
            problems.append("number not 4 digits")
        if n in seen:
            problems.append("duplicate number")
        seen.add(n)
        per_rubriek[n[0]] = per_rubriek.get(n[0], 0) + 1
        if row["Voorwaarde"] not in CONDITIONS:
            problems.append(f"unknown Voorwaarde {row['Voorwaarde']}")
        if row["Standaard aan"] not in ("ja", "nee"):
            problems.append(f"Standaard aan {row['Standaard aan']} is not ja or nee")
        notes.append("on" if row["Standaard aan"] == "ja" else "off")
        r = rgs.get(code)
        if r is None:
            problems.append("code not in RGS 3.9")
        else:
            level = r[7]
            if filled(r[inactive_col]):
                problems.append("code is inactive")
            if norm_ref(r[3]) != norm_ref(row["RGS referentienummer"]):
                problems.append(f"referentienummer {norm_ref(r[3])} != {row['RGS referentienummer']}")
            if str(r[4] or "").strip() != row["RGS omschrijving"]:
                problems.append("omschrijving differs")
            if str(r[6] or "").strip() != row["D/C"]:
                problems.append(f"D/C {r[6]} != {row['D/C']}")
            if code[0] != row["B/W"]:
                problems.append(f"B/W {code[0]} != {row['B/W']}")
            kids = children(code, level)
            if level not in (4, 5):
                problems.append(f"level {level} is not bookable (rubriek or group)")
            elif code[0] == "W" and kids:
                problems.append(f"W code at level {level} has {len(kids)} children; book on a leaf")
            elif kids:
                notes.append(f"{len(kids)} level-5 child codes (mutaties or detail)")
            first = int(n[0]) if n[:1].isdigit() else -1
            if (code[0] == "B") != (0 <= first <= 3):
                problems.append("first digit does not match balans/W&V side")
            flags = [name for i, name in flag_cols.items() if i != inactive_col and filled(r[i])]
            notes.append("level " + str(level))
            notes.append("in MKB sheet" if code in mkb else "not in MKB sheet")
            notes.append("flags: " + (",".join(flags) if flags else "none"))
        status = "FAIL" if problems else "PASS"
        fails += bool(problems)
        print(f"{status} {n} {code:<15} " + "; ".join(problems + notes))
    total = len(data)
    on = [r for r in data if r["Standaard aan"] == "ja"]
    plain = [r for r in on if r["Voorwaarde"] == "altijd"]
    print()
    print("accounts per rubriek: " + ", ".join(f"{k}: {v}" for k, v in sorted(per_rubriek.items())))
    print(f"rows {total}; on by default {len(on)} (target 50 to 80): {'PASS' if 50 <= len(on) <= 80 else 'FAIL'}")
    print(f"on by default for a vereniging without btw, vpb or stock: {len(plain)}")
    vereniging_cols = [h for h in hdr if "veren" in h.lower()]
    print("selection columns in the workbook: " + ", ".join(h for h in hdr[8:] if h))
    print("vereniging selection column: " + (", ".join(vereniging_cols) if vereniging_cols else "none"))
    print(f"result: {total - fails} pass, {fails} fail")
    return 1 if fails or not (50 <= len(on) <= 80) else 0

if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2]))
