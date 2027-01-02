//! Ruin garrisons, loot/relic chests, bookshelves and beds.
//! Split out of game.rs; behaviour unchanged.
use super::*;

impl Game {
    /// Awakens autonomous Égide war robots when the astronaut approaches a
    /// bunker, bio-lab, ruined city, command vault or relay tower.
    pub(super) fn check_ruin_garrison(&mut self, stream: &ChunkStreamer) {
        use crate::{
            simulation::enemies::{EnemyKind, MAX_ENEMIES},
            universe::ruins::Kind,
        };
        if self.inventory.creative || self.enemies.items.len() >= MAX_ENEMIES {
            return;
        }
        // Visual QA captures frame the scenery, not an ambush.
        if std::env::var_os("AETHER_VISUAL_CLEAR").is_some() {
            return;
        }
        self.meet_town();
        self.meet_metropolis();
        // Égide automatons are machines, not wildlife: ambient hostiles are
        // gated by a living biosphere, but ruin garrisons stay on every world.
        // Ancient Temples to Baal-Hadad also house active Égide repeater guardians!
        if let Some((w_site, crate::universe::wonders::WonderKind::BaalTemple, w_key)) =
            crate::universe::wonders::nearest_info(
                &self.generator,
                self.planet.radius_m,
                self.astronaut,
                1,
            )
        {
            if w_site.distance(self.astronaut) <= 42.0
                && self.awakened_ruins.insert(w_key ^ 0x4241_414c)
            {
                let up = w_site.normalize();
                let side = up.cross(DVec3::Z).try_normalize().unwrap_or(DVec3::X);
                for (i, robot) in [
                    EnemyKind::BastionTurret,
                    EnemyKind::EnforcerMech,
                    EnemyKind::Guardian,
                ]
                .into_iter()
                .enumerate()
                {
                    if self.enemies.items.len() >= MAX_ENEMIES {
                        break;
                    }
                    let d = (w_site + side * ((i as f64 - 1.0) * 6.5)).normalize();
                    let g = stream.ground_below(
                        d,
                        w_site.length() + 14.0,
                        &self.generator,
                        self.planet.radius_m,
                    );
                    self.enemies.spawn(robot, d * g);
                }
                self.vesper.announce(
                    "baal_garrison",
                    crate::vesper::Mood::Warn,
                    "Templo Neo-Cananeu de Baal-Hadad detectado — repetidores da Malha Égide despertaram seus guardiões!",
                );
                return;
            }
        }
        let Some((site, kind, site_key)) = crate::universe::ruins::nearest_info(
            &self.generator,
            self.planet.radius_m,
            self.astronaut,
            1,
        ) else {
            return;
        };
        // Its machines answer to the player now.
        if self.progress.memory.works.iter().any(|w| w.planet == self.planet.seed && w.site == site_key) {
            return;
        }
        if site.distance(self.astronaut) > 44.0 || !self.awakened_ruins.insert(site_key) {
            return;
        }
        // A v9 modular ruin: its size decides the welcome.
        let v9 = crate::universe::ruins_v9::sites_within(&self.generator, self.planet.radius_m, site, 4.0)
            .into_iter()
            .find(|s| s.key == site_key);
        let v9_label = v9.as_ref().map(|s| s.label());
        if v9.as_ref().is_some_and(|s| s.scale == crate::universe::ruins_v9::Scale::Citadel) {
            let up = site.normalize();
            let side = up.cross(DVec3::Z).try_normalize().unwrap_or(DVec3::X);
            for (i, robot) in [EnemyKind::Guardian, EnemyKind::EnforcerMech, EnemyKind::BastionTurret].into_iter().enumerate() {
                if self.enemies.items.len() < MAX_ENEMIES {
                    self.enemies.spawn(robot, site + side * (8.0 + 4.0 * i as f64) + up * 1.0);
                }
            }
        }
        let up = site.normalize();
        let ref_v = if up.z.abs() > 0.95 {
            DVec3::X
        } else {
            DVec3::Z
        };
        let east = ref_v.cross(up).normalize();
        let north = up.cross(east);
        let squad: &[EnemyKind] = match kind {
            Kind::RuinedCity => &[
                EnemyKind::ScoutDrone,
                EnemyKind::ScrapHound,
                EnemyKind::Marksman,
                EnemyKind::Ram,
                EnemyKind::EnforcerMech,
                EnemyKind::SpiderCannon,
            ],
            Kind::Bunker => &[
                EnemyKind::BastionTurret,
                EnemyKind::EnforcerMech,
                EnemyKind::Ram,
                EnemyKind::ScoutDrone,
                EnemyKind::SpiderFlame,
            ],
            Kind::Laboratory => &[
                EnemyKind::Harpy,
                EnemyKind::EnforcerMech,
                EnemyKind::BastionTurret,
                EnemyKind::SpiderCryo,
            ],
            Kind::CommandVault => &[
                EnemyKind::BastionTurret,
                EnemyKind::Marksman,
                EnemyKind::SpiderMissile,
                EnemyKind::Guardian,
            ],
            Kind::RelayTower => &[EnemyKind::Harpy, EnemyKind::Marksman, EnemyKind::BastionTurret],
            Kind::Wreck => &[EnemyKind::ScrapHound, EnemyKind::ScoutDrone],
            Kind::Shelter => &[EnemyKind::ScoutDrone],
        };
        let radius = self.planet.radius_m;
        for (i, &robot) in squad.iter().enumerate() {
            if self.enemies.items.len() >= MAX_ENEMIES {
                break;
            }
            let angle = i as f64 * std::f64::consts::TAU / squad.len().max(1) as f64 + 0.5;
            let dist = if robot == EnemyKind::BastionTurret {
                6.5
            } else {
                9.5
            };
            let candidate = (site + (east * angle.cos() + north * angle.sin()) * dist).normalize();
            let g = stream.ground_below(candidate, site.length() + 14.0, &self.generator, radius);
            self.enemies.spawn(robot, candidate * (g + crate::simulation::enemies::hover_m(robot)));
        }
        self.vesper.announce(
            "ruin_garrison",
            crate::vesper::Mood::Warn,
            format!(
                "{} detectado à frente — unidades autônomas da Malha Égide ativas!",
                v9_label.clone().unwrap_or_else(|| kind.label().to_string())
            ),
        );
    }

