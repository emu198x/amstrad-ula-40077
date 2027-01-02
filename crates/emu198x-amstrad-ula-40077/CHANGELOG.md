# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.8](https://github.com/emu198x/amstrad-ula-40077/compare/emu198x-amstrad-ula-40077-v0.3.7...emu198x-amstrad-ula-40077-v0.3.8) - 2027-01-02

### Added

- *(amstrad-ula-40077)* host a ULAplus

## [0.3.7](https://github.com/emu198x/amstrad-ula-40077/compare/emu198x-amstrad-ula-40077-v0.3.6...emu198x-amstrad-ula-40077-v0.3.7) - 2026-12-30

### Added

- say how long the +3's gate array leaves the CPU alone

## [0.3.6](https://github.com/emu198x/amstrad-ula-40077/compare/emu198x-amstrad-ula-40077-v0.3.5...emu198x-amstrad-ula-40077-v0.3.6) - 2026-12-29

### Performance

- let a machine leave drawing until something could notice it

## [0.3.5](https://github.com/emu198x/amstrad-ula-40077/compare/emu198x-amstrad-ula-40077-v0.3.4...emu198x-amstrad-ula-40077-v0.3.5) - 2026-12-24

### Added

- offer the crate under MIT or Apache-2.0

## [0.3.4](https://github.com/emu198x/amstrad-ula-40077/compare/emu198x-amstrad-ula-40077-v0.3.3...emu198x-amstrad-ula-40077-v0.3.4) - 2026-12-24

### Fixed

- work out /WAIT from Amstrad's manual instead of a table

## [0.3.3](https://github.com/emu198x/amstrad-ula-40077/compare/emu198x-amstrad-ula-40077-v0.3.2...emu198x-amstrad-ula-40077-v0.3.3) - 2026-12-24

### Fixed

- *(40077)* cite Amstrad's manual for the wait pattern

## [0.3.2](https://github.com/emu198x/amstrad-ula-40077/compare/emu198x-amstrad-ula-40077-v0.3.1...emu198x-amstrad-ula-40077-v0.3.2) - 2026-12-24

### Dependencies

- *(deps)* bump emu198x-sinclair-zx-spectrum-ula from 0.2.1 to 0.3.0

### Fixed

- move the Amstrad 40077 to the current ULA engine and keep old saves

## [0.3.1](https://github.com/emu198x/amstrad-ula-40077/compare/emu198x-amstrad-ula-40077-v0.3.0...emu198x-amstrad-ula-40077-v0.3.1) - 2026-11-30

### Fixed

- Match the Amstrad WAIT phase to hardware.
- Keep the ULA layout used by existing Amstrad v20 saves.

## [0.3.0](https://github.com/emu198x/amstrad-ula-40077/compare/emu198x-amstrad-ula-40077-v0.2.0...emu198x-amstrad-ula-40077-v0.3.0) - 2026-11-03

### Fixed

- [**breaking**] drive physical WAIT without suppressing CPU clocks

## 0.2.0

### Fixed

- Preserve pending video fetches, the border output latch and pipeline phase
  through the shared ULA engine 0.2.0. The positional serialized layout changes;
  callers must version their enclosing saves and reject older payloads before
  decoding. Hardware stepping and rendering algorithms are unchanged.

## 0.1.0

### Added

- Implements the `Ula` trait from `emu198x-bus-sinclair-zx-spectrum` over the
  engine in `emu198x-sinclair-zx-spectrum-ula`, where both moved from the
  family's glue crate; the crate no longer depends on `common-sinclair-zx-spectrum`.
- First release under the `emu198x-amstrad-ula-40077` name. Until now the crate was
  `amstrad-ula-40077`, versioned with the Emu198x suite and unpublished; the entries below are from that name.

## [0.2.0](https://github.com/emu198x/emu198x/releases/tag/amstrad-ula-40077-v0.2.0) - 2026-06-04

### Other

- *(release)* independent per-machine versioning, baseline 0.2.0
- Open Emu198x for public release
- Tree housekeeping: project relocation paths + Cargo.lock
- Reattach Spectrum ULA timing config on snapshot restore
- Add ZX Spectrum +2A/+2B/+3 + Amstrad 40077 + NEC µPD765A + DSK
