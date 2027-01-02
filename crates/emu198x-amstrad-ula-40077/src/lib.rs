//! Amstrad 40077 gate array — the +2A / +2B / +3 ZX Spectrum's custom chip.
//!
//! Key differences from the Sinclair ULAs:
//! - Continuous CPU clock, with an active WAIT output for contention
//! - Different contention pattern: `[1, 0, 7, 6, 5, 4, 3, 2]`
//! - **No I/O contention** — the gate array is MREQ-only
//! - **No internal-op contention** — MREQ is not active during internal cycles
//! - Different contended-bank rules at `$C000` (banks 4–7, not odd banks)
//! - **No floating bus** — reads from unattached ports always return `$FF`
//!
//! Same crystal and line layout as the 128K (17.734475 MHz, 228 T/line, 311 lines).

use emu198x_bus_sinclair_zx_spectrum::MemoryBus;
use emu198x_bus_sinclair_zx_spectrum::Ula;
use emu198x_bus_sinclair_zx_spectrum::timing::{self, FrameTiming};
use emu198x_sinclair_zx_spectrum_ula::{self as ula_engine, FreeRun, UlaEngine, UlaPlus};

/// The CPU gets one access to contended RAM in this many pixels: eight T-states
/// (*ZX Spectrum +3 Manual* p. 273).
const SLOT_PERIOD: u16 = 16;

/// Pixels in the free T-state at the start of each period.
const SLOT_PIXELS: u16 = 2;

/// `/WAIT` first goes active this many pixels before a display line starts.
const WAIT_LEAD: u16 = 2;

/// Amstrad 40077 gate array.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct AmstradGateArray {
    #[serde(with = "saved_engine")]
    engine: UlaEngine,
    wait: bool,
}

/// The engine's saved form. The 40077 never shows snow, so it keeps the form
/// without snow state that its first saves used, and they still load.
mod saved_engine {
    use super::ula_engine::{self, UlaEngine, without_snow};

    pub use without_snow::serialize;

    /// A restored engine has no timing, so give it the 40077's.
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(from: D) -> Result<UlaEngine, D::Error> {
        let mut engine = without_snow::deserialize(from)?;
        engine.set_config(&ula_engine::CONFIG_PLUS2A);
        Ok(engine)
    }
}

impl AmstradGateArray {
    #[must_use]
    pub fn new() -> Self {
        Self {
            engine: UlaEngine::new(&ula_engine::CONFIG_PLUS2A),
            wait: false,
        }
    }

    /// Active level of the 40077's physical `/WAIT` output.
    ///
    /// Feed this to the CPU's WAIT input before each CPU edge. The 40077
    /// does not suppress CPU clocks; the Z80 samples WAIT at its specified
    /// falling edges and ignores it during refresh and internal cycles.
    #[must_use]
    pub fn wait_active(&self) -> bool {
        self.wait
    }

    #[must_use]
    pub fn border_color(&self) -> u8 {
        self.engine.border
    }

    /// Fits a ULAplus to the machine, or takes it out with `None`. The machine
    /// saves one apart from the rest of the chip; see
    /// [`UlaEngine::set_ulaplus`]. Its ports never hold the CPU, as no port
    /// does here.
    pub fn set_ulaplus(&mut self, ulaplus: Option<UlaPlus>) {
        self.engine.set_ulaplus(ulaplus);
    }

    /// The ULAplus, if one is fitted.
    #[must_use]
    pub fn ulaplus(&self) -> Option<&UlaPlus> {
        self.engine.ulaplus()
    }

    /// The ULAplus, to write to. Call [`Self::settle`] first.
    pub fn ulaplus_mut(&mut self) -> Option<&mut UlaPlus> {
        self.engine.ulaplus_mut()
    }

    /// Reinstall the +2A/+3 timing config after a snapshot restore.
    ///
    /// `UlaEngine::config` is `#[serde(skip)]` and falls back to the
    /// 48K config on deserialise (see `emu198x_sinclair_zx_spectrum_ula::
    /// default_config`). The Amstrad gate-array uses
    /// CONFIG_PLUS2A — different contention pattern, different line
    /// length. Call once after `restore`.
    pub fn reattach_config(&mut self) {
        self.engine.set_config(&ula_engine::CONFIG_PLUS2A);
    }
}

