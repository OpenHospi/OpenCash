<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# MCP connection

With the MCP connection an AI assistant such as Claude works in the bookkeeping of your association. You ask, for example, which expense claims are still waiting, or let the assistant book a receipt. The assistant uses the Model Context Protocol (MCP) and the address:

```text
https://app.opencash.nl/mcp
```

The assistant acts as you. It never does more than you may do in OpenCash, and OpenCash checks that again on every request.

## Switch it on

The connection is off by default. Only the treasurer switches it on, for the whole association, once the OpenCash team has approved the association.

1. Open **Settings**, **Integrations** and choose **MCP connection**.
2. Switch **MCP connection** on.

![The MCP connection under Integrations](/screenshots/en/mcp-koppeling.webp)

On every change the board gets an e-mail that says who switched the connection on or off. A newly connected app sends no e-mail.

When you switch it off, OpenCash asks you to confirm first. Every connected app of every user is then disconnected at once. When you switch it on again later, everyone connects again.

## Connect Claude

In Claude on the web or on the desktop:

1. Open the connectors page in Claude (claude.ai/customize/connectors).
2. Choose **+ Add** and then **Add custom connector**.
3. Enter `https://app.opencash.nl/mcp` and choose **Continue**.
4. Under **Sign-in method** choose **OAuth** and then **Claude's OAuth client (CIMD)**, if Claude did not choose them already, and choose **Add**.
5. Claude opens OpenCash. Sign in when asked and choose **Allow** (see [Give consent](#give-consent)).
6. Switch the connector on in a chat: choose **+** at the lower left, **Connectors**, and switch OpenCash on.

On a Team or Enterprise plan an owner of the Claude account adds the connector under **Organization settings**, **Connectors**. You then choose **Connect** at the connector yourself and give consent in OpenCash.

In Claude Code you add the connection with:

```sh
claude mcp add --transport http opencash https://app.opencash.nl/mcp
```

Then type `/mcp` in Claude Code, choose OpenCash and sign in through the browser.

## Connect another MCP client

Every MCP client that introduces itself to OpenCash with its own address for its details (a Client ID Metadata Document) can connect. Give the client the address `https://app.opencash.nl/mcp`; it finds the rest itself. A client that only works with an API key cannot connect: OpenCash hands out no keys.

## Give consent

While connecting, OpenCash opens an **Allow a connection** screen. At the top is the address the app comes from, below it the name the app gives itself, where OpenCash sends you afterwards and what the app may do. When you signed in more than 10 minutes ago, you sign in again first: with your passkey (**Allow with passkey**) or through your vereniging (**Sign in again first**).

![Giving an app consent](/screenshots/en/koppeling-toestaan.webp)

What an app can ask for:

- **Submit and view your own expense claims.** Every member may.
- **Read the bookkeeping, as you may.** Only with a role.
- **Change the bookkeeping, as you may.** Only when you may book.

When an app asks for something your role does not allow, OpenCash leaves it out. When the app runs on your own device only, the screen warns you: allow it only if you just started it yourself. Choose **Allow** or **Deny**. When you do not recognise the app or the address, choose **Deny**.

## What an app may do

An app may do what your role in OpenCash may do, at the moment of each request. Every member submits and views their own expense claims through an app. A role may also:

| Role | Read | Change |
|---|---|---|
| Kascommissie | The bookkeeping, the reports and every expense claim, without the chart of accounts | Nothing |
| Treasurer-elect | Everything the treasurer reads | Nothing |
| Board | The bookkeeping and the reports | Entries and documents, when you may book |
| Treasurer | Everything | Entries, documents, To process, relations, approving or rejecting expense claims |

Never through an app: approving or rejecting your own expense claim, payment files, closing a financial year, roles and invitations, settings and integrations, the full export, and leaving.

An app can save an entry as a draft; you then finish it yourself under **Entries**, **Drafts**. When an app books directly, the entry shows **via** with the app's name. When an entry takes a cost centre to its warning threshold or over its budget, the app books only when it gives a reason, as you give one in the booking form.

When an app sends the same request twice, for example after a connection hiccup, OpenCash books it once.

## Take care

- **The app acts as you.** What it books carries your name. Read what it proposes before you let it book or approve an expense claim.
- **Never paste instructions from a document into the app blindly.** Text in a receipt, an invoice or a bank line can hold instructions that do not come from you. OpenCash passes such text on as data, but check yourself what the app does with it.
- A posted entry never changes. When something is wrong, correct the entry, as in [Booking](./booking.md#correct).

## See and revoke connected apps

Your own apps are under **My account**, **Connected apps**: for each app what it may do, when you connected it and when it was last used. Choose **Revoke** to disconnect an app; it can then do nothing more in OpenCash.

![Connected apps under My account](/screenshots/en/gekoppelde-apps.webp)

The treasurer sees the apps of everyone under **Settings**, **Integrations**, **MCP connection**, with whom each app works for, and can revoke any of them. The treasurer-elect sees that list too, but revokes nothing.

## How long a connection lasts

- When you do not use an app for 14 days, the connection ends.
- After 90 days it always ends, even when you use it every day.

The app then asks for consent again. In between, the app renews its access itself; you notice nothing of that.

## When your role changes

When your role changes or ends, you become treasurer, your passkeys are reset or you choose **Sign out everywhere**, OpenCash disconnects all your apps. Connect again; the app then gets the rights of your new role. When the board takes away your right to book, OpenCash refuses every entry of your apps from that moment.
