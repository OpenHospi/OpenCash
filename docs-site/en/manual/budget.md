<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Budget

The budget (begroting) sets the budgeted income and expenses of a financial year per cost centre. The treasurer enters it under **Settings**, **Budget**. Everyone with a role can read it.

## Enter a budget

1. Choose **New version**. The first version is called **Budget**. When the general meeting has adopted it already, enter the **Date of the general meeting decision** too. Choose **Save**.
2. For each cost centre, enter the **Budgeted income** and **Budgeted expenses**, and at the bottom the amount for **Contingency**. OpenCash works out the **Balance** itself.
3. Choose **Save**.

Until the general meeting (ALV) adopts it, the version is provisional and you can keep changing it.

![A provisional version of the budget](/screenshots/en/begroting.webp)

## Adopt and revise

1. When the general meeting has adopted the budget, choose **Adopt**.
2. Choose the **Date of the general meeting decision** and choose **Adopt**.

An adopted version no longer changes. When something has to change, choose **New version**, such as a revised budget for the mid-year meeting. It starts as a copy of the version before.

## Budget against actual

The **Cost centres** report under **Reports** sets the budget beside what was booked, per cost centre, with the difference. A cost centre over its budget gets a warning sign; point at it for **Over budget**. Under **Version** you choose one version, or **Budget beside revised budget**. You can export to Excel, CSV and PDF.

![Budget against actual](/screenshots/en/begroting-rapport.webp)

A budget never blocks: you can always book, over the budget too. The booking form, and the approval of an expense claim, do warn when a cost centre passes the warning threshold or goes over budget.

## Warnings and reserves

Under **Warnings** the treasurer sets two limits and chooses **Save**:

- **Warn from:** the share of the budgeted expenses above which a cost centre gets the sign **Nearly used**, 80% by default. Above 100% it is **Over budget**.
- **Floor of the general reserve:** when the general reserve falls below it, the [Balance sheet](./reports.md) warns. Leave it empty for no floor.

In the budget itself:

- **Reserve movements:** in each version you plan an addition to or a withdrawal from each designated reserve. The general reserve takes what is left. The Cost centres report sets them beside what the appropriation of the result booked.
