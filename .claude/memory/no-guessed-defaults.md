---
name: no-guessed-defaults
description: Never prefill a field with a value that may be wrong; leave it empty and required instead (owner 2026-12-20)
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

A form field gets a default only when that value is certain to be right (a fact OpenCash knows, such as the vereniging's own setting or the document's own data). A guess, such as the account of the member's previous declaratie, is never prefilled; the field stays empty and required.

**Why:** the owner: "beter leeg laten dan verkeerde data er in zetten" (2026-12-20). A wrong default that the penningmeester overlooks books wrong figures.

**How to apply:** this narrows [[prevent-dont-ask-the-user]]: a default the user may change is only right when it is correct for the case.
