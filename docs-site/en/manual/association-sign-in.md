<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Set up association sign-in

Members can sign in with the sign-in your association already has. Without one, everyone signs in with a passkey. The treasurer sets it up under **Settings**, **Sign-in**, once the OpenCash team has approved the association.

There are two kinds, and they work differently:

- **Congressus:** every member signs in with their own Congressus account, at any e-mail address. Who may sign in follows from the member list in Congressus. Domains play no part.
- **Microsoft 365, Google Workspace or another issuer:** the accounts belong to your association's domain, such as `@vereniging.nl`. A verified domain sends those addresses to your issuer, and with that domain's switch everyone there signs in without an invitation.

![How do members sign in?](/screenshots/en/inloggen-instellen.webp)

Choose your kind under **How do members sign in?**. The page then shows only the steps that belong to it.

## With Congressus

1. Make an app for OpenCash in Congressus Manager, see [below](#an-app-in-congressus). Put the **Redirect URI** OpenCash shows in it.
2. Enter the **Address of your Congressus website**, where members sign in, and the **Client ID** and **Client secret** of the app.

![Connecting Congressus](/screenshots/en/inloggen-congressus-koppelen.webp)

3. Choose **Save**, then **Test**. You confirm with your passkey and sign in through Congressus. This also links your own account.
4. Under [Congressus](./congressus.md) in **Integrations**, save the API key and leave **Members may sign in and submit expense claims** on. OpenCash then reads the members at once. Only then can members sign in.

![Sign-in with Congressus](/screenshots/en/inloggen-congressus.webp)

The top then shows **Works**, and how many members can sign in. At sign-in, a member chooses **Sign in through your association**, looks up the association and signs in at Congressus.

### An app in Congressus

Following the [Congressus knowledge base](https://support.congressus.nl/nl/articles/2579968-oauth2-app-toevoegen):

1. In Congressus Manager, go to **Instellingen** > **Apps** and choose **OAuth2 app toevoegen** under OAuth2.
2. Name the app, such as OpenCash, and put the OpenCash redirect URI under **Redirect-URI's**.
3. Choose **Clienttype** Vertrouwelijk and **Inlogstandaard** OpenID Connect.
4. Switch on **Refresh token toestaan**. A member you remove in Congressus then also loses their OpenCash session within minutes.
5. Under **Maximum access scope**, choose the scopes `openid`, `email` and `profile`, and `bank` if you want the IBAN filled in.

### Prefill the IBAN from Congressus

Under **Prefill the IBAN from Congressus**, switch on **Fill in the IBAN on expense claims** to put a member's IBAN and name in the expense claim form. First add the scope `bank` under **Maximum access scope** in your Congressus app.

## With Microsoft 365, Google Workspace or another issuer

1. Make an app for OpenCash at your issuer, see below. Put the **Redirect URI** OpenCash shows in it.
2. Enter the details of the app: for Microsoft the **Directory (tenant) ID**, for another issuer the **Issuer URL**, and always the **Client ID** and **Client secret**. Google needs no address.
3. Choose **Save**, then **Test**. You confirm with your passkey and sign in at your issuer. This also links your own account.
4. Under **Domains**, add your association's domain and verify it, see [Domains](#domains).

![Sign-in with Microsoft 365](/screenshots/en/inloggen-microsoft.webp)

### An app in Microsoft Entra ID

1. In the Microsoft Entra admin center, choose **App registrations** > **New registration**.
2. Choose **Accounts in this organizational directory only**, and under **Redirect URI** the platform **Web** with the OpenCash redirect URI.
3. Under **Certificates & secrets**, make a **New client secret** and copy its **Value**. Note when the secret expires, and replace it in time through **Change details**.
4. Under **Token configuration**, use **Add optional claim** to add the claims `email` and `xms_edov` to the ID token. Without them nobody gets in through the domain.
5. From **Overview**, copy the **Directory (tenant) ID** and the **Application (client) ID**.

### An app in Google Workspace

1. In the Google Cloud console, under **Google Auth Platform**, choose the audience **Internal**, so only accounts of your own Workspace sign in.
2. Under **Clients**, make a client of the type **Web application** and put the OpenCash redirect URI under **Authorized redirect URIs**.
3. Copy the **Client ID** and the **Client secret**.

Google gives OpenCash no refresh token. When you remove someone from Google Workspace, they stay signed in until their OpenCash session ends.

### Domains

An e-mail address at a verified domain goes straight to your issuer at sign-in.

1. Choose **Add domain** and enter the domain, such as `vereniging.nl`.
2. Add the TXT record OpenCash shows to the DNS of the domain.
3. Choose **Check**. The domain shows **Verified**.

A verified domain lets nobody in yet. Switch on **Everyone with an @domain account may submit expense claims**, and anyone your issuer confirms at that domain signs in without an invitation and can submit expense claims. Switch it off and their sessions end; roles stay. While the switch is off, invite members with **List or CSV** under [Users and roles](./users-and-roles.md).

Someone who came in this way and holds no role keeps access while your issuer admits them, with a passkey too. Disable the account at your issuer and their sessions end and OpenCash refuses their passkey. When your issuer has not confirmed them for 8 hours, their sessions end and they sign in through the association first; after that their passkey works again.

## Test and change

A new sign-in shows **Not tested yet** until someone signed in through it once. Until then members do not see it and your domains send nobody there. **Test** signs you in again. After **Change details**, test again. With **Disconnect**, members sign in with a passkey again.

## Roles and a second factor

You always give a role separately, under [Users and roles](./users-and-roles.md). Whoever has a role and signs in through the issuer with only a password adds their passkey after that. A member without a role submits expense claims with the association's sign-in alone.

A board member who signs in with a passkey now and also wants to sign in through the association links it under **My account**, **Passkeys**, with **Link** (see [Passkeys](./passkeys.md)). A Congressus member with the same e-mail address as an existing account does not get in otherwise.
