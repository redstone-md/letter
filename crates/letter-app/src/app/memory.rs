//! Memory that the program does not need any more goes back to the system.

/// The allocator of glibc keeps what the first reading of a mailbox needed for
/// as long as the program runs, and it runs all day.
#[cfg(target_os = "linux")]
#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Call it first. Free pages then do not wait for others before they go.
pub fn prepare() {
    #[cfg(target_os = "linux")]
    mimalloc::option_set(mimalloc::sys::mi_option_purge_delay, 0);
}

/// Gives back what is free at this moment. For a time when nothing happens.
pub fn give_back() {
    #[cfg(target_os = "linux")]
    mimalloc::collect(true);
}
