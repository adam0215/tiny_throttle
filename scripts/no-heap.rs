//! A freestanding final artifact. Linking std duplicates the panic handler.
//! Linking alloc without a global allocator fails even if the code never runs.
#![no_std]
#![forbid(unsafe_code)]

extern crate frottle_flight;
extern crate frottle_frame;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
