<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Year end

At the end of the financial year you finish the books, close the year and make the annual accounts for the general meeting (ALV). Open **Year end** and choose the year at the top right. Everyone with a role sees the page; the treasurer works through it.

<video controls preload="metadata" width="1440" height="900" aria-label="Video: tick the year-end points and close the financial year">
  <source src="/videos/en/jaarafsluiting.webm" type="video/webm">
  <track kind="captions" src="/videos/en/jaarafsluiting.vtt" srclang="en" label="English" default>
</video>

## The year-end points

The page shows the points that belong to a year end:

![The Year end page](/screenshots/en/jaarafsluiting.webp)

- To process is empty
- Cash counted (see [Cash and cash counts](./cash.md))
- Stock counted, only if you hold stock
- Open receivables checked
- Accruals booked
- Depreciation booked (see [Fixed assets](./fixed-assets.md#depreciate))
- Appropriation of the result booked

Each point shows what OpenCash knows, such as the number of lines in To process or when the cash was counted, with the arrow › to the page. The treasurer ticks the other points when they are done; To process is empty follows the list by itself. A point never blocks.

## Appropriation of the result

Under **Appropriation of the result** you divide the year's result over the reserves: an addition to or a withdrawal from a designated reserve. The rest goes to the general reserve. Choose **Book the appropriation**.

## Reserves

The **Reserves** report under **Reports** shows each reserve with its movement per year.

- **Purpose and decision:** record the purpose of a designated reserve, who decided it (General meeting or Board) and when.
- **Release or redesignate:** release a designated reserve to the general reserve, or give it another purpose. Enter the amount, the **Date of the general meeting decision** and the **Reason** and choose **Record the transfer**. The result does not change.

## Close the financial year

Choose **Close financial year**. After that the year takes no new entries. When points are still open, or the Mollie balance disagrees with the books, OpenCash asks why you close anyway. When something has to be added later, reopen the year under [Financial years](./chart-and-years.md#financial-years).

## General meeting overview

Under **General meeting overview**, choose **Export** and then **PDF** or **Excel**. It is the same document as under [Reports](./reports.md#general-meeting-overview): the annual accounts and the budget beside the actuals, with a page to sign. The board members sign on paper and keep that themselves.

With **Edit accounting policies** you rewrite the text about the accounting policies; left empty, OpenCash uses the default text.

## The deadline for the general meeting

At the top the page shows when the annual accounts are due at the general meeting: six months after the financial year (BW 2:48 lid 1), or the number of months from your statutes that you enter at **Term**. When the general meeting extends the term, choose **Term**, enter **Extended until** and the **Date of the ALV** under **Extension by the ALV**, and choose **Save**.

When the general meeting has adopted the annual accounts, record it with **Adopt** under [Financial years](./chart-and-years.md#financial-years).
