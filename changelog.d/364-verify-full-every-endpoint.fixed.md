<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

Outside local development the server also refuses to start when `DB_WRITE_URL` or a URL in `DB_READ_HOSTS` lacks `sslmode=verify-full`; give the writer and every replica URL a verified certificate before you upgrade.