impl Default for AmstradGateArray {
    fn default() -> Self {
        Self::new()
    }
}

impl AmstradGateArray {
    /// Advances one half-cycle like [`Ula::tick`], but may leave its drawing
    /// owed. The clock, interrupt and contention are always up to date.
    ///
    /// Call [`Self::settle`] before anything changes screen memory, the screen
    /// shown or the border; before anything reads the framebuffer, the
    /// floating bus or the raster; and before `end_frame` or saving a state.
    #[inline]
    pub fn tick_owing(
        &mut self,
        memory: &dyn MemoryBus,
        cpu_addr: u16,
        cpu_mreq: bool,
        cpu_iorq: bool,
        cpu_rfsh: bool,
        framebuffer: &mut [u8],
    ) {
        self.step::<true>(memory, cpu_addr, cpu_mreq, cpu_iorq, cpu_rfsh, framebuffer);
    }

    /// How long the CPU may run without [`Self::tick_owing`], as long as it
    /// stops at a contended address while `contended` is set.
    #[inline]
    #[must_use]
    pub fn free_run(&self) -> FreeRun {
        self.engine.free_run(WAIT_LEAD)
    }

    /// Lets half-cycles from [`Self::free_run`] pass at once, leaving their
    /// drawing owed. The strobes are those before the CPU's last half-cycle.
    #[inline]
    pub fn pass_unheld(&mut self, half_cycles: u32, cpu_mreq: bool, cpu_iorq: bool) {
        self.wait &= half_cycles == 0;
        self.engine.pass_unheld(half_cycles, cpu_mreq, cpu_iorq);
    }

    /// Draws everything [`Self::tick_owing`] left owed.
    #[inline]
    pub fn settle(&mut self, memory: &dyn MemoryBus, framebuffer: &mut [u8]) {
        self.engine.settle(memory, framebuffer);
    }

    #[inline]
    fn step<const OWING: bool>(
        &mut self,
        memory: &dyn MemoryBus,
        cpu_addr: u16,
        cpu_mreq: bool,
        cpu_iorq: bool,
        // The Amstrad 40077/40078 gate array is not (yet) modelled as
        // exhibiting the Ferranti/Sinclair snow effect, so the refresh
        // line is unused here.
        _cpu_rfsh: bool,
        framebuffer: &mut [u8],
    ) {
        let e = &mut self.engine;
        let config = &ula_engine::CONFIG_PLUS2A;

        // /WAIT is active with /MREQ and a contended address, except in one
        // T-state of every eight (+3 manual p. 273). Ports never wait.
        //
        // The place of that free T-state comes from Rak's Timing Test on a +2A and
        // a +3. The test counts from the interrupt, at line 248 here, so line 0
        // starts at (311 - 248) x 228 = 14364. An access that starts T1 at pixel p
        // has T2's falling edge, where the Z80 samples /WAIT, at pixel p + 3.
        //
        //   NOP at | T1 at pixel | sampled at pixel | waits
        //   14362  |     -4      |        -1        |   1    first wait
        //   14363  |     -2      |         1        |   0    free
        //   14364  |      0      |         3        |   7    longest wait
        //   14490  |    252      |       255        |   1    last wait
        //   14491  |    254      |       257        |   0    free
        //
        // So pixels 0 and 1 of every 16 are free, and the waits run from two
        // pixels before the line to pixel 255.
        let to_next_line = config.pixels_per_line - e.pixel;
        let next_scan = (e.scan + 1) % config.lines_per_frame;
        let before_line = to_next_line <= WAIT_LEAD && next_scan < ula_engine::CONTENDED_LINES;
        let in_line =
            e.scan < ula_engine::CONTENDED_LINES && e.pixel < ula_engine::CONTENDED_PIXELS_PER_LINE;
        let ram_is_busy = before_line || (in_line && e.pixel % SLOT_PERIOD >= SLOT_PIXELS);
        self.wait = cpu_mreq && ram_is_busy && memory.is_contended(cpu_addr);

        if OWING {
            e.count_without_drawing();
        } else {
            e.tick_rendering(memory, framebuffer, None);
        }
        e.cpu_clock = true;

        e.track_z80_clock(cpu_iorq, cpu_mreq, cpu_iorq && (cpu_addr & 1) == 0);
    }
}

