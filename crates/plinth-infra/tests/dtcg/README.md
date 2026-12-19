# DTCG test suite and schemas

The official conformance fixtures and JSON schemas of the Design Tokens Format 2025.10, from the
Design Tokens Community Group, copied without changes. `../dtcg_conformance.rs` reads them: the
design-token reader must reject every negative fixture, and the catalog's token files must
satisfy the format schema. They are test data; nothing here is built into Plinth.

```text
version: 882ebd6716abef9a46d8ef5fb12e82009d6cee2e
url: https://github.com/design-tokens/community-group
license: W3C 3-clause BSD License
```

## What is copied

Three paths of the repository at that commit, byte for byte and at the same relative paths, so a
`diff -r` against a checkout of the commit shows nothing:

| Path | What it is |
|---|---|
| `test-suite/tests/2025.10/manifest.json` | The root manifest of the suite |
| `test-suite/tests/2025.10/format/` | The format manifest and its 220 fixtures: 93 positive, 127 negative |
| `schemas/src/2025.10/` | The 22 JSON schemas of the format and the resolver, each with its `$id` |

The root manifest also names `resolver/manifest.json`, which is not copied: Plinth reads token
files, not resolver files.

## Licence

The repository's `LICENSE.md`, read at that commit, licenses three kinds of work:

- **Test suites and other software**, under the
  [W3C 3-clause BSD License](https://www.w3.org/Consortium/Legal/2008/03-bsd-license.html). This
  covers everything copied here: the test suite and the schemas.
- **Reports**, under the
  [W3C Software and Document License](https://www.w3.org/Consortium/Legal/2015/copyright-software-and-document).
  No report is copied.
- **Specifications**, contributed under the W3C CLA. No specification is copied.

The notice the licence asks for: a redistribution keeps the original copyright notice, the list
of conditions and the disclaimer. The copied files carry no copyright notice of their own.
[`LICENSE`](LICENSE) holds the repository's `LICENSE.md` as it is, then the conditions and the
disclaimer of the W3C 3-clause BSD License, and `THIRD-PARTY-NOTICES.md` at the root of Plinth
reproduces it.

## Updating

Copy the same three paths from the new commit over these, change `version:` above and the commit
in `LICENSE`, and review `PROFILE_ACCEPTS` in `../dtcg_conformance.rs`: a new positive fixture
that the reader loads fails the test until it is added to that list.
