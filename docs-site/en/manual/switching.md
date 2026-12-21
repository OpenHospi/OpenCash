<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Switching from another package

When you come from another bookkeeping package, you bring your chart of accounts, opening balance and entries with an XML Auditfile Financieel, the XAF file every package makes for the Belastingdienst. When you keep the books in Excel, read [Switching from Excel](./switching-from-excel.md).

::: warning Read the XAF file before you book anything
OpenCash reads an XAF file only while your first financial year has no entry at all. So book nothing, not even a bank line or the opening balance, until the switch is confirmed. As long as it is possible, **Switching from another package?** is the first item of **Get started** on the overview.
:::

## Which files

- The **XAF of the last closed financial year**, for the opening balance and last year's figures.
- When you switch in the middle of the year, also the **XAF of this financial year**, up to the day before your first day in OpenCash.

Choose **version 4.0** when you export if your package offers it, otherwise **version 3.2**. OpenCash reads both. OpenCash does not read a file of an older version, such as 3.1 or 2.0, and says so when you read it in.

If your package split a year over several files (`file.xaf`, `file-2.xaf` and on), choose all files of that year at once.

## Making the XAF file

Each package has its own screens. Follow your package's help page; the table shows where the export is. The packages' pages are in Dutch.

| Package | Where | Help page |
|---|---|---|
| Moneybird | **Instellingen**, **Boekhouding**, **Boekhouding exporteren**, **Auditfile**. The file appears under the bell at the top right. Make it before the year-end closing in Moneybird, or the income statement may be missing. | [Auditfile](https://www.moneybird.nl/helpcenter/nl/articles/207972-auditfile) |
| e-Boekhouden.nl | **Beheer**, **Exporteren**, **Auditfile**. Choose the year, per week or per month (either works) and **Versie 3.2**. OpenCash does not read version 2.0. | [Auditfile](https://www.e-boekhouden.nl/boekhoudtermen/auditfile) |
| SnelStart | In SnelStart Web: **Bestanden downloaden**, choose the year and tick **Auditfiles**. A mail with the link follows within 24 hours. In SnelStart Polaris you get there through the gear and **Auditfile**. | [Bestanden downloaden](https://kennispleinweb.snelstart.nl/nl/bestanden-en-bijlagen-downloaden-in-snelstart-web) |
| Exact Online | Search the Exact Online knowledge base for "auditfile". | [Knowledge base](https://support.exactonline.com/community/s/article/All-All-HNO-Reference-general-importexport-gen-impexp-auditfilefrr?language=en_GB) |
| Visma eAccounting | **Exporteer Auditfile**. eAccounting makes XAF 4.0. | [Product news](https://eaccounting.nl/productnieuws/exportbestand-auditfile-bijgewerkt-naar-versie-xaf-4.0) |
| Conscribo | **Instellingen**, **Inrichting**, **Backup en import**, choose an XAF format and **Maak backup**. | [XAF export](https://www.conscribo.nl/handleiding/Conscribo_algemeen/Inrichting_en_beheer/de_boekhouding_exporteren_naar_xaf_formaat.html/) |

## Reading the files

Read the files on the **Opening balance** page; see [Switch from another package](./opening-balance.md#switch-from-another-package).

A relation with something still open on the switch date comes along with its open items, so Debiteuren and Crediteuren agree at once. Relations with nothing open and documents do not come along. Keep the export of your old package, with the receipts and invoices, with your records.
