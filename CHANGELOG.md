# Changelog

All notable changes to CanonTree are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- README: a note on where CanonTree came from and the measured agent context savings section; `llms.txt` carries the headline numbers.

## [0.1.2] - 2026-12-12

### Changed

- The bundled example is `examples/vet-clinic`, an invented vet clinic website with 6 states, 3 laws and five plain phone-sized screens. `examples/demo.sh` replays two common agent mistakes against a throwaway copy of it.
- `canontree init` scaffolds an invented to-do list starter with plain mock screens.
- The viewer labels screen variants with the full screen id.
- `scripts/install.sh` installs to `~/.canontree` unless `--dir` or `CANONTREE_INSTALL_DIR` says otherwise. Release notes are dated in UTC.

## Earlier versions

Versions 0.1.0 and 0.1.1 introduced the scoped Markdown contract parser, the
ten-rule validator (`canontree check`, `--diff`, `--self-test`, `--json`), the
local Tree Map and Step Flow viewer, the stdio MCP server, `canontree init`,
multi-repository workspaces, the installer and `canontree update`.