    /// v9 natural wonders: remember the nearest one for the compass, and
    /// catalog it the first time the astronaut reaches it.
    pub fn check_landmarks(&mut self) {
        use crate::universe::landmarks_v9 as lm;
        let site = lm::nearest(&self.generator, self.planet.radius_m, self.astronaut, 600.0);
        self.nearby_landmark = site.map(|s| (s.center, s.def));
        let Some(site) = site else { return };
        let reached = site.center.distance(self.astronaut) <= site.radius() + 40.0;
        if !reached || self.progress.wonder_sites.contains(&site.key) {
            return;
        }
        let def = site.def();
        self.progress.wonder_sites.push(site.key);
        let first = !self.progress.wonder_ids.contains(&def.id);
        if first {
            self.progress.wonder_ids.push(def.id);
        }
        self.progress.xp += if first { 40 } else { 10 };
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.vesper.announce(
            "wonder",
            crate::vesper::Mood::Info,
            format!("Maravilha catalogada: {}. {}", def.name, def.text),
        );
        self.chat.print(format!(
            "Maravilha nº {} — {} ({} de {} no catálogo)",
            def.id,
            def.name,
            self.progress.wonder_ids.len(),
            lm::catalog().len()
        ));
    }

    pub fn has_star_core(&self) -> bool {
        self.inventory
            .slots
            .iter()
            .any(|s| s.id == crate::progression::STAR_CORE && s.count > 0)
    }

