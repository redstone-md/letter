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
    #[cfg(windows)]
    if tries("walk") {
        std::thread::spawn(|| {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(58));
                walk();
            }
        });
    }
}

/// Counts what the heap of the process holds, by the size of its blocks.
#[cfg(windows)]
fn walk() {
    use winsafe::co::PROCESS_HEAP;
    const LIMITS: [usize; 8] = [64, 256, 1024, 4096, 16_384, 65_536, 262_144, 1_048_576];
    let (mut busy, mut count) = ([0_usize; 9], [0_usize; 9]);
    let (mut free, mut overhead, mut uncommitted) = (0_usize, 0_usize, 0_usize);
    let mut fault = None;
    {
        let Ok(heap) = winsafe::HHEAP::GetProcessHeap() else {
            return;
        };
        let _lock = heap.HeapLock();
        // Nothing in here may allocate.
        for entry in heap.HeapWalk() {
            match entry {
                Ok(entry) if entry.wFlags.has(PROCESS_HEAP::REGION) => {}
                Ok(entry) if entry.wFlags.has(PROCESS_HEAP::UNCOMMITTED_RANGE) => {
                    uncommitted += entry.cbData as usize;
                }
                Ok(entry) => {
                    let size = entry.cbData as usize;
                    overhead += usize::from(entry.cbOverhead);
                    if entry.wFlags.has(PROCESS_HEAP::ENTRY_BUSY) {
                        let class = LIMITS.partition_point(|limit| *limit < size);
                        busy[class] += size;
                        count[class] += 1;
                    } else {
                        free += size;
                    }
                }
                Err(error) => {
                    fault = Some(error);
                    break;
                }
            }
        }
    }
    let kilobytes = busy.map(|bytes| bytes / 1024);
    let total = busy.iter().sum::<usize>() / 1024;
    let (free, overhead, uncommitted) = (free / 1024, overhead / 1024, uncommitted / 1024);
    tracing::info!(
        total,
        free,
        overhead,
        uncommitted,
        ?kilobytes,
        ?count,
        ?fault,
        "heap in KB"
    );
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
