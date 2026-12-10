# Match the Amstrad contention phase measured on +2A and +3 hardware

1. Compare the Timing Test v0.3 contended-NOP output on the two published
   hardware runs, and Emu198x before and after physical WAIT.
2. Correct the WAIT window at the chip, preserving video, interrupt and CPU
   clock phases. Check the first and last RAM slots including line wrap.
3. Run the crate tests, clippy and the integrated hardware and Fuse replays
   with a temporary local dependency override.

The original 0.3.0 gate's fetch-relative WAIT window charged 11 T-states
at Timing Test label 14365 and skipped the 5-T-state arrival at 14362.
The updated +3 guest replay matches all 160 observations from the
published +2A and +3 runs, including both edges of the window.
[Patrik Rak, Timing Test v0.3 (2013-12-09), results on real hardware](https://github.com/redcode/ZXSpectrum/wiki/Timing-Test#results-on-real-hardware)

On Emu198x main, the strict +2A differential scored 17 mismatches across
375,023 Fuse comparisons, with zero NOP mismatches. The interrupt origin,
delay table, and two machine-level refresh contention tests also passed.

4. Keep the release on the UlaEngine version used by existing Amstrad
   v20 snapshots. Verify the published emulator's v20 reader and writer
   through the native save-state entry points with the candidate crate.
