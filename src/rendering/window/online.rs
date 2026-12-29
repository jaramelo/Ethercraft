//! Couples the multiplayer session to the window: entering a friend's world,
//! coming home from it, and closing it on every way out.
use super::*;
use crate::{
    mothership_store::MothershipSave,
    net::{self, Session, Signal},
    rendering::journey::{Destination, Journey},
};

#[derive(Default)]
pub(super) struct Online {
    pub session: Option<Session>,
    /// The player's own universe, waiting while they visit another.
    home: Option<PathBuf>,
    visit: Option<Box<MothershipSave>>,
    note: String,
    rehearsed: bool,
    report: Option<Instant>,
}

impl Online {
    /// The world runs even behind menus and panels.
    pub fn live(&self, game: &Game) -> bool {
        self.session.is_some() && game.party.on
    }

    pub fn arrived(&self, planet: u64) -> bool {
        self.session.as_ref().map_or(true, |s| s.ready(planet))
    }

    pub fn open(&mut self, game: &mut Game, chunks: &mut ChunkStreamer, save_dir: Option<&std::path::Path>, nearby: bool) {
        let Some(dir) = save_dir else {
            self.note = "Este mundo não está sendo salvo, então não dá para abri-lo.".into();
            return;
        };
        match Session::host(game, chunks, dir) {
            Ok(session) => (self.session, self.note) = (Some(session), String::new()),
            Err(e) => self.note = format!("Não foi possível abrir o mundo: {e}"),
        }
        if nearby {
            self.show_nearby(game, true);
        }
    }

    /// Lets the local network (the house, Radmin VPN) see this world, or not.
    pub fn show_nearby(&mut self, game: &Game, on: bool) {
        let Some(session) = self.session.as_mut() else { return };
        self.note = match session.show_nearby(on, &game.navigation.system_name(), &game.player_name) {
            Ok(()) => String::new(),
            Err(e) => format!("O mundo está aberto, mas não aparece na rede local: {e}. Use o convite."),
        };
    }

    fn identity(&mut self, root: Option<&std::path::Path>) -> Option<[u8; 32]> {
        match net::identity(root.unwrap_or(std::path::Path::new("."))) {
            Ok(key) => Some(key),
            Err(e) => {
                self.note = format!("Sua identidade (identidade.ron) não abriu: {e}");
                None
            }
        }
    }

    pub fn join_near(&mut self, game: &Game, world: &net::lan::Found, root: Option<&std::path::Path>) {
        if let Some(key) = self.identity(root) {
            (self.session, self.note) = (Some(Session::join_near(key, world, &game.player_name)), String::new());
        }
    }

    pub fn join(&mut self, game: &Game, code: &str, root: Option<&std::path::Path>) {
        let Some(key) = self.identity(root) else { return };
        match Session::join(key, code, &game.player_name) {
            Ok(session) => (self.session, self.note) = (Some(session), String::new()),
            Err(why) => self.note = why,
        }
    }

    /// Diagnostic: AETHER_NET=host|join with the invite passed in the file
    /// AETHER_NET_INVITE, so two copies on one machine find each other.
    fn rehearse(&mut self, game: &mut Game, chunks: &mut ChunkStreamer, viewport: &mut Viewport, save_dir: Option<&std::path::Path>, app_state: AppState) {
        let (Ok(role), Ok(file)) = (std::env::var("AETHER_NET"), std::env::var("AETHER_NET_INVITE")) else { return };
        if app_state != AppState::Playing {
            return;
        }
        match (role.as_str(), &self.session) {
            ("host", None) => self.open(game, chunks, save_dir, std::env::var_os("AETHER_NET_NEAR").is_some()),
            ("host", Some(session)) => {
                let view = session.view(game);
                if view.online && !std::path::Path::new(&file).exists() {
                    let _ = std::fs::write(&file, view.code);
                    eprintln!("[NET QA] convite pronto");
                }
            }
            // The way of Radmin VPN: no invite, only who answers nearby.
            ("join", None) if self.note.is_empty() && std::env::var_os("AETHER_NET_NEAR").is_some() => {
                let search = viewport.menu_ui.search.get_or_insert_with(|| net::lan::Search::start().ok()).as_ref();
                if let Some(world) = search.and_then(|s| s.worlds().into_iter().next()) {
                    eprintln!("[NET QA] achado na rede: {} de {} em {}", world.world, world.owner, world.at);
                    game.player_name = "Ana".into();
                    self.join_near(game, &world, save_dir);
                }
            }
            ("join", None) if self.note.is_empty() => {
                if let Ok(code) = std::fs::read_to_string(&file) {
                    game.player_name = "Ana".into();
                    self.join(game, &code, save_dir);
                }
            }
            _ => {}
        }
        if self.rehearsed && self.report.map_or(true, |at| at.elapsed().as_secs() >= 5) {
            self.report = Some(Instant::now());
            let far = |t: Option<crate::net::track::Track>| usize::from(t.is_some());
            let kept: usize = game.enemies.items.iter().map(|e| far(e.remote)).chain(game.biosphere.animals.iter().map(|a| far(a.motion.remote))).chain(game.exo.creatures.iter().map(|c| far(c.remote))).sum();
            let all = game.enemies.items.len() + game.biosphere.animals.len() + game.exo.creatures.len();
            let silence: Vec<_> = game.party.peers.iter().map(|p| format!("{} {:.2} s", p.name, p.track.silence)).collect();
            eprintln!("[NET QA] {silence:?} · seres {all}, de outros {kept} · hora {:.0}", game.environment.time_s);
        }
        // Face to face, with a block from each between them.
        let Some(friend) = game.party.peers.first().filter(|p| p.pose.is_some_and(|q| q.mode == 0) && game.mode == Mode::Foot) else { return };
        let (at, up) = (friend.at, friend.at.normalize());
        let (east, north) = crate::game::surface_axes(up);
        game.first_person = true;
        game.pitch = -0.1;
        let guest = role == "join";
        game.yaw = if guest { -std::f64::consts::FRAC_PI_2 } else { std::f64::consts::FRAC_PI_2 };
        if self.rehearsed {
            return;
        }
        self.rehearsed = true;
        if guest {
            let d = (at + east * 6.0).normalize();
            game.astronaut = d * (chunks.ground_below(d, at.length() + 3.0, &game.generator, game.planet.radius_m) + 1.0);
        }
        let d = (game.astronaut + if guest { north * 2.0 - east * 2.0 } else { east * 2.0 - north * 2.0 }).normalize();
        let floor = chunks.ground_below(d, game.astronaut.length() + 3.0, &game.generator, game.planet.radius_m);
        for h in 0..3 {
            let (pos, xyz) = chunks.grid.cell(d * (floor + 0.5 + f64::from(h)));
            let id = if guest { crate::voxel::block::CHEST } else { crate::voxel::block::BOOKSHELF };
            let _ = chunks.edit(pos, xyz, Voxel { id, ..Default::default() });
        }
        viewport.remesh(chunks, game);
        game.party.say.push(format!("oi, aqui é {}", game.player_name));
        eprintln!("[NET QA] frente a frente · {:?}", self.session.as_ref().map(|s| s.view(game).players));
    }

