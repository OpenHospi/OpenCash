---
name: justice-demands-and-legal-hold
description: Every demand is checked first and only what is compelled is given; bookkeeping data only with a rechter-commissaris authorisation (Sv 126ng); no notice for Sv 126n, 126na, 126nc to 126ni; the Belastingdienst under AWR art. 48 is told to the vereniging first; one fixed sentence about deletion for all; the software builds nothing (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

The bestuur of the stichting handles every demand with a one-page procedure
(#117): check form, legal
basis, rechter-commissaris authorisation and scope, then give only what is
compelled, and decrypt only under a written order that names its basis.
OpenCash counts as a communication service (Sv 138g), so bookkeeping data
needs the rechter-commissaris (Sv 126ng lid 2 and 4), and so does data on
religion, politics or health (126nf). A Dutch demand under Sv 126n, 126na
or 126nc to 126ni is kept secret from the vereniging (Sv 126bb lid 5);
under Regulation (EU) 2023/1543 the vereniging is told unless the authority
asks otherwise (art. 5 lid 7); otherwise it is told before processing. A
tax inspector may demand the books from OpenCash (AWR art. 48): OpenCash
tells the vereniging first and asks it to hand over the export. Every
vereniging reads the same sentence on delayed deletion in the
verwerkersovereenkomst (art. 14 lid 4), and an asking vereniging gets only
"Jullie verzoek is ontvangen. Jullie krijgen bericht zodra het verwijderen
klaar is." No 24-hour duty: OpenCash serves only the Netherlands
(Directive (EU) 2023/1544 art. 1 lid 5). The
software holds no register of demands. Nothing of a tenant is deleted while
a preservation order runs; the stichting's bestuur records it as a hold.

**Why:** owner, 2026-12-15; the legal answers on #118; Sv 126ni and Regulation (EU) 2023/1543 art. 10
and 11 order data kept.

**How to apply:** `docs/ARCHITECTURE.md` 4.11 and 4.14. Build nothing for
demands: no register, no decrypt function, no hold switch. Deletion that runs
by itself needs a hold first. Related: [[retention-and-exit]], [[no-support-access]].
