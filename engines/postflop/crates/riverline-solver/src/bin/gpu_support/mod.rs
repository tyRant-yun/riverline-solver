//! Resource receipt for short-lived GPU preprocessing / independent checking.
#[cfg(windows)]
pub fn peak_working_set() -> Option<usize> {
    #[repr(C)]
    struct Counters {
        size: u32,
        faults: u32,
        sizes: [usize; 9],
    }
    #[link(name = "psapi")]
    extern "system" {
        fn GetProcessMemoryInfo(process: isize, counters: *mut Counters, size: u32) -> i32;
    }
    let mut c = Counters {
        size: std::mem::size_of::<Counters>() as u32,
        faults: 0,
        sizes: [0; 9],
    };
    // -1 is the documented pseudo handle for the current process.
    let ok = unsafe { GetProcessMemoryInfo(-1, &mut c, std::mem::size_of::<Counters>() as u32) };
    (ok != 0).then_some(c.sizes[0])
}
#[cfg(not(windows))]
pub fn peak_working_set() -> Option<usize> {
    None
}