impl Ula for AmstradGateArray {
    fn tick(
        &mut self,
        memory: &dyn MemoryBus,
        cpu_addr: u16,
        cpu_mreq: bool,
        cpu_iorq: bool,
        cpu_rfsh: bool,
        framebuffer: &mut [u8],
    ) {
        self.step::<false>(memory, cpu_addr, cpu_mreq, cpu_iorq, cpu_rfsh, framebuffer);
    }

    fn cpu_clock_active(&self) -> bool {
        true
    }

    fn interrupt_active(&self) -> bool {
        self.engine.int_active
    }

    fn floating_bus(&self) -> u8 {
        // The Amstrad gate array does not expose the data bus on
        // unattached ports — reads always return $FF.
        0xFF
    }

    /// With no tape signal, bit 6 reads 0 whatever was last written.
    ///
    /// Unlike the Sinclair ULAs, the 40077 takes MIC out on pin 98 and
    /// EAR in on pin 2, and the board keeps them apart (+2A/+3 circuit
    /// diagram, issue 3, 26/1/87). The EAR pin is fed by TR4, a
    /// common-emitter stage whose base R66 (10K) pulls up to +5V, so at
    /// rest TR4 conducts and holds the pin low. The writes to bits 3 and 4
    /// that set the idle level on a 48K never reach it.
    fn read_fe(&self, port: u16, keyboard: &[u8; 8]) -> u8 {
        self.engine.read_fe(port, keyboard) & !0x40
    }

    fn write_fe(&mut self, val: u8) {
        self.engine.write_fe(val);
    }

    fn frame_timing(&self) -> &FrameTiming {
        &timing::TIMING_PLUS2A
    }

