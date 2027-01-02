#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod acoustics;
mod production;
mod agent;
mod app;
mod audio;
mod builder;
mod biomatter;
mod campaign;
mod chat;
mod codices;
mod core;
mod crafting;
mod crafts;
mod archaeology;
mod arsenal;
mod comfort;
mod compendium;
mod orchard;
mod cuisine;
mod depot;
mod automata;
mod ecomemory;
mod equipment;
mod expedition;
mod expedition_kit;
mod fabrication;
mod graphics;
mod handling;
mod game;
mod genetics;
mod inventory;
mod items;
mod lineage;
mod plague;
mod reserve;
mod fieldlab;
mod restoration;
mod scouting;
mod sensors;
mod mothership_store;
mod navigation;
mod net;
mod preferences;
mod progression;
mod recipe_chain;
mod relativity;
mod rendering;
mod session_save;
mod simulation;
mod craft;
mod ship_modules;
mod shipyard;
mod spawn;
mod fieldwork;
mod memorial;
mod strata;
mod ssto;
mod stations;
mod tools;
mod travel;
mod universe;
mod universe_library;
mod vesper;
mod vivarium;
mod voxel;

fn main() -> std::io::Result<()> {
    let ended = app::run();
    if let Err(e) = &ended {
        app::boot::tell_why(&e.to_string());
    }
    ended
}
