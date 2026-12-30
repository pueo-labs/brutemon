// Keep the original Cargo target for installed scripts. Both executable names
// compile the same entry point, including worker dispatch and exit handling.
include!("main.rs");
