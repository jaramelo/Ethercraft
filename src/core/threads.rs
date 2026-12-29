//! Background-thread policy. Chunk generation, meshing, planning and saving
//! must never compete with the render thread on small CPUs (4 cores without
//! SMT starved the main loop and produced 100-900 ms frame gaps). Workers run
//! below normal priority, except the mesh workers (see `terrain_jobs`), and
//! their count is sized from the core count.

/// Lower the calling thread's scheduling priority (no-op off Windows).
pub fn lower_current_priority() {
    #[cfg(windows)]
    {
        extern "system" {
            fn GetCurrentThread() -> isize;
            fn SetThreadPriority(thread: isize, priority: i32) -> i32;
        }
        const THREAD_PRIORITY_BELOW_NORMAL: i32 = -1;
        // SAFETY: GetCurrentThread returns a pseudo-handle valid for the
        // calling thread; SetThreadPriority only changes its scheduling.
        unsafe {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
    }
}

/// Raise the calling (render) thread above the rest of the desktop's normal
/// threads, so a busy worker holding a core cannot cost it whole frames.
pub fn raise_render_priority() {
    #[cfg(windows)]
    {
        extern "system" {
            fn GetCurrentThread() -> isize;
            fn SetThreadPriority(thread: isize, priority: i32) -> i32;
        }
        const THREAD_PRIORITY_HIGHEST: i32 = 2;
        // SAFETY: same calls as `lower_current_priority`, on the caller itself.
        unsafe {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        }
    }
}

/// 1 ms OS timer resolution for frame pacing (Windows defaults to 15.6 ms,
/// so a 16 ms frame sleep often woke at 31 ms). No-op elsewhere.
pub fn fine_timer() {
    #[cfg(windows)]
    {
        #[link(name = "winmm")]
        extern "system" {
            fn timeBeginPeriod(period: u32) -> u32;
        }
        // SAFETY: plain Win32 call; the period stays until process exit.
        unsafe {
            timeBeginPeriod(1);
        }
    }
}

/// Opening the game for the first time can keep the main thread busy for many
/// seconds (the driver compiles every shader). Windows would call the window
/// "not responding" after five and offer to close the game on a click. Must
/// run before the window exists. No-op elsewhere.
pub fn never_look_hung() {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn DisableProcessWindowsGhosting();
        }
        // SAFETY: plain Win32 call without arguments; lasts until exit.
        unsafe {
            DisableProcessWindowsGhosting();
        }
    }
}

/// Logical CPUs reported by the OS (at least 1).
pub fn logical_cpus() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// Voxel generation workers: leave the main thread and the GPU driver free.
pub fn generator_workers() -> usize {
    worker_split(logical_cpus()).0
}

/// Mesh workers.
pub fn mesh_workers() -> usize {
    worker_split(logical_cpus()).1
}

/// (generators, meshers) for a CPU count. One core stays reserved for the
/// render thread; with the frame cap it sleeps between frames, so the
/// below-normal workers can use the rest (4 threads: 2 generators, not 1,
/// or terrain cannot keep up with flight).
pub const fn worker_split(cpus: usize) -> (usize, usize) {
    let free = if cpus > 3 { cpus - 1 } else { 1 };
    let mesh = if free >= 4 { 2 } else { 1 };
    let generate = if free > mesh { free - mesh } else { 1 };
    let generate = if generate > 4 { 4 } else { generate };
    (generate, mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_cpus_keep_two_cores_for_rendering() {
        assert_eq!(worker_split(1), (1, 1));
        assert_eq!(worker_split(4), (2, 1));
        assert_eq!(worker_split(6), (3, 2));
        assert_eq!(worker_split(16), (4, 2));
        lower_current_priority(); // must not panic
    }
}
