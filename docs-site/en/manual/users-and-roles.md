<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Users and roles

Everyone has one role in the association, or none. You see them under **Settings**, **Users and roles**. The kascommissie does not see this page.

| Role | What they do |
|---|---|
| Treasurer | Reads and books everything, sets up the bookkeeping, changes roles. There is always at least one treasurer. |
| Board | Reads everything. Books only with **May book**. |
| Treasurer-elect | Reads everything the treasurer reads and changes nothing. |
| Kascommissie | Reads the whole administration while the general meeting's appointment runs, and changes nothing. |
| Expense claimant | A member without a role: submits [expense claims](./expense-claims.md) and sees no bookkeeping. |

Whoever has a role signs in with a passkey or security key. When they sign in through the association's own sign-in with only a password, OpenCash asks for the passkey after that as well.

## Invite someone

The treasurer and every board member can invite.

![Users and roles in the settings](/screenshots/en/gebruikers-en-rollen.webp)

1. Choose **Invite**.
2. Enter the **Name** and **E-mail address** and choose a **Role**.
3. For the kascommissie, also enter **Appointed by the ALV on**. A board member cannot be on the kascommissie.
4. Choose **Invite**.

The row shows **Invited** until they have created a passkey. When the link has expired, choose **Send the invitation again** in the **...** menu. The old link stops working.

## Invite members

To let members submit expense claims, choose **List or CSV**. Paste the e-mail addresses, one per line, with or without a name, or choose a CSV file, and choose **Send invitations**. Each gets an invitation without a role. OpenCash skips whoever already has a role or a passkey.

When your association signs in through Congressus with the API key, or a domain has **Everyone with an @domain account may submit expense claims** on, you need not invite members. While that switch of a domain is on, **List or CSV** is not offered. See [Association sign-in](./association-sign-in.md) and [Congressus](./congressus.md).

## May book

Whoever may book can switch on **May book** for a board member who books too, such as a vice-treasurer. Switch it off when it is no longer needed.

## Change or revoke a role

Only the treasurer changes or revokes a role, through the **...** menu of the row. A member without a role gets one there with **Give a role**. Whoever loses their role stays a member and can submit expense claims. You cannot revoke the last treasurer, nor your own role as treasurer; hand your account over to your successor.

Whoever gets another role is signed out everywhere and signs in with the new role.

## A new treasurer

The treasurer or a board member chooses **Propose as treasurer** on a board member or the treasurer-elect. A second board member then chooses **Confirm as treasurer**.

## Change of board: hand an account over

At a change of board, the new board takes over the role accounts.

1. The treasurer chooses **Hand over to a new person** in the **...** menu of the row.
2. Enter the **Name of the new person**. The e-mail address stays the same, such as your association's treasurer@ address.

The passkeys, recovery codes, sessions and the link with your association's sign-in stop working. The address gets a new invitation and the role stays. When the account signs in through your own sign-in, such as Google Workspace, change the password there yourself.

A treasurer's account is handed over by two people: one board member chooses **Propose a handover**, a second confirms. As a board member you hand your own account over under **My account**, **Passkeys**, at **Hand over account**.

When a treasurer's account is handed over, the dialog shows under **Where things stand** what is still open, as on the [Overview](./overview.md). Nothing has to be finished first and nothing holds the handover up. The drafts stay with the account and go to the new person.

When fewer than two people hold the treasurer or board role, the page warns: **Give at least two people access**.

## Reset someone's passkeys

When someone has lost their passkeys and recovery codes, the treasurer chooses **Reset passkeys**. Every passkey and recovery code stops working, every session ends and they get a new invitation with the same role. For a treasurer's passkeys, a board member proposes the reset and a second board member confirms it within 7 days.

## Hardware security key for every role

When the treasurer switches on **Required for every role** under **Settings**, **Sign-in**, **Hardware security key**, every role signs in with a hardware security key or another passkey without a backup. Whoever has none yet adds one before going on. The board gets an e-mail.
