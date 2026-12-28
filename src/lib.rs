#![forbid(unsafe_code)]

#[macro_use]
mod say;

pub mod battle_search;
pub mod campaign;
pub mod care;
pub mod cart;
pub mod catch;
pub mod charts;
mod clair;
pub mod client;
pub mod control;
pub mod crystal_habitats;
pub mod crystal_shops;
pub mod ecruteak;
pub mod egg;
pub mod episode;
pub mod errand;
pub mod eval;
pub mod fanout;
pub mod flash;
pub mod game;
pub mod goldenrod;
pub mod grind;
mod gym_rocks;
pub mod handoff;
pub mod hunt;
mod ice_boulders;
mod ice_path;
pub mod journey;
pub mod ledger;
pub mod local_model;
pub mod mahogany;
pub mod observation;
pub mod olivine;
pub mod preparation;
pub mod printable;
pub mod probe;
pub mod prompt;
pub mod proof;
pub mod protocol;
pub mod puzzle;
mod radio;
pub mod reach;
pub mod replay;
pub mod road;
pub mod rod;
pub mod routine;
pub mod run_proof;
pub mod runner;
pub mod search;
pub mod session;
pub mod shiny_hold;
pub mod skill;
pub mod stats;
pub mod story;
pub mod stuck;
pub mod takeover;
#[cfg(test)]
mod testkit;
pub mod tree;
pub mod walk;
pub mod wall;
pub mod wild;
pub mod world;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
