<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Bank accounts and statements

Bank lines come into OpenCash with a statement you download at your bank and upload here, or by themselves through [Ponto](./ponto.md). Uploading always works, next to Ponto too.

## Add a bank account

The treasurer records every account of the association under **Settings**, **Bank accounts**. A cash box is switched on in the [chart of accounts](./chart-and-years.md).

![Bank accounts in the settings](/screenshots/en/bankrekeningen.webp)

1. Choose **Add account**.
2. Choose the bank's **Ledger account**, enter the **IBAN**, and optionally a **Cost centre (optional)** when the account belongs to one commissie. The list shows the bank accounts that are on in the chart of accounts and have no IBAN yet.
3. Tick **This account is in the association's name.** and choose **Add account**.

A board member's private account does not belong here. OpenCash recognises the bank from the IBAN and shows its logo.

## Which banks

OpenCash reads the **camt.053** format (also written CAMT.053). These banks offer it:

| Bank | Notes |
|---|---|
| ABN AMRO | See ABN AMRO's page [Exporteren naar je boekhoudprogramma](https://www.abnamro.nl/nl/zakelijk/internet-bankieren/bestanden-downloaden.html). |
| ING | Choose the CAMT.053 format when you download the transactions. |
| Rabobank | See Rabobank's page [Informatie over bestandsformaten](https://www.rabobank.nl/bedrijven/service/online-bankieren/informatie-over-bestandsformaten). |
| de Volksbank: ASN Bank, SNS, RegioBank | The ASN Bank download is a ZIP file; upload it as it is. |
| Triodos Bank | Choose the CAMT.053 format when you download. |

bunq and Qonto are not supported: they publish no description of their export format, and OpenCash builds a reader only against such a description. OpenCash does not read CSV or MT940 either. For those banks, use Ponto if your bank is available there.

## Download and upload a statement

<video controls preload="metadata" width="1440" height="900" aria-label="Video: upload a statement and book its bank lines">
  <source src="/videos/en/afschrift-verwerken.webm" type="video/webm">
  <track kind="captions" src="/videos/en/afschrift-verwerken.vtt" srclang="en" label="English" default>
</video>

1. In your bank's online banking, download the transactions of a period in the camt.053 format. Start where the previous statement ended.
2. In OpenCash, open **Entries**, **To process** and choose **Upload statement**.
3. Choose the file: one camt.053 file, or a ZIP file of camt.053 files, together at most 10 MB.

Only the treasurer uploads. OpenCash reads each line once: upload the same statement again and nothing is added twice. The lines then wait in [To process](./to-process.md).

OpenCash refuses:

- a statement of an account that is not under **Bank accounts**;
- a ZIP file with a password, or with an archive inside;
- a file with known malware.

When a statement does not follow on from the previous one, To process shows **The statement does not follow on from the previous one.** Upload the statement of the missing days.

## Check the balance

At the top of To process, each account shows the **Bank balance** of the last statement, the **Ledger balance** and the **Difference**. When everything is processed, it shows **Reconciled**.
