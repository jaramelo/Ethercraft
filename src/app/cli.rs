//! Command-line parsing and usage text.

use std::path::PathBuf;

pub struct Cli {
    pub seed: u64,
    pub save_dir: Option<PathBuf>,
    pub obj: Option<PathBuf>,
    pub play: bool,
    pub menu: bool,
    /// `--dump-planet <system_seed> <index> <dir>`: write the v10 debug dump and exit.
    pub dump_planet: Option<(u64, usize, PathBuf)>,
    /// `--wonder-report [id]`: sample every wonder (or one id) and print how
    /// many solid voxels its shapes build, then exit. Headless smoke test.
    pub wonder_report: Option<Option<u16>>,
}

fn usage() -> ! {
    eprintln!(
        "Uso: aether_engine [semente_u64] [--save-dir pasta] [--obj arquivo.obj] [--play] [--menu] [--dump-planet sistema índice pasta] [--wonder-report [id]]"
    );
    std::process::exit(2);
}

pub fn parse() -> Cli {
    let mut args = std::env::args().skip(1).peekable();
    let seed = if args.peek().is_some_and(|arg| !arg.starts_with("--")) {
        args.next()
            .unwrap()
            .parse::<u64>()
            .unwrap_or_else(|_| usage())
    } else {
        // Seed aleatória por execução para um novo universo; exibida para
        // reprodução. Combine tempo (nanos) com o ID do processo.
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        now ^ (std::process::id() as u64)
    };
    println!("UNIVERSE SEED: {seed}  (use este número para reproduzir o mesmo universo)");
    let (mut save_dir, mut obj) = (None, None);
    let desktop_launch = std::env::args().len() == 1;
    let mut play = desktop_launch;
    let mut menu = desktop_launch;
    if desktop_launch {
        save_dir = Some(PathBuf::from("saves"));
    }
    let mut dump_planet = None;
    let mut wonder_report = None;
    while let Some(flag) = args.next() {
        if flag == "--wonder-report" && wonder_report.is_none() {
            let id = args.peek().and_then(|a| a.parse::<u16>().ok());
            if id.is_some() {
                args.next();
            }
            wonder_report = Some(id);
            continue;
        }
        if flag == "--dump-planet" && dump_planet.is_none() {
            let system = args.next().and_then(|a| a.parse().ok()).unwrap_or_else(|| usage());
            let index = args.next().and_then(|a| a.parse().ok()).unwrap_or_else(|| usage());
            dump_planet = Some((system, index, PathBuf::from(args.next().unwrap_or_else(|| usage()))));
            continue;
        }
        if flag == "--play" && !play {
            play = true;
            continue;
        }
        if flag == "--menu" && !menu {
            menu = true;
            continue;
        }
        let path = PathBuf::from(args.next().unwrap_or_else(|| usage()));
        match flag.as_str() {
            "--save-dir" if save_dir.is_none() => save_dir = Some(path),
            "--obj" if obj.is_none() => obj = Some(path),
            _ => usage(),
        }
    }
    Cli {
        seed,
        save_dir,
        obj,
        play,
        menu,
        dump_planet,
        wonder_report,
    }
}