    /// Fills a generated chest the first time it is opened.
    pub fn open_loot_chest(&mut self, cell: crate::voxel::interaction::Cell) {
        let key = self.station_key(cell);
        if self.stations.map.contains_key(&key) {
            return;
        }
        let has_core = self.has_star_core();
        let stage_before = crate::campaign::current_stage(&self.progress, has_core);
        let station = self.stations.open(key, crate::voxel::block::CHEST);
        let hash = crate::core::seed::spatial_seed(
            self.planet.seed,
            0x4c4f_4f54,
            cell.chunk.x,
            cell.chunk.y,
            cell.chunk.z ^ i64::from(cell.xyz[0]) ^ (i64::from(cell.xyz[1]) << 8),
        );
        for (slot, (id, count)) in crate::universe::ruins::loot(hash).into_iter().enumerate() {
            station.slots[slot] = crate::inventory::Stack { id, count, wear: 0 };
        }
        if hash % 3 == 1 {
            station.slots[7] = crate::inventory::Stack {
                id: crate::codices::book_for_hash(hash >> 11),
                count: 1,
                wear: 0,
            };
        }
        // Every ruin chest holds one brain for the ship's modules.
        station.slots[6] = crate::inventory::Stack { id: crate::expedition_kit::CONTROLLER, count: 1, wear: 0 };
        self.find_map(hash >> 23);
        if self.progress.trials.is_empty() {
            self.vesper.announce("trial_hint", crate::vesper::Mood::Info, "Agachado, clique no baú para uma provação: 6 inimigos e mais prêmio. Com um cristal na mão ela é mais dura.");
        }
        self.progress.flags |= crate::progression::FLAG_RUIN;
        if !self.progress.ruin_planets.contains(&self.planet.seed) {
            self.progress.ruin_planets.push(self.planet.seed);
        }
        if !self.progress.archives.contains(&hash) {
            self.progress.archives.push(hash);
            self.sounds.push(crate::audio::Sfx::Confirm);
            let next = crate::campaign::next_clue(self.navigation.planets(), self.navigation.galaxy_seed(), &self.progress.ruin_planets);
            let trail = match next {
                Some(i) => format!("O eco saiu daqui e aponta para {}. Está no mapa do sistema.", self.navigation.body_label(i)),
                None => "O eco não aponta para nenhum mundo daqui. Ele aponta para fora: veja o mapa da galáxia.".into(),
            };
            self.vesper.announce("echo", crate::vesper::Mood::Info, trail);
        }
        self.progress.xp += 25;
        let stage_after = crate::campaign::current_stage(&self.progress, has_core);
        if stage_after > stage_before {
            let (title, _, directive) = crate::campaign::status(&self.progress, has_core);
            self.vesper.announce(
                "campaign_advance",
                crate::vesper::Mood::Info,
                format!("{title} — {directive}"),
            );
        }
        // Vault security response: guarded chests summon an Égide defender or Colossus.
        if hash % 3 == 0 {
            let up = self.astronaut.normalize();
            let side = up.cross(DVec3::Z).try_normalize().unwrap_or(DVec3::X);
            let defender = if hash % 6 == 0 {
                crate::simulation::enemies::EnemyKind::Guardian
            } else {
                crate::simulation::enemies::EnemyKind::EnforcerMech
            };
            self.enemies
                .spawn(defender, self.astronaut + side * 7.0 - up * 0.5);
        }
    }

    /// Fills a Cathedral Crypt or Baal Sanctum chest (`RELIC_CHEST`) with a
    /// guaranteed Pre-Diluvian Artifact, a Readable Codex and supplies.
    pub fn open_relic_chest(&mut self, cell: crate::voxel::interaction::Cell) {
        let key = self.station_key(cell);
        if self.stations.map.contains_key(&key) {
            return;
        }
        let station = self.stations.open(key, crate::voxel::block::CHEST);
        let hash = crate::core::seed::spatial_seed(
            self.planet.seed,
            0x5245_4c49,
            cell.chunk.x,
            cell.chunk.y,
            cell.chunk.z ^ i64::from(cell.xyz[0]) ^ (i64::from(cell.xyz[1]) << 8),
        );
        let relic = crate::codices::relic_for_hash(hash);
        let book = crate::codices::book_for_hash(hash >> 7);
        station.slots[0] = crate::inventory::Stack {
            id: relic,
            count: 1,
            wear: 0,
        };
        station.slots[1] = crate::inventory::Stack {
            id: book,
            count: 1,
            wear: 0,
        };
        for (i, (id, count)) in crate::universe::ruins::loot(hash >> 3)
            .into_iter()
            .enumerate()
        {
            if i + 2 < station.slots.len() {
                station.slots[i + 2] = crate::inventory::Stack { id, count, wear: 0 };
            }
        }
        self.progress.xp += 50;
        let relic_name =
            crate::items::definition(relic).map_or_else(|| "Relíquia".into(), |d| d.name);
        self.vesper.announce(
            "relic_found",
            crate::vesper::Mood::Info,
            format!("Reliquiário antigo aberto: {relic_name} e um códice legível recuperados!"),
        );
    }

    /// Right-clicking a `BOOKSHELF` recovers a readable codex (on first visit)
    /// and opens the multi-page Book Reader UI.
    pub fn interact_bookshelf(
        &mut self,
        cell: crate::voxel::interaction::Cell,
        block: crate::voxel::block::Voxel,
        chunks: &mut ChunkStreamer,
    ) {
        let hash = crate::core::seed::spatial_seed(
            self.planet.seed,
            0x424f_4f4b,
            cell.chunk.x * 31 + i64::from(cell.xyz[0]),
            cell.chunk.y * 31 + i64::from(cell.xyz[1]),
            cell.chunk.z * 31 + i64::from(cell.xyz[2]),
        );
        let book_id = crate::codices::book_for_hash(hash);
        if block.state_data == crate::universe::ruins::LOOT_CHEST {
            let cleared = crate::voxel::block::Voxel {
                state_data: 0,
                ..block
            };
            let _ = chunks.edit(cell.chunk, cell.xyz, cleared);
            self.collect_block(book_id, self.astronaut);
            self.progress.xp += 15;
        }
        self.open_book = Some((book_id, 0));
        self.sounds.push(crate::audio::Sfx::Click);
    }

