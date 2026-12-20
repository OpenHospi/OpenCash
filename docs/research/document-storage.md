<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Document storage: legible copies, size and where the files live

Documents are the one cost of OpenCash that grows with use. A busy
vereniging-year measured 9.3 MB of database and 398 MB of documents
(`deploy/hetzner/README.md`, "Disk sizing", 2026-12-20), and every kept byte
stays 7 plus 1 years (`docs/ARCHITECTURE.md` 4.11). This page collects the
sources behind three issues: #1166 (shrink a photo to a legible size before
it is stored), #1167 (Hetzner Object Storage) and #1165 (the admin overview
of storage per vereniging and boekjaar). The owner decided on 2026-12-20 that
documents stay on the server's disk until OpenCash has customers; #1167 is
not built now, and its findings below are the path for later.

## 1. May a re-encoded photo stand in for the receipt?

### The law

The bewaarplicht of the vereniging allows a transfer to another carrier,
under three conditions. BW 2:10 lid 4 (`docs/specs/wetten-overheid/BWBR0003045_2026-07-01_0.xml`):

> "De op een gegevensdrager aangebrachte gegevens, uitgezonderd de op papier
> gestelde balans en staat van baten en lasten, kunnen op een andere
> gegevensdrager worden overgebracht en bewaard, mits de overbrenging
> geschiedt met juiste en volledige weergave der gegevens en deze gegevens
> gedurende de volledige bewaartijd beschikbaar zijn en binnen redelijke
> tijd leesbaar kunnen worden gemaakt."

AWR art. 52 lid 5 (`docs/specs/wetten-overheid/BWBR0002320_2026-10-01_0.xml`)
has the same text for tax. For invoices, Wet OB 1968 art. 35b lid 2
(`docs/specs/wetten-overheid/BWBR0002629_2026-01-01_0.xml`) asks that "de
authenticiteit van de herkomst, de integriteit van de inhoud, en de
leesbaarheid van de factuur, op papier of in elektronisch formaat" are
guaranteed until the end of the retention term, and lid 3 defines
"integriteit van de inhoud" as "de krachtens deze wet voorgeschreven inhoud
van de factuur die geen wijzigingen heeft ondergaan". Art. 35d defines an
elektronische factuur as one "in elektronisch formaat ... verstrekt en
ontvangen".

### The government's guidance

- The Belastingdienst's brochure "Uw geautomatiseerde administratie en de
  fiscale bewaarplicht" (`AL 040 - 1Z*14FD`, July 2026; cache only, pinned in
  `docs/specs/retention-guidance/PROVENANCE.md`) replaces `al0401z13fd`,
  whose URL answers 404. Section 2.2.2 allows conversion of every record
  but a paper balans and staat van baten en lasten, on five conditions:
  "U zet álle gegevens over. U zet de gegevens inhoudelijk juist over. De
  nieuwe gegevensdrager is tijdens de hele bewaartermijn beschikbaar. U
  kunt de geconverteerde gegevens binnen redelijke tijd (re)produceren en
  leesbaar maken. Een controle van de geconverteerde gegevens kan binnen
  redelijke termijn plaatsvinden." A scan carries every page, front and
  back; an echtheidskenmerk that cannot be converted is compensated "met
  technische en/of organisatorische maatregelen", for example by matching
  the invoice to its payment on a bank statement. "Voldoet u aan de
  voorwaarden? Dan hoeft u de originele gegevens niet te bewaren na een
  conversie." The vendored pages `administratie-bewaren` and
  `administratie-opzetten` (`docs/specs/belastingdienst/pages/`) add that
  data "op papier of in digitale vorm" belong to the administration.
- The RVO page "Facturen maken en versturen" on Ondernemersplein (cache
  only, pinned in `docs/specs/retention-guidance/PROVENANCE.md`) says: "U
  bewaart facturen in de vorm waarin u ze heeft verstuurd of ontvangen. U
  mag facturen en bonnetjes scannen en digitaal bewaren. Deze moeten dan
  wel de juiste en volledige weergaven van het origineel zijn."

### What follows

- A photo of a paper receipt is already a conversion of the paper. A second
  encoding of that photo is lawful when every fact the receipt carries stays
  readable: supplier, date, the amounts and the btw. The test
  `a_receipt_photo_is_kept_small_and_legible` (`tests/it/documents.rs`)
  pins that on a synthetic receipt: every glyph of supplier, date and
  amount is read back from the kept file.
