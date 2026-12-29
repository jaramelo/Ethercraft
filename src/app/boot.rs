//! Process setup: working directory and crash log.

use std::io;

pub fn rebase_working_dir() -> io::Result<()> {
    // Desktop shortcuts may have an unrelated working directory. A portable
    // release resolves assets and saves beside its executable.
    if std::env::args().len() == 1 {
        if let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_owned()))
        {
            std::env::set_current_dir(dir)?;
        }
    }
    Ok(())
}

pub fn install_crash_hook() {
    // The console closes with the game; keep the reason for a crash on disk.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        if let Ok(mut log) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("aether_crash.log")
        {
            let _ = writeln!(
                log,
                "{info}\n{}\n",
                std::backtrace::Backtrace::force_capture()
            );
        }
        default_hook(info);
        if std::thread::current().name() == Some("main") {
            tell_why(&info.to_string());
        }
    }));
}

/// The release has no console on Windows: without this the window would only
/// vanish. Elsewhere the terminal already shows the reason.
pub fn tell_why(reason: &str) {
    #[cfg(windows)]
    {
        // Playtests have nobody to close the box.
        if ["AETHER_SMOKE_SCENARIO", "AETHER_BENCHMARK_SECONDS"].iter().any(|v| std::env::var_os(v).is_some()) || cfg!(test) {
            return;
        }
        #[link(name = "user32")]
        extern "system" {
            fn MessageBoxW(owner: *mut std::ffi::c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
        }
        const ERROR_ICON: u32 = 0x10;
        const ON_TOP: u32 = 0x4_0000;
        let wide = |s: &str| s.encode_utf16().filter(|c| *c != 0).chain([0]).collect::<Vec<u16>>();
        let folder = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
        let text = wide(&format!("O jogo parou por causa de um erro:\n\n{reason}\n\nOs detalhes ficam em aether_crash.log, na pasta {folder}"));
        let title = wide("Jaramelocraft");
        // SAFETY: both strings end in zero and outlive the call.
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), ERROR_ICON | ON_TOP) };
    }
    #[cfg(not(windows))]
    let _ = reason;
}
