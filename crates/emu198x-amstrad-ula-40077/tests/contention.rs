//! Measure how long a contended memory read waits, from every T-state in a
//! frame, and check the pattern against Amstrad's manual.
//!
//! The *ZX Spectrum +3 Manual* p. 273 says that during 128 of the 228
//! T-states in a line, on 192 of the 311 lines, the CPU is allowed one
//! access to contended RAM in every eight T-states, and is held by wait
//! states. So a read arriving `n` T-states before a slot waits `n`, and
//! never more than seven.
//!
//! Where the pattern sits in the frame comes from real machines: Patrik
//! Rak's Timing Test v0.3, run on a +2A and a +3
//! (<https://github.com/redcode/ZXSpectrum/wiki/Timing-Test>). The unit tests
//! in `src/lib.rs` pin that position.

use emu198x_amstrad_ula_40077::AmstradGateArray;
use emu198x_bus_sinclair_zx_spectrum::MemoryBus;
use emu198x_bus_sinclair_zx_spectrum::Ula;
use emu198x_bus_sinclair_zx_spectrum::timing::{SCREEN_HEIGHT, SCREEN_WIDTH};

/// Display lines, which are the ones that share memory with the CPU.
const DISPLAY_LINES: usize = 192;

/// The 128 contended T-states hold sixteen slots. A read can also arrive
/// just before the first of them and wait, which makes seventeen runs.
const RUNS_PER_LINE: usize = 128 / 8 + 1;

/// The CPU gets one RAM slot in this many T-states (manual p. 273).
const SLOT_TSTATES: u32 = 8;

struct Contended;

impl MemoryBus for Contended {
    fn read(&self, _addr: u16) -> u8 {
        0
    }

    fn write(&mut self, _addr: u16, _value: u8) {}

    fn is_contended(&self, _addr: u16) -> bool {
        true
    }
}

/// A three-T-state memory read, with complete TW pairs at T2 falling.
fn mcycle_cost(gate: &mut AmstradGateArray, framebuffer: &mut [u8]) -> u32 {
    let mut phase = 0usize;
    let mut ticks = 0usize;
    while phase < 6 {
        assert!(ticks < 128, "memory cycle never completed");
        let mreq = (1..=5).contains(&phase);
        Ula::tick(gate, &Contended, 0x4000, mreq, false, false, framebuffer);
        assert!(gate.cpu_clock_active(), "WAIT must not suppress clocks");
        ticks += 1;
        if phase == 3 && gate.wait_active() {
            phase = 2;
        } else {
            phase += 1;
        }
    }
    assert_eq!((ticks - 6) % 2, 0, "WAIT must add complete T-states");
    ((ticks - 6) / 2) as u32
}

/// Probe every arrival in one frame from a free-running beam. Back-to-back
/// memory cycles sample a synchronized subset of phases and can miss the
/// longest wait entirely, so they cannot establish the frame's maximum.
fn mcycle_costs() -> Vec<u32> {
    let mut gate = AmstradGateArray::new();
    let mut framebuffer = vec![0; SCREEN_WIDTH * SCREEN_HEIGHT];
    let frame_tstates = gate.frame_timing().tstates_per_frame;
    for _ in 0..frame_tstates * 2 {
        Ula::tick(
            &mut gate,
            &Contended,
            0x4000,
            false,
            false,
            false,
            &mut framebuffer,
        );
    }
    let mut costs = Vec::new();
    for _ in 0..frame_tstates {
        let mut probe = gate.clone();
        costs.push(mcycle_cost(&mut probe, &mut framebuffer));
        for _ in 0..2 {
            Ula::tick(
                &mut gate,
                &Contended,
                0x4000,
                false,
                false,
                false,
                &mut framebuffer,
            );
        }
    }
    costs
}

#[test]
fn a_contended_read_waits_for_the_next_slot_in_eight() {
    let costs = mcycle_costs();
    assert_eq!(costs.iter().copied().max(), Some(SLOT_TSTATES - 1));

    // Each arrival one T-state later waits one T-state less, until a read
    // lands on the slot itself and the next one waits the longest.
    let mut runs = 0;
    for (t, &cost) in costs.iter().enumerate() {
        let next = costs[(t + 1) % costs.len()];
        if cost > 0 {
            assert_eq!(next, cost - 1, "arrival {t}");
        } else if next > 0 {
            runs += 1;
        }
    }
    assert_eq!(runs, RUNS_PER_LINE * DISPLAY_LINES);
}
