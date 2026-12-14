<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: Laravel for Rust 0.3.0 documentation (crate `laravel-rust`)

Vendored verbatim by `scripts/vendor/laravel-rust-docs.sh`. Never edit a
file here: change the pin in docs/VERSIONS.md (with Cargo.lock) and re-run
the script.

- Source: <https://crates.io/crates/laravel-rust/0.3.0>, the crate file
  <https://static.crates.io/crates/laravel-rust/laravel-rust-0.3.0.crate>
- Version: 0.3.0 (published 2026-12-08T19:44:10.643266Z), the version Cargo.lock resolves
- Crate checksum: `59366132999ea50a4e84ddffdce03be71a457b3da391df31f26067eb5ad11c90` (sha256 of the `.crate` file; Cargo.lock's
  `checksum` and crates.io's record, both verified)
- Upstream commit: `e67594d1f2f941b69cd873c1f20aee96cce907c7` of <https://github.com/laravel/rust-framework>
  (the crate's `.cargo_vcs_info.json`; tag `v0.3.0`)
- Fetched: 2026-12-14
- Mode: vendored
- Files: 75 under `crate/` (70 Markdown pages in `crate/docs/`,
  the two images they embed, and `LICENSE.md`, `README.md`,
  `UPGRADE.md`), at the crate's own layout
- Crate tree digest (sha256 over the sorted per-file `sha256  path`
  listing of `crate/`): `16464b423bc3a8bed74458799c5f2661a67d32da0b1312d0e6cc4276f1a475ec`
- Licence: MIT, the crate's `license` and its `LICENSE.md`, quoted as
  read: "The MIT License (MIT) / Copyright (c) Laravel Holdings Inc. /
  Permission is hereby granted, free of charge, to any person obtaining a
  copy of this software and associated documentation files (the
  "Software"), to deal in the Software without restriction, including
  without limitation the rights to use, copy, modify, merge, publish,
  distribute, sublicense, and/or sell copies of the Software, [...] The
  above copyright notice and this permission notice shall be included in
  all copies or substantial portions of the Software." The full notice is
  `crate/LICENSE.md`.

<https://laravel.com/rust/docs> serves the same Markdown with site-relative
links, from the framework's moving `0.x` branch (each page also at
`<page>.md`); the site states only "© 2026 Laravel" and no licence. It is
not vendored: these crate docs are the ones that match the locked version.
`.agents/skills/writing-laravel-rust-apps/scripts/docs-path.mjs` finds the
same docs in the locally installed crate.

## Refresh

1. After `cargo update -p laravel-rust` (see the `upgrading-laravel-rust`
   skill), read the new version and checksum from Cargo.lock.
2. Move the "Laravel for Rust crate documentation" row of docs/VERSIONS.md
   to them and to the digest the script reports, and the "laravel-rust
   crate" row of the toolchain table.
3. Run `scripts/vendor/laravel-rust-docs.sh`, read `crate/UPGRADE.md`
   and the changed pages, and run `scripts/checks/versions.sh`.