    pub fn plant_crop(&mut self, cell: crate::voxel::interaction::Cell) {
        let key = self.station_key(cell);
        self.crops.insert(key, 0.0);
    }

    /// Registers an expedition bunk as the local respawn site and, when covered
    /// by a shelter roof with no nearby hostiles at night, rests until dawn.
    pub fn rest_in_bed(
        &mut self,
        cell: crate::voxel::interaction::Cell,
        chunks: &ChunkStreamer,
    ) -> bool {
        let center = cell.center(chunks.grid);
        let up = center.normalize_or_zero();
        let stand = center + up * (crate::core::player::PLAYER_TORSO_HEIGHT_M + 0.45);
        self.bed_spawn = Some((self.planet.seed, stand.to_array()));
        let roofed = (1..=6).any(|h| {
            let (above, xyz) = chunks.grid.offset(cell.chunk, cell.xyz, [0, 0, h]);
            chunks.chunks.get(&above).is_some_and(|c| {
                c.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize)
                    .is_solid()
            })
        });
        if !roofed {
            self.vesper.announce(
                "bed_roof",
                crate::vesper::Mood::Warn,
                "Ponto de retorno registrado no leito. Cubra o abrigo com um teto para descansar à noite.",
            );
            self.sounds.push(crate::audio::Sfx::Confirm);
            return true;
        }
        if self.enemies.near(self.astronaut) {
            self.vesper.announce(
                "bed_danger",
                crate::vesper::Mood::Warn,
                "Ponto de retorno registrado, mas há criaturas hostis por perto.",
            );
            self.sounds.push(crate::audio::Sfx::Cancel);
            return true;
        }
        if !self.environment.resting_time(0.25) {
            self.vesper.announce(
                "bed_day",
                crate::vesper::Mood::Info,
                if crate::universe::twilight::locked(self.planet.seed) {
                    "Ponto de retorno registrado neste abrigo. O Sol nunca se põe aqui: volte quando ele estiver mais baixo."
                } else {
                    "Ponto de retorno registrado neste abrigo. Volte ao anoitecer para descansar até a alvorada."
                },
            );
            self.sounds.push(crate::audio::Sfx::Confirm);
            return true;
        }
        self.sleep_until_dawn();
        true
    }

    /// Sleeping bag: dawn anywhere, without touching the bed's return point.
    pub fn use_sleeping_bag(&mut self) -> bool {
        if self.enemies.near(self.astronaut) {
            self.vesper.announce("bag_danger", crate::vesper::Mood::Warn, "Há criaturas hostis por perto — impossível dormir aqui.");
            self.sounds.push(crate::audio::Sfx::Cancel);
            return true;
        }
        // Below the dawn the sleep stops at (0.18), so waking never re-arms it.
        if !self.environment.resting_time(0.15) {
            self.vesper.announce("bag_day", crate::vesper::Mood::Info, if crate::universe::twilight::locked(self.planet.seed) {
                "O Sol nunca se põe aqui. Estenda o saco de dormir quando ele estiver mais baixo."
            } else {
                "Ainda é dia. Estenda o saco de dormir ao anoitecer."
            });
            self.sounds.push(crate::audio::Sfx::Cancel);
            return true;
        }
        self.sleep_until_dawn();
        true
    }

    fn sleep_until_dawn(&mut self) {
        let period = self.environment.day_period_s();
        let pos = self.astronaut.to_array();
        let mut advanced = 0.0;
        let step = period / 64.0;
        for _ in 0..64 {
            self.environment.time_s += step;
            advanced += step;
            let awake = if crate::universe::twilight::locked(self.planet.seed) {
                !self.environment.resting_time(0.0)
            } else {
                self.environment.sun_elevation(pos) >= 0.18
            };
            if awake {
                break;
            }
        }
        if advanced < step {
            self.environment.time_s += period * 0.5;
        }
        self.environment.daylight = self.environment.daylight_at(pos);
        self.stamina = 100.0;
        self.sprint_exhausted = false;
        self.health = (self.health + 30.0).min(100.0);
        self.enemies
            .items
            .retain(|e| crate::simulation::enemies::is_robot(e.kind));
        self.progress.flags |= crate::progression::FLAG_REST;
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.vesper.announce(
            "bed_rested",
            crate::vesper::Mood::Info,
            "Repouso concluído até o amanhecer — estamina restaurada e sinais vitais recuperados.",
        );
    }
}
