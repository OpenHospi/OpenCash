<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Ponto

With Ponto, OpenCash reads the bank lines itself, without you uploading statements. Ponto is a service of another company. **The association pays Ponto itself**; the prices are at Ponto. The treasurer connects it, once the OpenCash team has approved the association.

## Connect

1. Open **Settings**, **Integrations**, choose the Ponto card and choose **Connect**.
2. Sign in at Ponto, choose your bank and the accounts, and give consent.
3. You come back to OpenCash, which reads the accounts at once.

![Ponto under Integrations](/screenshots/en/ponto.webp)

Every current or savings account in euro becomes a bank account of the association by itself. Another euro account with an IBAN you add yourself with **Add under Bank accounts**; OpenCash then reads it. OpenCash does not read an account without an IBAN or in another currency; the page says so at the account.

## Reading

OpenCash reads the booked lines four times a day, and at once when you choose **Refresh now**. The lines go to [To process](./to-process.md), which also shows the balance according to Ponto, with its time.

Each account reads from a day you choose at **Read from**, with **Change**. An earlier day also reads the lines before it; a later day removes no lines. When you upload a statement as well, OpenCash skips the lines of the days Ponto reads.

When the bank changes a line afterwards, a line that still waits in To process takes the new date, amount and text. A line that is booked already keeps its values; To process then shows what the bank changed, with a link to the entry. Correct the entry when needed and choose **Seen**.

## Renew the bank's consent

Your bank's consent ends after a while. From two weeks before, the Overview shows a notice with **Renew consent**, and a week before the treasurer gets an e-mail. Choose **Renew consent** and confirm it at your bank. When the consent has ended, reading stops until you renew it.

When reading stops for another reason, such as Ponto being unreachable, the notice says why and when OpenCash last read.

## Disconnect

Choose **Disconnect** on the Ponto page. OpenCash ends the connection at Ponto, so Ponto no longer charges for it. What was read stays.
