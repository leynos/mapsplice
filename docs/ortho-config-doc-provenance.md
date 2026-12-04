# ortho_config documentation provenance

This document records the origin of the upstream `ortho_config` reference
material stored in `docs/`. It exists so a reviewer can reproduce each import
and so that relative links inside the imported text remain interpretable even
though the destination filenames differ from the upstream names.

## Imported revision

| Field               | Value                                      |
| ------------------- | ------------------------------------------ |
| Upstream repository | `https://github.com/leynos/ortho-config`   |
| Tag                 | `v0.12.0`                                  |
| Tag object          | `33317381aeab22b4639aa1733658b1c23e2baa2a` |
| Peeled commit       | `00d273c3bf3fa0b8009195c67be354df907c4a41` |
| Import date         | 2026-12-04                                 |

The tag is annotated. `git rev-parse 'v0.12.0^{tag}'` returns the tag object and
`git rev-parse 'v0.12.0^{commit}'` returns the commit shown above. No `main`,
`HEAD`, or latest-release URL was used.

## Imported files

| Upstream path                     | Destination path                               | SHA-256                                                            |
| --------------------------------- | ---------------------------------------------- | ------------------------------------------------------------------ |
| `docs/users-guide.md`             | `docs/ortho-config-users-guide.md`             | `cf9bfb6f8d1b51a6153cca43d1c3b11d1ce9078a62e1163e7d889772bd5e7eaf` |
| `docs/v0-12-0-migration-guide.md` | `docs/ortho-config-v0-12-0-migration-guide.md` | `1df1d8a62835f0208af65ea88121fb4c6a8a2c174bfe1e8a679077a9d77447e1` |
| `docs/v0-11-0-migration-guide.md` | `docs/ortho-config-v0-11-0-migration-guide.md` | `b19d19d05c644829585e5e78f7972d7d68487ff35501695890ea4fddad5f98da` |
| `docs/v0-10-0-migration-guide.md` | `docs/ortho-config-v0-10-0-migration-guide.md` | `b5331aa6cfcc07b3dcd188c620db98d0a1a1f13b0c8ef96d88913d701bca25bf` |
| `docs/v0-9-0-migration-guide.md`  | `docs/ortho-config-v0-9-0-migration-guide.md`  | `c174c424f91c055201d6a8ec644b0a3b2c7aa681ffbd052d9d6152d78eb2f49d` |

The imported text is byte-for-byte identical to the upstream files. The
destination names add an `ortho-config-` prefix so that the guides are grouped
together and cannot be mistaken for repository-owned user documentation.

## Reproduction

From a checkout of `leynos/ortho-config` at the pinned commit:

```console
$ git rev-parse 'v0.12.0^{tag}'
33317381aeab22b4639aa1733658b1c23e2baa2a
$ git rev-parse 'v0.12.0^{commit}'
00d273c3bf3fa0b8009195c67be354df907c4a41
$ sha256sum docs/users-guide.md docs/v0-12-0-migration-guide.md \
    docs/v0-11-0-migration-guide.md docs/v0-10-0-migration-guide.md \
    docs/v0-9-0-migration-guide.md
cf9bfb6f8d1b51a6153cca43d1c3b11d1ce9078a62e1163e7d889772bd5e7eaf  docs/users-guide.md
1df1d8a62835f0208af65ea88121fb4c6a8a2c174bfe1e8a679077a9d77447e1  docs/v0-12-0-migration-guide.md
b19d19d05c644829585e5e78f7972d7d68487ff35501695890ea4fddad5f98da  docs/v0-11-0-migration-guide.md
b5331aa6cfcc07b3dcd188c620db98d0a1a1f13b0c8ef96d88913d701bca25bf  docs/v0-10-0-migration-guide.md
c174c424f91c055201d6a8ec644b0a3b2c7aa681ffbd052d9d6152d78eb2f49d  docs/v0-9-0-migration-guide.md
```

Copy the five files to their destination paths and confirm equality with `cmp`.
Re-import from the same commit if any checksum changes.