- A PDF, and an e-invoice once #28 reads one, is kept byte for byte. It is
  the electronic form the vereniging received, and the integrity of its
  content (Wet OB art. 35b lid 3 onder b) is easiest to show on the
  original bytes.
- An image that is itself an e-invoice (a supplier that mails a PNG) is
  rare. OpenCash treats every JPEG, PNG, WebP or HEIC upload as a photo and
  re-encodes it; the prescribed content stays legible, so its integrity in
  the sense of art. 35b lid 3 holds. This is recorded so a reviewer can
  challenge it.

## 2. Format and quality that keep a receipt legible

- **Format: baseline JPEG** (ISO/IEC 10918-1). The Nationaal Archief lists
  JPEG as an acceptable format for images, and JPEG is on the "pas toe of
  leg uit" list of the Forum Standaardisatie ("National Archives of the
  Netherlands preferred and acceptable formats", version 1.0, November
  2016: images preferred as TIFF or PNG, acceptable as JPEG, JPG, JP2 or
  JPX; cache only, pinned in `docs/specs/retention-guidance/PROVENANCE.md`).
  Every viewer on every device opens it, which
  serves "binnen redelijke tijd leesbaar" for 8 years. WebP and AVIF are
  smaller, but `image` 0.25 writes WebP only lossless and an AVIF encoder
  adds a large dependency; neither is on the Nationaal Archief's list.
- **Resolution:** the longest side is 2000 pixels. A till receipt of 8 cm
  across a 3:1 photo then gets about 600 pixels for the paper's width, so a
  2 mm digit gets about 15 pixels: legible.
- **Quality and size:** quality 80 first. A phone photo with sensor grain
  can still exceed 400 KB at that quality, which is why #1166 adds a fixed
  ceiling: OpenCash steps the quality down to 70 and 60, and when that is
  not enough it shrinks the image by a fifth and tries again. Text keeps its
  pixels as long as possible; only a very grainy photo loses resolution.
  400 KB is the owner's figure of 2026-12-15 (`docs/ARCHITECTURE.md` 4.10).
  The same ceiling holds for the preview pages drawn from a PDF.

## 3. A safe decoder and encoder in Rust

Checked live on crates.io on 2026-12-20:

| Crate | Version | Licence | Role |
|---|---|---|---|
| `image` | 0.25.10 (newest) | MIT OR Apache-2.0 | decodes JPEG (through `zune-jpeg` 0.5.17), PNG and WebP; encodes JPEG |
| `zune-heic` | 0.5.1 (newest) | MIT OR Apache-2.0 OR Zlib | decodes HEIC in Rust, without libheif or other C code |

All are already in `Cargo.lock`; #1166 adds no dependency. The protection
against a decompression bomb is in place since #47 and #105
(`src/models/document/preview.rs`):

- the canvas is read from the header and refused above 12,000 pixels per
  side or 200 MB of pixels (`image::Limits`, and the same checks before
  `zune-heic` decodes), with the negative test
  `a_photo_too_large_to_decode_is_refused` (a PNG and a HEIC that claim a
  huge canvas);
- every read runs in one of two slots and is stopped after 10 seconds
  (OWASP ASVS 5.0 15.2.2), with `a_pdf_that_draws_too_slowly_is_stopped_at_the_limit`
  and `an_upload_that_finds_no_decode_slot_is_refused_as_busy`;
- the upload is at most 10 MB.

The size ceiling adds at most a few encodes of an image of at most
2000 by 2000 pixels, within the same 10 seconds.

## 4. The measurement, before and after the ceiling

The opt-in test `sizing::one_busy_vereniging_year` uploads 600 synthetic
phone photos of 2.7 MB with sensor grain and 400 invoice PDFs.

| | Kept pages (photos and drawn PDF pages) | Documents in all |
|---|---|---|
| Before #1166 (2026-12-20) | 394 MB | 398 MB |
| With the 400 KB ceiling (2026-12-20) | 378.5 MB | 382.4 MB |

The ceiling trims 4%: the synthetic photos landed just above 400 KB at
quality 80 and now sit at or below it. The photos take at most
600 × 400 KB = 245.8 MB, so the 600 drawn PDF pages take at least 133 MB,
against 2.3 MB for the PDF originals themselves. A drawn preview page is
about 60 times the PDF page it shows (section 6).

## 5. Where the files live

### Now: the server's disk (owner, 2026-12-20)

