//! Memory that the program does not need any more goes back to the system.

/// The allocator of glibc keeps what the first reading of a mailbox needed for
/// as long as the program runs, and it runs all day. The feature `override` of
/// the crate takes it away from SQLite and other C libraries as well.
#[cfg(any(target_os = "linux", feature = "trial-mimalloc"))]
#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Call it first. Free pages then do not wait for others before they go.
pub fn prepare() {
    #[cfg(any(target_os = "linux", feature = "trial-mimalloc"))]
    mimalloc::option_set(mimalloc::sys::mi_option_purge_delay, 0);
}

/// Whether `LETTER_TRIAL` names this measure. Only for measuring.
pub fn tries(measure: &str) -> bool {
    std::env::var("LETTER_TRIAL").is_ok_and(|all| all.split(',').any(|one| one == measure))
}

/// Gives back what is free at this moment. For a time when nothing happens.
pub fn give_back() {
    #[cfg(any(target_os = "linux", feature = "trial-mimalloc"))]
    mimalloc::collect(true);
    #[cfg(windows)]
    {
        if tries("compact") {
            let freed = winsafe::HHEAP::GetProcessHeap().and_then(|heap| heap.HeapCompact(None));
            tracing::info!(?freed, "the heap was compacted");
        }
        if tries("trim") {
            let trimmed = winsafe::HPROCESS::GetCurrentProcess().EmptyWorkingSet();
            tracing::info!(?trimmed, "the working set was emptied");
        }
    }
}
