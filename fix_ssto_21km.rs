// Investigation of SSTO 21 km crash issue
// The altitude 21292.7 m exactly corresponds to TERMINAL_HOLD = 0.82
// 
// Mechanism:
// - In window.rs line 4041: transfer.hold = !(chunks.chunks.contains_key(&pad) && viewport.terrain.contains_key(&pad));
// - This sets hold=true when landing pad terrain is not loaded
// - In tick_transfer: if landing && hold && progress >= TERMINAL_HOLD (0.82), don't increment elapsed
// - t stalls at 0.82, which gives altitude = 21292.7 m for any planet
//
// The fix: In normal gameplay, hold should not be set to true during player-controlled descent.
// The terrain check in window.rs may be interfering with normal SSTO landings.

// ORIGINAL CODE (window.rs line 4041):
// transfer.hold = !(chunks.chunks.contains_key(&pad) && viewport.terrain.contains_key(&pad));

// PROPOSED FIX: Only set hold in specific circumstances, not during normal planetary scanner descent.
// We could:
// 1. Remove the hold assignment entirely
// 2. Only set hold if we're in a specific scenario (e.g., auto-landing from navigation, not planetary scanner)
// 3. Move the hold logic to a more appropriate place

// The key insight: TERMINAL_HOLD = 0.82 causes the SSTO to appear to "stop at 21 km"
// This is likely a terrain streaming feature that was meant for a different purpose.