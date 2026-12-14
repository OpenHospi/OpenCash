<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: OWASP Cheat Sheet Series (the sheets OpenCash reads)

Vendored verbatim by `scripts/vendor/owasp-cheatsheets.sh`. Never edit a
file here: change the pin in docs/VERSIONS.md (or the sheet list in the
script) and re-run the script.

- Source: <https://github.com/OWASP/CheatSheetSeries>, published at
  <https://cheatsheetseries.owasp.org/>
- Pin: commit `28f30c5c8134247c19ae4a0e7c7826365ceb92d7` (the head of `master`, committed 2026-12-14T12:54:55Z;
  the series publishes no release or tag)
- Fetched: 2026-12-14
- Licence: Creative Commons Attribution-ShareAlike 4.0 International, the
  repository's `LICENSE.md`, vendored beside this file ("Attribution-
  ShareAlike 4.0 International", "SPDX-License-Identifier: CC-BY-SA-4.0").
  This copy is unmodified; the attribution is this file: the material is
  the OWASP Foundation's Cheat Sheet Series project's, from the source
  above.
- Layout: the upstream paths, unchanged
- Files: 30
- Tree digest (sha256 over the sorted per-file `sha256  path` listing,
  `PROVENANCE.md` excluded): `c463b57678ed059dfd12bb69003cf85058f92b69891e1e4ed5d7a6667a6b3131`

## What is here

The sheets on authentication and OpenID Connect, authorisation and tenant
isolation, sessions and cookies, cryptographic storage, key management,
TLS and post-quantum cryptography, secrets, logging, privacy and the
browser-facing headers:

- `cheatsheets/Access_Control_Cheat_Sheet.md`
- `cheatsheets/Authentication_Cheat_Sheet.md`
- `cheatsheets/Authorization_Cheat_Sheet.md`
- `cheatsheets/Business_Logic_Security_Cheat_Sheet.md`
- `cheatsheets/Content_Security_Policy_Cheat_Sheet.md`
- `cheatsheets/Cookie_Theft_Mitigation_Cheat_Sheet.md`
- `cheatsheets/Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.md`
- `cheatsheets/Cryptographic_Storage_Cheat_Sheet.md`
- `cheatsheets/Database_Security_Cheat_Sheet.md`
- `cheatsheets/Error_Handling_Cheat_Sheet.md`
- `cheatsheets/HTTP_Headers_Cheat_Sheet.md`
- `cheatsheets/HTTP_Strict_Transport_Security_Cheat_Sheet.md`
- `cheatsheets/Insecure_Direct_Object_Reference_Prevention_Cheat_Sheet.md`
- `cheatsheets/JSON_Web_Token_Cheat_Sheet.md`
- `cheatsheets/Key_Management_Cheat_Sheet.md`
- `cheatsheets/Logging_Cheat_Sheet.md`
- `cheatsheets/Logging_Vocabulary_Cheat_Sheet.md`
- `cheatsheets/Mass_Assignment_Cheat_Sheet.md`
- `cheatsheets/Multi_Tenant_Security_Cheat_Sheet.md`
- `cheatsheets/OAuth2_Cheat_Sheet.md`
- `cheatsheets/Post_Quantum_Cryptography_Cheat_Sheet.md`
- `cheatsheets/Query_Parameterization_Cheat_Sheet.md`
- `cheatsheets/Secrets_Management_Cheat_Sheet.md`
- `cheatsheets/Session_Management_Cheat_Sheet.md`
- `cheatsheets/TLS_Cipher_String_Cheat_Sheet.md`
- `cheatsheets/Transaction_Authorization_Cheat_Sheet.md`
- `cheatsheets/Transport_Layer_Security_Cheat_Sheet.md`
- `cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.md`
- `cheatsheets/User_Privacy_Protection_Cheat_Sheet.md`

The other sheets of the series (language and framework specific, mobile,
AI and the rest) are not vendored.

## Refresh

1. Move the "OWASP Cheat Sheet Series source" row of docs/VERSIONS.md to
   the newest commit of `master`.
2. Run `scripts/vendor/owasp-cheatsheets.sh`, read the diff against the
   citations that use it, and run `scripts/checks/versions.sh`.
