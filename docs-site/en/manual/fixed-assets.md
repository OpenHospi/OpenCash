<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Fixed assets

A fixed asset is something the association uses for years, such as a beer tap, a canoe or a laptop. You book the purchase on an asset account and depreciate it over the years. **Fixed assets** is the register of them. Everyone with a role reads it.

## Set up

Under **Fixed asset settings** the treasurer sets the **Capitalisation threshold**: a purchase below that amount you book as a cost. There you also set the **Default useful life in years**. OpenCash fills in no threshold for you; while there is none, the top of the page says **No capitalisation threshold set** with the button **Set it**.

## Make an asset with the booking

When you book a purchase with Money out or through To process on an asset account such as Inventaris, OpenCash makes the asset with the booking. Under the line, fill in the **Asset name** and the **Years**. The asset is a movable item with a residual value of 0, on the cost centre of the line, with the VAT of the booking. When the asset cannot be made, the booking is not booked either. See [Booking](./booking.md).

## Make an asset of an earlier booking

A line on an asset account without an asset, such as one from a journal entry, shows under **Not an asset yet**.

![The Fixed assets page](/screenshots/en/vaste-activa.webp)

1. Choose **Make asset** at the line. The name comes from the description of the booking.
2. Choose the **Kind**, the **Cost centre**, the **Useful life in years** and the **Residual value**. When the line had a cost centre, it is filled in.
3. When the association is liable for btw, enter the **VAT on the purchase** and **Of which deducted**. That is needed for the VAT adjustment. When the booking has its own VAT line, that amount is filled in.
4. Choose **Make asset**.

When the amount is below the capitalisation threshold, the line shows **Below the threshold** with the button **Move to costs**. It opens the correction of the booking, where you put the line on an expense account.

You make an asset from the opening balance the same way, from the line of the opening balance. An asset you made by mistake you remove with **Remove asset**, as long as nothing was booked for it.

The register shows the **Cost**, the **Depreciated** amount and the **Book value** of each asset, and for each account whether the register **Matches the balance sheet**.

## Depreciate

Once a year the treasurer books the depreciation of all assets in one entry: at the **Depreciation** of the year, choose **Book the depreciation**. OpenCash depreciates straight-line.

## Dispose or sell

When you sell an asset or throw it away, choose **Dispose or sell** in the **⋯** menu of the asset.

1. Enter the **Date**, and for a sale the **Proceeds** and **Received on**. When the sale is taxed, tick **VAT charged on the sale**.
2. Choose **Calculate the difference**. OpenCash shows the **Gain on disposal** or **Loss on disposal**.
3. Choose **Book the disposal**.

## VAT adjustment

An association liable for btw that deducted VAT on an asset checks each year of the adjustment term whether that deduction still holds. The **VAT adjustment** report under **Reports** proposes the deductible share of the year from the ledger. Take the proposal or differ from it with a reason, and choose **Set**. OpenCash then works out the adjustment per asset.