    /// Before the simulation.
    #[allow(clippy::too_many_arguments)]
    pub fn receive(
        &mut self,
        game: &mut Game,
        chunks: &mut ChunkStreamer,
        viewport: &mut Viewport,
        save_dir: &mut Option<PathBuf>,
        journey: &mut Option<Journey>,
        app_state: &mut AppState,
        dt: f64,
    ) {
        if *app_state == AppState::Playing && std::env::var_os("AETHER_NET_NEAR").is_none() {
            viewport.menu_ui.search = None;
        }
        self.rehearse(game, chunks, viewport, save_dir.as_deref(), *app_state);
        if self.rehearsed {
            match std::env::var("AETHER_NET_SCREEN").as_deref() {
                Ok("menu") => {
                    *app_state = AppState::Paused;
                    viewport.menu_ui.open_multiplayer();
                }
                Ok("minimized") => viewport.window.set_minimized(true),
                _ => {}
            }
        }
        let Some(session) = self.session.as_mut() else { return };
        for signal in session.receive(game, chunks, dt) {
            match signal {
                Signal::Remesh => viewport.remesh(chunks, game),
                Signal::Enter(save) => {
                    crate::session_save::save(game, save_dir.as_deref(), true);
                    self.home = save_dir.take();
                    self.visit = Some(save);
                    *journey = Some(Journey::new(Destination::Visit));
                    *app_state = AppState::Loading;
                }
                Signal::Ended(why) => {
                    eprintln!("[REDE] {why}");
                    let visiting = self.leave(game, chunks, viewport, save_dir);
                    if visiting {
                        *journey = None;
                        *app_state = AppState::MainMenu;
                        viewport.menu_ui.open_multiplayer();
                    } else {
                        game.chat.print(why.clone());
                    }
                    self.note = why;
                    return;
                }
            }
        }
    }

    /// Builds the host's world, as its save describes it.
    pub fn enter(&mut self, game: &mut Game, chunks: &mut ChunkStreamer, viewport: &mut Viewport) {
        let (Some(save), Some(session)) = (self.visit.take(), self.session.as_mut()) else { return };
        let store = std::sync::Arc::new(crate::voxel::storage::DeltaStore::in_memory());
        let (mut fresh, new_chunks) = restore(&save, game.navigation.galaxy_seed(), Some(store));
        crate::preferences::Preferences::capture(game, false).apply(&mut fresh);
        *game = fresh;
        *chunks = new_chunks;
        session.entered(game, chunks);
        viewport.remesh(chunks, game);
        game.chat.print("Você entrou no mundo de um amigo. T conversa, Tab mostra quem está aqui.");
    }

    /// Closes the session, if any. True when the player was in a friend's
    /// world and is now back in their own.
    pub fn leave(&mut self, game: &mut Game, chunks: &mut ChunkStreamer, viewport: &mut Viewport, save_dir: &mut Option<PathBuf>) -> bool {
        let Some(session) = self.session.take() else { return false };
        let hosting = session.is_host();
        session.leave(game, chunks);
        self.visit = None;
        if hosting {
            crate::session_save::save(game, save_dir.as_deref(), true);
            return false;
        }
        let Some(home) = self.home.take() else { return false };
        // Without its save the own universe stays untouched on disk: nothing
        // may be written over it.
        if resume_world_from_save(game, chunks, viewport, Some(&home), game.navigation.galaxy_seed()) {
            *save_dir = Some(home);
        } else {
            viewport.menu_ui.library_message = "Seu universo não abriu; escolha-o em Universos salvos.".into();
        }
        true
    }

    /// Program closing: no need to rebuild the own world.
    pub fn quit(&mut self, game: &mut Game, chunks: &mut ChunkStreamer) {
        if let Some(session) = self.session.take() {
            session.leave(game, chunks);
        }
    }

    pub fn view(&self, game: &Game) -> net::View {
        let mut view = self.session.as_ref().map(|s| s.view(game)).unwrap_or_default();
        if !self.note.is_empty() {
            view.status.clone_from(&self.note);
        }
        view.active = self.session.is_some();
        view
    }
}