## Relative link mapping

The imported text keeps its original links. Links beginning with `#` resolve
within the same document and need no mapping. The remaining relative links name
files that were not imported; resolve them against the pinned upstream commit.

| Link text in imported docs                                             | Destination in this repository                                                                                                                                   |
| ---------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `users-guide.md` and `users-guide.md#...`                              | `docs/ortho-config-users-guide.md` (same anchor; `docs/users-guide.md` names the anchors in its pointer)                                                         |
| `v0-12-0-migration-guide.md` and its anchors                           | `docs/ortho-config-v0-12-0-migration-guide.md` (same anchor)                                                                                                     |
| `v0-11-0-migration-guide.md` and its anchors                           | `docs/ortho-config-v0-11-0-migration-guide.md` (same anchor)                                                                                                     |
| `v0-10-0-migration-guide.md` and its anchors                           | `docs/ortho-config-v0-10-0-migration-guide.md` (same anchor)                                                                                                     |
| `v0-9-0-migration-guide.md` and its anchors                            | `docs/ortho-config-v0-9-0-migration-guide.md` (same anchor)                                                                                                      |
| `../CHANGELOG.md`                                                      | `https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/CHANGELOG.md`                                                              |
| `../README.md`                                                         | `https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/README.md`                                                                 |
| `../ortho_l10n/README.md`                                              | `https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/ortho_l10n/README.md`                                                      |
| `../examples/hello_world/`                                             | `https://github.com/leynos/ortho-config/tree/00d273c3bf3fa0b8009195c67be354df907c4a41/examples/hello_world`                                                      |
| `cargo-orthohelp-api-guide.md`                                         | `https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/cargo-orthohelp-api-guide.md`                                         |
| `cargo-orthohelp-design.md`                                            | `https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/cargo-orthohelp-design.md`                                            |
| `developers-guide.md`                                                  | `https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/developers-guide.md`                                                  |
| `adrs/adr-0004-cargo-external-subcommand-entry-point.md`               | `https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/adrs/adr-0004-cargo-external-subcommand-entry-point.md`               |
| `adrs/adr-0016-dual-renderer-metadata-surface.md`                      | `https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/adrs/adr-0016-dual-renderer-metadata-surface.md`                      |
| `adrs/adr-0029-windows-path-shapes-in-injected-working-directories.md` | `https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/adrs/adr-0029-windows-path-shapes-in-injected-working-directories.md` |

The imported text keeps its original relative links. Short redirect files at
`docs/v0-9-0-migration-guide.md`, `docs/v0-10-0-migration-guide.md`,
`docs/v0-11-0-migration-guide.md`, and `docs/v0-12-0-migration-guide.md`
forward the links from the imported users' guide to the prefixed copies.
`docs/users-guide.md` is the `mapsplice` guide, so it carries a short pointer
back to the imported library guide and a heading index whose headings reproduce
every `users-guide.md#anchor` used by the imported migration guides. Each index
entry links to the matching section of the imported library guide. The imported
links are intentionally not rewritten, because the task requires a
byte-for-byte import; the mapping and the index carry the navigation instead.
The repository-root `CHANGELOG.md` is a redirect to the pinned upstream release
record for the imported `../CHANGELOG.md` links.

`docs/ortho-config-users-guide.md` replaces an earlier import from the initial
tool work that documented v0.8.0-era behaviour and carried no provenance. The
superseded file remains in Git history. No historical migration guides were
present in this repository before this import. The v0.9.0, v0.10.0, and v0.11.0
guides are imported here as historical records so the upgrade path is locally
coherent; the v0.9.0 and v0.10.0 imports also discharge the
documentation-import criterion of open issue
[#182](https://github.com/leynos/mapsplice/issues/182).

## Local migration notes

Repository-owned notes about how this codebase applied the guides live in
`docs/execplans/issue-274-migrate-from-ortho-config-v0-11-0-to-v0-12-0.md` and
`docs/developers-guide.md`. They are deliberately kept outside the imported
files.
