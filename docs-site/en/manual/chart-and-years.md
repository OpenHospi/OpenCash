<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Chart of accounts and financial years

## Chart of accounts

A new association starts with a chart of accounts for student associations. Each account has a number and an RGS code; the RGS code decides where the account shows in the reports. The treasurer changes the chart under **Settings**, **Chart of accounts**.

![The chart of accounts](/screenshots/en/rekeningschema.webp)

- **On or off:** switch an account on when you need it. Off works only when the account has no balance in any open financial year. An account switched off stays in the old entries.
- **Add account:** find the **RGS code** by a word of its description, such as *huur* (rent), or by the code itself; the codes stand under their heading, such as **Huisvestingskosten**. RGS publishes the descriptions in Dutch only. Then enter the **Number** and the **Name**. The **Name in English** is optional; left empty, it takes the Dutch name.

  ![Choosing an RGS code](/screenshots/en/rekening-toevoegen.webp)
- **Edit:** rename an account or give it another number or RGS code, in the **...** menu of the row. For an income account you also switch on **Turnover exempt from VAT** there; the row then shows **Exempt**.
- **Search, show and sort:** search by number, name, RGS code or the description of the code, and choose **All**, **On** or **Off**. Click a column header to sort; sorted by **Number**, the accounts stand under their rubriek.
- **Length of the account numbers:** in the **...** menu beside **Add account**, choose **Make longer** to make every number one digit longer: 4210 becomes 42100. It cannot be made shorter afterwards.

OpenCash never removes an account with entries. To merge two accounts, move the balance with a journal entry and switch the old account off.

When a new RGS version comes out, the page says it is ready. Choose a code for each account the new version splits or drops and choose **Confirm the move**. The new codes apply from the next financial year.

## Financial years

Each association has its own financial year of twelve months, starting on the date you chose at signup. The treasurer manages them under **Settings**, **Financial years**.

![Financial years in the settings](/screenshots/en/boekjaren.webp)

- **Open next financial year:** opens the next twelve months. When the financial year changed with a change of the statutes, tick **Transition year after a change of the statuten** and enter the **Last day** and the **Date of the statuten change**.
- **Close:** after that nobody can book in that year. Preferably close from the [Year end](./year-end.md), where the checks are. When points are still open, OpenCash asks for a **Reason**.
- **Reopen:** opens a closed year again, with a **Reason**. The board gets an e-mail.
- **Adopt:** when the general meeting has adopted the annual accounts, enter the **Date of the ALV**. An adopted year is final.
