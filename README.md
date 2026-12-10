# amstrad-ula-40077

The Amstrad 40077 gate array, the ULA of the ZX Spectrum +2A, +2B and +3, as
a Rust crate you can use on its own.

| Crate | Registry |
|---|---|
| [`emu198x-amstrad-ula-40077`](https://github.com/emu198x/amstrad-ula-40077/tree/main/crates/emu198x-amstrad-ula-40077) | [crates.io](https://crates.io/crates/emu198x-amstrad-ula-40077) |

Part of [Emu198x](https://emu198x.github.io/), a family of cycle-accurate
retro-computing emulators. The +2A, +2B and +3 use it.

## What it models

The chip implements the `Ula` trait from `emu198x-bus-sinclair-zx-spectrum`
over the shared video engine in `emu198x-sinclair-zx-spectrum-ula`. It adds
its own contention and port decoding. It keeps the 128K's display geometry
(17.734475 MHz, 228 T-states a line, 311 lines) and differs from the Sinclair
ULAs in these ways:

- **Continuous CPU clock and a `/WAIT` output.** The chip never stops the CPU
  clock. It drives a physical `/WAIT` pin that the machine feeds to the Z80
  before every CPU edge.
- **Its own contention pattern**, `[1, 0, 7, 6, 5, 4, 3, 2]`, and different
  contended-bank rules at `$C000` (banks 4 to 7, not odd banks).
- **No contention on I/O or internal cycles.** The chip is MREQ-only.
- **No floating bus.** Reads from unattached ports return `$FF`.
- **Port `$FE` reads** with bit 6 low when no tape signal is present.
- **A 32 T-state interrupt pulse** on line 248.

It renders palette indices. Converting them to RGBA is a separate stage.
The machine ticks the chip every half-cycle before the CPU and reads its pins
between ticks. The crate makes no bus callbacks.

The source names the +2A, +2B and +3 and one chip, the 40077. One source
comment calls the chip "the Amstrad 40077/40078". The crate models a single
gate array and does not distinguish revisions, and I have not checked whether
any revision behaves differently.

## Using it

```rust
use emu198x_amstrad_ula_40077::AmstradGateArray;
use emu198x_bus_sinclair_zx_spectrum::timing::{SCREEN_HEIGHT, SCREEN_WIDTH};
use emu198x_bus_sinclair_zx_spectrum::{MemoryBus, Ula};

/// The caller supplies memory and says which addresses are contended.
struct Ram([u8; 0x10000]);

impl MemoryBus for Ram {
    fn read(&self, addr: u16) -> u8 {
        self.0[usize::from(addr)]
    }
    fn write(&mut self, addr: u16, value: u8) {
        self.0[usize::from(addr)] = value;
    }
    fn is_contended(&self, addr: u16) -> bool {
        (0x4000..0x8000).contains(&addr)
    }
}

let ram = Ram([0; 0x10000]);
let mut gate_array = AmstradGateArray::new();
let mut framebuffer = vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT];

// One half-cycle: address bus, MREQ, IORQ, RFSH, then the framebuffer.
gate_array.tick(&ram, 0x4000, true, false, false, &mut framebuffer);

// Feed this to the Z80's WAIT input before the next CPU edge.
let _wait = gate_array.wait_active();
```

The [API documentation](https://docs.rs/emu198x-amstrad-ula-40077) is on
docs.rs.

## How it is checked

Each row is a group of tests in
[`src/lib.rs`](https://github.com/emu198x/amstrad-ula-40077/blob/main/crates/emu198x-amstrad-ula-40077/src/lib.rs)
or in
[`tests/`](https://github.com/emu198x/amstrad-ula-40077/tree/main/crates/emu198x-amstrad-ula-40077/tests).
FUSE and SpecIde are implementations, not measurements of hardware.

| Area | Checked against |
|---|---|
| Contention across a whole frame | FUSE 1.7.0 `spectrum.c` (`contention_pattern_76543210` and `contend_delay_common`) and libspectrum 1.6.0 `timings_frame_amstrad_asic`, in `tests/fuse_differential.rs`. The test file cites the *Amstrad +3 manual* p. 273 for `/WAIT` |
| `/WAIT` window and the eight falling-edge arrivals | The *Amstrad +3 manual* p. 273, which the test comments cite for one RAM slot in eight T-states |
| Port `$FE` bit 6 | The +2A/+3 circuit diagram, issue 3, 26/1/87, and FUSE, which reads `$BF`; both named in a source comment |
| Frame constants, interrupt pulse, I/O and refresh controls, keyboard rows | The values the tests state. No source is named |
| Save and restore | The unit tests only |

A plan note in the repository records that the integrated emulator's +3 replay
of the Timing Test v0.3 matched all 160 observations from two published
hardware runs, one on a +2A and one on a +3. That replay is not in this
repository. See the
[plan](https://github.com/emu198x/amstrad-ula-40077/blob/main/docs/plans/2026-11-30-wait-phase.md).

No test here compares the crate with a recording from a real +2A, +2B or +3.

## Known accuracy bugs

Every Emu198x chip shares one issue tracker, in the
[emulator's repository](https://github.com/emu198x/emu198x/issues?q=is%3Aissue%20is%3Aopen%20label%3Achip%3Aamstrad-ula-40077),
where this chip's issues carry the `chip:amstrad-ula-40077` label. This list
was last checked against it on 10 December 2026.

No accuracy bugs are open against this chip.

## Uncertainties

These are places where I don't know that the crate is right.

- **Timing inside a half-cycle.** I compared the one-in-eight slot phase with
  SpecIde's gate-array implementation. Propagation within a half-cycle is not
  qualified.
- **Agreement with FUSE.** A plan note records that on a given Emu198x build
  the strict +2A differential scored 17 mismatches in 375,023 FUSE
  comparisons, none of them on `NOP`. I don't know whether that is still the
  count.
- **Snow.** The crate does not model the Ferranti snow effect, and the source
  says only that the 40077/40078 is "not (yet)" modelled as showing it. It is
  not established whether this chip shows a refresh or fetch artefact at all.
  ([emu198x#2519](https://github.com/emu198x/emu198x/issues/2519))

## Not modelled

- **Snow or any refresh artefact.** See above.
  ([emu198x#2519](https://github.com/emu198x/emu198x/issues/2519))

## Reporting a difference from real hardware

Open an issue on
[emu198x/emu198x](https://github.com/emu198x/emu198x/issues/new/choose),
whether you use this crate on its own or inside the emulator. This
repository takes pull requests but not issues, so that every report is in
one place and nobody has to know which chip is at fault before filing.

The most useful reports name the Spectrum model and board revision, include
the program or register sequence, and say what real hardware does and how you
know: a manual page, a recording, or a test such as the Timing Test.

## Contributing

See the [contributing guide](https://github.com/emu198x/.github/blob/main/CONTRIBUTING.md).
A fix should cite the hardware source it follows and come with a test that
fails without it.

## Save states and migration

Two changes alter the serialized layout, so the machine that owns the chip
must version its own snapshots and reject older payloads before decoding.

- **Physical `/WAIT`.** The chip saves its live `/WAIT` output. The CPU clock
  runs continuously, so feed `wait_active()` into the CPU's WAIT input before
  every CPU edge. The CPU must sample WAIT on the documented falling edges and
  ignore it during refresh. The Spectrum +2A, +2B and +3 runtime uses snapshot
  version 20. The Ferranti clock-gating contract is a different one.
- **Pipeline state.** From 0.2 the serialized state keeps the video engine's
  pending fetches, border latch, VidEN and falling-edge phase and address. The
  positional layout differs from 0.1, and the missing state cannot be
  recovered exactly. The owner must still reattach its timing configuration
  after a restore.

The evidence for the `/WAIT` model is the *Amstrad +3 manual* pp. 199 and 273
and the +3 service circuit diagrams, in which the NWAIT pin of IC2 is separate
from CLK.

## Releases and licence

The crate is versioned on its own and bumps only when it changes; see the
[changelog](https://github.com/emu198x/amstrad-ula-40077/blob/main/crates/emu198x-amstrad-ula-40077/CHANGELOG.md).
Releases go through release-plz: merging its release pull request tags the
crate and publishes it.

Licensed GPL-2.0-or-later.
