<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Set up association sign-in

Members and the board can sign in with the sign-in your association already has: the Congressus website, Google Workspace, Microsoft Entra ID or another OpenID Connect issuer. Without one, everyone signs in with a passkey. The treasurer sets it up under **Settings**, **Sign-in**, once the OpenCash team has approved the association.

## Connect the issuer

1. Under **Kind**, choose Congressus or **Another OpenID Connect issuer**.
2. Copy the **Redirect URI** OpenCash shows.
3. Make an app for OpenCash at your issuer and put that redirect URI in it. For Congressus, see below.
4. In OpenCash, enter the **Website or issuer URL**, the **Client ID** and the **Client secret** and choose **Save**.

![Association sign-in in the settings](/screenshots/en/inloggen-instellen.webp)

The page then shows **Connected**. With **Disconnect**, members sign in with a passkey again.

### An app in Congressus

Following the [Congressus knowledge base](https://support.congressus.nl/nl/articles/2579968-oauth2-app-toevoegen):

1. In Congressus Manager, go to **Instellingen** > **Apps** and choose **OAuth2 app toevoegen** at OAuth2.
2. Name the app, such as OpenCash, and put OpenCash's redirect URI under **Redirect-URI's**.
3. Choose **Clienttype** Vertrouwelijk and **Inlogstandaard** OpenID Connect.
4. Switch on **Refresh token toestaan**. A member you remove in Congressus then loses their OpenCash session within minutes too.
5. Under **Maximum access scope**, choose the scopes `openid`, `email` and `profile`, and `bank` when you want the IBAN filled in (see below).
6. Copy the **Client ID** and the **Client secret** to OpenCash. Under **Website or issuer URL**, enter the address of the Congressus website your members sign in on.

## Domains

An e-mail address at a verified domain goes straight to your association's sign-in.

1. Choose **Add domain** and enter the domain, such as `vereniging.nl`.
2. Add the TXT record OpenCash shows to the DNS of the domain.
3. Choose **Check**. The domain shows **Verified**.

When you switch on the option at a verified domain that everyone with an account at that domain may submit expense claims, everyone your issuer vouches for at that domain signs in without an invitation and can submit expense claims. Switching it off ends their sessions; roles stay.

## Prefill the IBAN from Congressus

Switch on **Prefill the IBAN from Congressus** to put a member's IBAN and name in the expense claim form. First add the `bank` scope under **Maximum access scope** in your Congressus app.

## Roles and a second factor

You always give a role separately, under [Users and roles](./users-and-roles.md). Whoever has a role and signs in through the issuer with only a password gives their passkey after that. A member without a role submits expense claims with the association's sign-in alone.
