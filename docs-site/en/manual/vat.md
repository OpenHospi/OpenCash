<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Btw and vpb

Btw is the Dutch VAT and vpb the Dutch corporate income tax. OpenCash makes the figures for your btw return. You file the return yourself with the Belastingdienst; OpenCash files nothing. The treasurer sets everything up under **Settings**, **Btw and vpb**.

## Btw status

An association is liable for btw, uses the small business scheme (KOR) or is not liable for btw. What you chose at signup is the status from the first financial year.

![Btw and vpb in the settings](/screenshots/en/btw-instellingen.webp)

1. Choose **Change** at **Btw status**.
2. Choose a **Start date**.
3. Choose **Liable for btw**, **KOR** or **Not liable for btw**.
4. Choose **Record status**.

An earlier status keeps applying to entries before the start date. When the association has had more than one status, a table under **Btw status** shows the history. Only with the status liable for btw does an entry ask for a btw rate (see [Booking](./booking.md#btw)).

When the association is liable for btw or uses the KOR, you enter the Belastingdienst's **Btw-id** and **Omzetbelastingnummer** under **Btw numbers** and choose **Save**. A field you leave empty removes that number. OpenCash checks the btw-id with VIES, the EU's system. When VIES does not know it, OpenCash saves it anyway, with a warning.

## Vpb, stock and book sales

Under **Extra accounts** you switch on what applies to your association. An association that is not liable for btw sees only **Liable for vpb**.

- **Liable for vpb:** only when the association runs a business. The accounts for corporate income tax then show.
- **Stock** and **Book sales:** the accounts for them then show.

OpenCash makes no vpb return. The Balance sheet and the Income and expenditure report give the figures for your own return.

## The btw overview

Under **Reports**, **Btw** you choose the **Return period**. You see the boxes (rubrieken) of the return with the turnover and the btw, as the Belastingdienst lays them out for that year, and the **Total to pay or reclaim**. Each amount shows in whole euros, as you enter it in the return: rounded in the association's favour, so turnover and btw owed down and voorbelasting (input btw) up. The total follows from those rounded amounts. Where the rounding changes an amount, the exact amount shows small beneath it. Click an amount for the lines behind it. You can export to Excel, CSV and PDF.

![The btw overview of a return period](/screenshots/en/btw-overzicht.webp)

## Mark a return period as filed

When you have filed the return, open the period under **Reports**, **Btw** and choose **Mark as filed**. Enter the date under **Filed on** and choose **Filed**. The period then shows **Filed on** with the date. A filed period takes no new entries with btw. A correction goes into the next return or a supplementary return. **Remove the mark** undoes it.

When your association switched from another package, the periods before the switch show as **Filed elsewhere, date unknown**.

## VAT adjustment

When the association deducted VAT on a fixed asset, you check each year of the adjustment term whether that still holds. See [Fixed assets](./fixed-assets.md#vat-adjustment).