    fn end_frame(&mut self) {
        self.engine.end_frame();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One saved value, for a deserializer that needs no format crate.
    enum Field {
        U(u64),
        B(bool),
    }
    impl<'de> serde::de::IntoDeserializer<'de, serde::de::value::Error> for Field {
        type Deserializer = Self;
        fn into_deserializer(self) -> Self {
            self
        }
    }
    impl<'de> serde::Deserializer<'de> for Field {
        type Error = serde::de::value::Error;
        fn deserialize_any<V: serde::de::Visitor<'de>>(
            self,
            visitor: V,
        ) -> Result<V::Value, Self::Error> {
            match self {
                Field::U(n) => visitor.visit_u64(n),
                Field::B(b) => visitor.visit_bool(b),
            }
        }
        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
            bytes byte_buf option unit unit_struct newtype_struct seq tuple
            tuple_struct map struct enum identifier ignored_any
        }
    }

    /// The first saves held these 37 engine fields and no snow state. They
    /// still load, and the chip comes back with its own timing.
    #[test]
    fn an_original_save_loads_with_this_chips_timing() {
        use Field::{B, U};
        // pixel to idle
        let mut fields = vec![U(447), U(10), U(2), B(false), B(false), U(3)];
        fields.extend([B(false), B(true), B(true), B(false), U(0xFF), B(true)]);
        // data_reg to attr_addr
        fields.extend((0..8).map(U));
        // video to z80_iorq_prev2
        fields.extend([B(false), B(true), U(2), B(true)]);
        fields.extend((0..5).map(|_| B(false)));
        // mcycle_fall to data_latch_pending2
        fields.extend([2, 0xc123, timing::SCREEN_WIDTH as u64, 0, 0, 0, 0, 0x3c].map(U));
        assert_eq!(fields.len(), 37);

        // This fails if a field is missing or left unread.
        let from = serde::de::value::SeqDeserializer::<_, serde::de::value::Error>::new(
            fields.into_iter(),
        );
        let mut engine = saved_engine::deserialize(from).expect("an original save loads");
        assert_eq!((engine.border, engine.flash_counter), (2, 3));
        assert_eq!((engine.mcycle_fall, engine.data_latch_pending2), (2, 0x3c));

        // A +2A line has 456 pixels, so it goes on past the 448 of a 48K.
        let mut framebuffer = vec![0; timing::SCREEN_WIDTH * timing::SCREEN_HEIGHT];
        engine.tick_rendering(&UNCONTENDED, &mut framebuffer, None);
        assert_eq!((engine.pixel, engine.scan), (448, 10));
    }

    #[test]
    fn frame_timing_matches_plus2a_constants() {
        let g = AmstradGateArray::new();
        let t = g.frame_timing();
        assert_eq!(t.master_hz, 17_734_475);
        assert_eq!(t.cpu_divisor, 5);
        assert_eq!(t.tstates_per_line, 228);
        assert_eq!(t.lines_per_frame, 311);
        assert_eq!(t.tstates_per_frame, 70_908);
        assert_eq!(t.contention_pattern, [1, 0, 7, 6, 5, 4, 3, 2]);
        assert_eq!(t.contention_phase, 0);
    }

    #[test]
    fn floating_bus_always_returns_high() {
        let g = AmstradGateArray::new();
        assert_eq!(g.floating_bus(), 0xFF);
    }

    #[test]
    fn defaults_to_white_border() {
        let g = AmstradGateArray::new();
        assert_eq!(g.border_color(), 7);
        assert!(!g.interrupt_active());
    }

    #[test]
    fn write_fe_updates_border() {
        let mut g = AmstradGateArray::new();
        g.write_fe(0x02); // border = red (0b010)
        assert_eq!(g.border_color(), 2);
    }

    /// Memory whose contention answer the test chooses.
    struct Memory {
        contended: bool,
    }

    impl MemoryBus for Memory {
        fn read(&self, _addr: u16) -> u8 {
            0
        }

        fn write(&mut self, _addr: u16, _value: u8) {}

        fn is_contended(&self, _addr: u16) -> bool {
            self.contended
        }
    }

    const CONTENDED: Memory = Memory { contended: true };
    const UNCONTENDED: Memory = Memory { contended: false };

    /// Half-cycle ticks in one +2A/+3 frame: 456 pixels by 311 lines.
    const FRAME_TICKS: usize = 456 * 311;

    /// Tick index (from the start of a frame) on which the interrupt rises:
    /// line 248, pixel 1 of `CONFIG_PLUS2A`.
    const INT_RISE_TICK: usize = 248 * 456 + 1;

    fn framebuffer() -> Vec<u8> {
        vec![0; timing::SCREEN_WIDTH * timing::SCREEN_HEIGHT]
    }

    /// Count physical WAIT output while checking that the clock keeps running.
    fn waits_over_a_frame(memory: &Memory, addr: u16, mreq: bool, iorq: bool) -> usize {
        let mut g = AmstradGateArray::new();
        let mut fb = framebuffer();
        let mut stalls = 0;
        for _ in 0..FRAME_TICKS {
            let before_clock = g.engine.z80_clock_high;
            Ula::tick(&mut g, memory, addr, mreq, iorq, false, &mut fb);
            assert_ne!(g.engine.z80_clock_high, before_clock);
            assert!(g.cpu_clock_active(), "WAIT must not suppress the clock");
            if g.wait_active() {
                stalls += 1;
            }
        }
        stalls
    }

    /// Ticks from now until the interrupt line rises, and how long it stays up.
    fn interrupt_rise_and_width(g: &mut AmstradGateArray) -> (usize, usize) {
        let mut fb = framebuffer();
        let mut rise = None;
        let mut width = 0;
        for i in 1..=FRAME_TICKS {
            Ula::tick(g, &UNCONTENDED, 0, false, false, false, &mut fb);
            if g.interrupt_active() {
                rise.get_or_insert(i);
                width += 1;
            }
        }
        (rise.unwrap_or(0), width)
    }

    #[test]
    fn default_is_the_same_as_new() {
        let g = AmstradGateArray::default();
        assert_eq!(g.border_color(), 7);
        assert!(g.cpu_clock_active());
        assert!(!g.interrupt_active());
        assert_eq!(g.frame_timing().tstates_per_frame, 70_908);
    }

    #[test]
    fn frame_is_two_ticks_per_t_state() {
        let g = AmstradGateArray::new();
        assert_eq!(FRAME_TICKS, g.frame_timing().tstates_per_frame as usize * 2);
    }

    #[test]
    fn interrupt_pulse_is_32_t_states_on_line_248() {
        let mut g = AmstradGateArray::new();
        let (rise, width) = interrupt_rise_and_width(&mut g);
        assert_eq!(rise, INT_RISE_TICK);
        // 64 half-cycle ticks is 32 T-states, the ASIC's shorter pulse.
        assert_eq!(width, 64);
    }

    #[test]
    fn reattach_config_restores_plus2a_timing() {
        let mut g = AmstradGateArray::new();
        // What a snapshot restore leaves behind: the engine's skipped
        // config falls back to the 48K one.
        g.engine.set_config(&ula_engine::CONFIG_48K);
        g.reattach_config();
        let (rise, width) = interrupt_rise_and_width(&mut g);
        assert_eq!(rise, INT_RISE_TICK);
        assert_eq!(width, 64);
    }

    #[test]
    fn end_frame_rewinds_the_beam_and_counts_flash() {
        let mut g = AmstradGateArray::new();
        let mut fb = framebuffer();
        for _ in 0..1_000 {
            Ula::tick(&mut g, &UNCONTENDED, 0, false, false, false, &mut fb);
        }
        assert_ne!((g.engine.scan, g.engine.pixel), (0, 0));
        g.end_frame();
        assert_eq!((g.engine.scan, g.engine.pixel), (0, 0));
        assert_eq!(g.engine.flash_counter, 1);
        assert!(!g.engine.flash_active);

        // The beam restarts from the top: the interrupt is a full
        // frame-start distance away again.
        let (rise, _) = interrupt_rise_and_width(&mut g);
        assert_eq!(rise, INT_RISE_TICK);
    }

    #[test]
    fn flash_turns_on_after_sixteen_frames() {
        let mut g = AmstradGateArray::new();
        for _ in 0..15 {
            g.end_frame();
        }
        assert!(!g.engine.flash_active);
        g.end_frame();
        assert!(g.engine.flash_active);
    }

    #[test]
    fn contended_memory_wait_is_asserted_only_in_the_display_window() {
        let mut g = AmstradGateArray::new();
        let mut fb = framebuffer();
        let mut stalls = 0;
        for _ in 0..FRAME_TICKS {
            let pixel = g.engine.pixel;
            let scan = g.engine.scan;
            Ula::tick(&mut g, &CONTENDED, 0x4000, true, false, false, &mut fb);
            assert!(g.cpu_clock_active(), "WAIT must not suppress the clock");
            if g.wait_active() {
                stalls += 1;
                let at_line_wrap = pixel >= 454 && (scan < 191 || scan == 310);
                assert!(
                    at_line_wrap || (scan < 192 && pixel < 256),
                    "stall outside the contention window at {scan}:{pixel}",
                );
            }
        }
        assert!(stalls > 0);
    }

    #[test]
    fn wait_window_brackets_the_first_and_last_ram_slots() {
        let mut g = AmstradGateArray::new();
        g.engine.scan = 310;
        g.engine.pixel = 453;
        let mut fb = framebuffer();
        let mut wait_ticks = Vec::new();
        for tick in 0..264 {
            Ula::tick(&mut g, &CONTENDED, 0x4000, true, false, false, &mut fb);
            if g.wait_active() {
                wait_ticks.push(tick);
            }
        }
        assert!(wait_ticks.starts_with(&[1, 2, 5, 6]), "{wait_ticks:?}");
        assert!(
            wait_ticks.ends_with(&[255, 256, 257, 258]),
            "{wait_ticks:?}"
        );
    }

    #[test]
    fn falling_edge_arrivals_wait_for_the_next_ram_slot() {
        // Sample WAIT on consecutive falling edges, not on every half-cycle.
        // Amstrad allows one RAM slot in eight T-states (manual p. 273).
        let mut measured = Vec::new();
        for arrival in 0..8 {
            let mut g = AmstradGateArray::new();
            g.engine.scan = 64;
            g.engine.pixel = 15 + 2 * arrival;
            let mut fb = framebuffer();
            let mut waits = 0;
            loop {
                Ula::tick(&mut g, &CONTENDED, 0x4000, true, false, false, &mut fb);
                assert!(g.cpu_clock_active());
                if !g.wait_active() {
                    break;
                }
                waits += 1;
                assert!(waits < 8, "no RAM slot within eight T-states");
                Ula::tick(&mut g, &CONTENDED, 0x4000, true, false, false, &mut fb);
            }
            measured.push(waits);
        }
        assert_eq!(measured, [1, 0, 7, 6, 5, 4, 3, 2]);
    }

    #[test]
    fn refresh_can_assert_wait_without_stopping_the_clock() {
        let mut g = AmstradGateArray::new();
        g.engine.scan = 64;
        g.engine.pixel = 15;
        let mut fb = framebuffer();
        let before = g.engine.z80_clock_high;
        Ula::tick(&mut g, &CONTENDED, 0, true, false, true, &mut fb);
        assert!(g.wait_active());
        assert!(g.cpu_clock_active());
        assert_ne!(g.engine.z80_clock_high, before);
    }

    #[test]
    fn no_contention_without_mreq() {
        // Control: the same address and memory do stall once MREQ is up.
        assert!(waits_over_a_frame(&CONTENDED, 0x4000, true, false) > 0);
        assert_eq!(waits_over_a_frame(&CONTENDED, 0x4000, false, false), 0);
    }

    #[test]
    fn io_requests_are_never_contended() {
        // An even port in the contended range with IORQ asserted: the
        // Sinclair ULAs would stall here, the gate array does not.
        assert_eq!(waits_over_a_frame(&CONTENDED, 0x40FE, false, true), 0);
    }

    #[test]
    fn a_fitted_ulaplus_leaves_every_frame_as_long() {
        for port in [0xBF3B, 0xFF3B] {
            let mut g = AmstradGateArray::new();
            let mut fb = framebuffer();
            g.set_ulaplus(Some(UlaPlus::new(&fb)));
            for _ in 0..FRAME_TICKS {
                Ula::tick(&mut g, &CONTENDED, port, false, true, false, &mut fb);
                assert!(g.cpu_clock_active() && !g.wait_active());
            }
        }
    }

    #[test]
    fn uncontended_addresses_never_stall() {
        assert_eq!(waits_over_a_frame(&UNCONTENDED, 0x8000, true, false), 0);
    }

    #[test]
    fn read_fe_clears_ear_with_no_keys_down() {
        let g = AmstradGateArray::new();
        assert_eq!(g.read_fe(0xFEFE, &[0x1F; 8]), 0xBF);
    }

    #[test]
    fn read_fe_keeps_ear_low_whatever_was_written() {
        let mut g = AmstradGateArray::new();
        // MIC and EAR bits both set: on a 48K this would raise bit 6.
        g.write_fe(0x18);
        assert_eq!(g.read_fe(0xFEFE, &[0x1F; 8]) & 0x40, 0);
        assert_eq!(g.border_color(), 0);
    }

    #[test]
    fn read_fe_reports_keys_on_selected_half_rows() {
        let g = AmstradGateArray::new();
        let mut keys = [0x1F; 8];
        keys[0] = 0x1E; // bit 0 down on half-row 0
        keys[7] = 0x0F; // bit 4 down on half-row 7

        // $FEFE selects only half-row 0.
        assert_eq!(g.read_fe(0xFEFE, &keys), 0xBE);
        // $7FFE selects only half-row 7.
        assert_eq!(g.read_fe(0x7FFE, &keys), 0xAF);
        // $00FE selects every half-row, so both keys show.
        assert_eq!(g.read_fe(0x00FE, &keys), 0xAE);
        // $FFFE selects none.
        assert_eq!(g.read_fe(0xFFFE, &keys), 0xBF);
    }
}
