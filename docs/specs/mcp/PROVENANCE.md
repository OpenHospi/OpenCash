<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: Model Context Protocol specification 2026-07-28

Vendored verbatim by `scripts/vendor/mcp-spec.sh`. Never edit a file here:
change the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/modelcontextprotocol/modelcontextprotocol>, published at
  <https://modelcontextprotocol.io/specification/2026-07-28>
- Pin: commit `5f5440bb26a62e2cf3440b92da5a667efa03b267` (tag `2026-07-28`, 2026-07-28T16:44:35Z)
- Fetched: 2026-12-20
- Licence: the repository's `LICENSE`, vendored beside this file, states
  that the project moves from the MIT License to the Apache License 2.0:
  "All new code and specification contributions to the project are
  licensed under Apache-2.0", and contributions whose authors have not
  agreed to relicense "remain licensed under the MIT License". The file
  carries both licence texts. Both allow this unmodified copy with the
  licence beside it (Apache-2.0 section 4, MIT).
- Layout: the upstream paths, unchanged
- Files: 37
- Tree digest (sha256 over the sorted per-file `sha256  path` listing,
  `PROVENANCE.md` excluded): `8cef1e31fd577b4c1765177d1b57f75508be96fa2a2067536b38ca0413d76fa6`

## What is here

- `docs/specification/2026-07-28/`: the specification pages (MDX) of the
  revision: `basic/` (the base protocol, statelessness, versioning,
  `transports/streamable-http.mdx`, `authorization/` with client
  registration, server discovery and security considerations),
  `server/` (tools, resources, prompts), `client/`, `changelog.mdx`
  and `deprecated.mdx`.
- `docs/docs/2026-07-28/tutorials/security/security_best_practices.mdx`:
  the security best practices the authorization pages cite.
- `schema/2026-07-28/schema.ts` and `schema.json`: the normative schema.
  The schema's examples folder is not vendored.

## Refresh

1. Move the "Model Context Protocol specification source" row of
   docs/VERSIONS.md to the new revision's tag and commit.
2. Run `scripts/vendor/mcp-spec.sh`, read `changelog.mdx` and the diff
   against the citations in docs/ARCHITECTURE.md and
   docs/research/mcp-server.md, and run `scripts/checks/versions.sh`.
