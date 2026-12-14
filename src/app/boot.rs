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
    }));
}
