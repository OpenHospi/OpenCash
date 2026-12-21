<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Mollie

When your association receives members' payments through Mollie, for membership fees or tickets for example, OpenCash reads those payments, the settlements and Mollie's invoices. It is the association's own Mollie account. The treasurer connects it, once the OpenCash team has approved the association.

## Connect

1. Open **Settings**, **Integrations**, choose the Mollie card and choose **Connect**.
2. Sign in at Mollie and give OpenCash every right it asks for.
3. When your chart has more than one account for the Mollie balance, choose the **Mollie balance account** with **Choose account**: the account that tracks the money at Mollie.
4. Check the day at **Read from**. OpenCash reads the Mollie balance from that day; it proposes the first day of the current financial year. **Change** changes it, until something from Mollie is booked. A later day asks for a reason, because payments before it then do not count.
5. When the page shows an **Opening balance** still **To book**, choose the **Contra account** and **Book opening balance**.

![Mollie with an opening balance still to book](/screenshots/en/mollie-beginsaldo.webp)

After that the Mollie page shows the balance at Mollie beside the books. When they differ, the **Difference** shows too.

![Mollie under Integrations, with the balance beside the books](/screenshots/en/mollie.webp)

## Mollie in To process

Mollie shows up in [To process](./to-process.md) in three parts:

- **Mollie:** each day with payments is one proposal. Open it for the payments, refunds and chargebacks. Each payment gets the account you remembered for its payment link or website, or the last choice. Change the account, tick **Remember** for next time and choose **Confirm**.
- **Mollie settlements:** for each payout, the revenue, the costs Mollie withheld and the amount paid out. Choose **Book costs**. The bank line of the payout then proposes the Mollie balance.
- **Mollie invoices:** an association liable for btw deducts the btw on Mollie's monthly invoice with **Deduct btw**.

Movements OpenCash does not book, such as an unauthorised direct debit, are listed apart. Book them yourself and choose **Handled**.

## Book automatically

When the treasurer switches on **Book automatically**, OpenCash books each past day, payout and invoice from Mollie itself once every line has an account. What is not complete stays in To process. Such an entry shows **OpenCash automatically** and who switched it on. When that person is no longer a treasurer, automatic booking stands still until a treasurer switches it on again.

## Mollie and Congressus

When Congressus uses your Mollie account for invoice payments, choose that profile under **Congressus website profile** and choose **Save profile**. With a [Congressus](./congressus.md) connection, OpenCash then books those payments on the receivables, so they pay the invoice and do not count as revenue a second time. The member's [relation](./relations.md) is settled by itself: booking the invoice, or the next Mollie day, moves what the member paid through Mollie off their open item.

## Disconnect

Choose **Disconnect**. OpenCash revokes its access at Mollie. What is booked stays.