Documents are written through the framework's file storage to the `local`
disk, `/var/lib/opencash/storage` on the app server (`FILESYSTEM_DISK=local`,
`deploy/hetzner/root/usr/local/sbin/opencash-first-boot`). The 80 GB disk
alerts at 70% (`opencash-backup-check`). With documents on it, 50 GB of
usable room at 394.3 MB per vereniging-year (382.4 MB of documents, 9.3 MB
of database and last night's dump of 2.6 MB) holds about 127
vereniging-years: some 42 busy verenigingen with 3 boekjaren. The signals to revisit are the 70% alert and
the admin overview of #1165, which shows the stored bytes per vereniging and
boekjaar.

The nightly backup (`opencash-backup`) copies the database and the OpenBao
snapshot to the NBG1 bucket; it does not copy `/var/lib/opencash/storage`.
Documents on the disk are therefore in no backup today. That gap is outside
#1166 and #1165 and is reported to the tracker.

### Later: Hetzner Object Storage (#1167)

- **Framework first.** laravel-rust 0.4 has an S3-compatible disk behind the
  crate feature `s3` (`docs/specs/laravel-rust-docs/crate/docs/filesystem.md`,
  "S3-compatible disks"): `FILESYSTEM_DISK=s3` with `AWS_ENDPOINT`, or an
  `S3Disk` with `.endpoint(..)`, `.connect_timeout(..)` and `.timeout(..)`
  ("Timeouts"). A read-through disk ("Read-through disks") reads the bucket
  first and falls back to the local disk, so documents can move while the
  app runs. The feature is not enabled in `Cargo.toml` today.
- **Encryption stays as it is.** Every file is sealed with AES-256-GCM under
  the vereniging's data key before `storage::put`; the bucket only sees
  ciphertext, and the keys stay in OpenBao.
- **Hetzner Object Storage** (<https://docs.hetzner.com/storage/object-storage/overview>,
  <https://www.hetzner.com/storage/object-storage/>, read 2026-12-20):
  locations FSN1, NBG1 and HEL1 (`<location>.your-objectstorage.com`);
  €6.49 a month excl. btw with 1 TB of storage and 1 TB of egress included,
  then €0.0087 per TB-hour (about €6.35 per TB-month) and €1 per TB of
  egress; ingress, traffic inside `eu-central` and S3 operations are free;
  every object is billed as at least 64 kB; 750 requests per second per
  bucket and per source IP, 50,000,000 objects and 100 TB per bucket. The
  endpoints are HTTPS. The same account already holds the NBG1 backup
  bucket, so documents share the base price and its included terabyte.
- **The 64 kB minimum matters:** a document is an original plus one preview
  per page, each its own object. Storing a document as one object, or the
  pages together, keeps small previews from being billed as 64 kB each.

### Cost per 1,000 verenigingen with 3 boekjaren

3,000 vereniging-years, excl. btw, documents only:

| | Per vereniging-year | 3,000 vereniging-years | On the server's disk | In Object Storage |
|---|---|---|---|---|
| Before #1166 | 398 MB | 1,194 GB | does not fit the 80 GB disk | €6.49 + 0.19 TB × €6.35 ≈ €7.70 a month |
| With the ceiling | 382.4 MB | 1,147 GB | does not fit the 80 GB disk | €6.49 + 0.15 TB × €6.35 ≈ €7.42 a month |

The nightly dumps add 35 × 2.6 MB per vereniging, about 91 GB for 1,000
verenigingen, to the same bucket. Hetzner does not show a Volume price per
GB on its public block-storage page (read 2026-12-20), so a larger disk is
priced in the Cloud Console when it comes to that.

## 6. The larger lever: the drawn PDF pages

Each PDF kept its original and up to 20 JPEG previews, drawn at upload at
2000 pixels on the longest side. The same test, with the files split by
kind (2026-12-20):

| Files | Count | Size |
|---|---|---|
| PDF originals | 400 | 2.3 MB |
| drawn PDF pages | 600 | 148.0 MB |
| photos | 600 | 230.4 MB |
| bank files | 50 | 1.6 MB |
| total | | 382.4 MB |

The drawn pages were 39% of the files and 64 times the PDFs they were drawn
from, while holding nothing the PDF does not. Since #1210 OpenCash draws a
page when someone views it, from the PDF it keeps anyway, within the limits
of an upload, and stores only the one file per document. A busy
vereniging-year then takes 234.4 MB of files, and every nightly archive in
the backup bucket shrinks by the same share.
