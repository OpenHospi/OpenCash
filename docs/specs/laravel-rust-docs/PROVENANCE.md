<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: Laravel for Rust 0.4.0 documentation (crate `laravel-rust`)

Vendored verbatim by `scripts/vendor/laravel-rust-docs.sh`. Never edit a
file here: change the pin in docs/VERSIONS.md (with Cargo.lock) and re-run
the script.

- Source: <https://crates.io/crates/laravel-rust/0.4.0>, the crate file
  <https://static.crates.io/crates/laravel-rust/laravel-rust-0.4.0.crate>
- Version: 0.4.0 (published 2026-12-16T16:08:36.44019Z), the version Cargo.lock resolves
- Crate checksum: `5b62647ae8de7a8ac0e58e72da576e41f146a2f81f599bb2891bad48fd6b4c6f` (sha256 of the `.crate` file; Cargo.lock's
  `checksum` and crates.io's record, both verified)
- Upstream commit: `4271251a0a4839c8698088f9e2f2137289a86450` of <https://github.com/laravel/rust-framework>
  (the crate's `.cargo_vcs_info.json`; tag `v0.4.0`)
- Fetched: 2026-12-16
- Mode: vendored
- Files: 75 under `crate/` (70 Markdown pages in `crate/docs/`,
  the two images they embed, and `LICENSE.md`, `README.md`,
  `UPGRADE.md`), at the crate's own layout
- Crate tree digest (sha256 over the sorted per-file `sha256  path`
  listing of `crate/`): `993de47b6cbd18c61069901a212809df79dfdd53b9e4a48da17f9423967c1a0c`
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
