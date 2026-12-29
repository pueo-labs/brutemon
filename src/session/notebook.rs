//! Cosmetic progress from the library snapshot. No account, writable ledger,
//! or assumption that a party seen in a save was caught by this application.

use crate::{
    game::{Dvs, Game},
    session::library::{self, Library, RevisionView},
};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Achievement {
    pub id: &'static str,
    pub name: &'static str,
    pub detail: &'static str,
    pub earned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Notebook {
    pub schema_version: u32,
    pub level: i32,
    pub title: &'static str,
    pub xp: i32,
    pub entries: Vec<Achievement>,
}

impl Default for Notebook {
    fn default() -> Self {
        Facts::default().notebook()
    }
}

#[derive(Default)]
struct Facts {
    games: BTreeSet<&'static str>,
    gen1: bool,
    gen2: bool,
    gen3: bool,
    changed_save: bool,
    highest: u8,
    full: bool,
    diverse: bool,
    veterans: bool,
    shiny: bool,
    perfect: bool,
    karp: bool,
    pikachu: bool,
    eevee: bool,
    trio: bool,
}

impl Facts {
    // Species IDs through 151 agree across all three generations. Higher
    // IDs are used only to test diversity within ONE party in ONE save.
    fn party(&mut self, game: Game, save: &RevisionView) {
        let mut species = [0u16; 6];
        let mut count = 0;
        let mut distinct = true;
        let mut lowest = 100;
        let mut visit = |id, level, shiny, perfect| {
            if id == 0 || !(1..=100).contains(&level) || count == 6 {
                return;
            }
            distinct &= !species[..count].contains(&id);
            species[count] = id;
            count += 1;
            lowest = lowest.min(level);
            self.highest = self.highest.max(level);
            self.shiny |= shiny;
            self.perfect |= perfect;
            self.karp |= id == 129 && level >= 20;
            self.pikachu |= id == 25;
            self.eevee |= id == 133;
        };
        if game.gen3() {
            for member in save.gen3_party.iter().flatten().filter(|m| !m.egg) {
                visit(
                    member.species_index,
                    member.level,
                    member.shiny,
                    member.ivs.values() == [31; 6],
                );
            }
        } else {
            for member in &save.party {
                visit(
                    u16::from(member.dex),
                    member.level,
                    game == Game::Crystal && member.shiny == Some(true),
                    member.dvs == Dvs::from_packed([0xff; 2]),
                );
            }
        }
        self.full |= count == 6;
        self.diverse |= count == 6 && distinct;
        self.veterans |= count == 6 && lowest >= 50;
        self.trio |= [1, 4, 7].iter().all(|id| species.contains(id));
    }

    fn notebook(self) -> Notebook {
        let entries = vec![
            (
                "published",
                "First edition",
                "One published save.",
                !self.games.is_empty(),
            ),
            (
                "changed_save",
                "Plot twist",
                "Two different saves in one session.",
                self.changed_save,
            ),
            (
                "level_25",
                "Quarter century",
                "A party member at level 25 or higher.",
                self.highest >= 25,
            ),
            (
                "full_party",
                "Full house",
                "Six party members, excluding eggs.",
                self.full,
            ),
            (
                "six_species",
                "Variety show",
                "Six different species in one party.",
                self.diverse,
            ),
            (
                "pikachu",
                "High voltage",
                "Pikachu in the party.",
                self.pikachu,
            ),
            ("eevee", "Open options", "Eevee in the party.", self.eevee),
            (
                "magikarp_20",
                "Still splashing",
                "Magikarp at level 20 or higher.",
                self.karp,
            ),
            (
                "level_50",
                "Halfway there",
                "A party member at level 50 or higher.",
                self.highest >= 50,
            ),
            (
                "veteran_party",
                "All aboard",
                "All six party members at level 50 or higher.",
                self.veterans,
            ),
            (
                "kanto_starters",
                "Triple threat",
                "Bulbasaur, Charmander and Squirtle together.",
                self.trio,
            ),
            ("shiny", "Double take", "A shiny in the party.", self.shiny),
            (
                "max_stats",
                "Max rolls",
                "One member with all DVs or all IVs at maximum.",
                self.perfect,
            ),
            (
                "level_100",
                "The ceiling",
                "A level 100 party member.",
                self.highest == 100,
            ),
            (
                "two_games",
                "Frequent traveler",
                "Published saves in two different games.",
                self.games.len() >= 2,
            ),
            (
                "three_generations",
                "Time traveler",
                "Published saves in all three generations.",
                self.gen1 && self.gen2 && self.gen3,
            ),
        ]
        .into_iter()
        .map(|(id, name, detail, earned)| Achievement {
            id,
            name,
            detail,
            earned,
        })
        .collect::<Vec<_>>();
        let earned = entries.iter().filter(|entry| entry.earned).count();
        let titles = [
            "Rookie",
            "Route scout",
            "Run analyst",
            "League coach",
            "Archive keeper",
        ];
        let rank = (earned / 4).min(titles.len() - 1);
        Notebook {
            schema_version: 1,
            level: rank as i32 + 1,
            title: titles[rank],
            xp: earned as i32 * 25,
            entries,
        }
    }
}

/// The library has already checked the ROM identity, receipts and digests.
/// Never infer accomplishments from the imported source, or use a revision
/// with uncertain contents. Each milestone counts once, even in many copies.
pub fn collect(library: &Library) -> Notebook {
    if library.schema_version != library::SCHEMA_VERSION {
        return Notebook::default();
    }
    let mut facts = Facts::default();
    for session in &library.sessions {
        let Some(game) = session.game_id.as_deref().and_then(Game::from_id) else {
            continue;
        };
        if session.problem.is_some() || !session.recovery.is_empty() {
            continue;
        }
        let mut first = None;
        for save in &session.revisions {
            let Some(hash) = save.save_sha256.as_deref() else {
                continue;
            };
            if save.sequence == 0 || save.problem.is_some() || save.damaged_slot {
                continue;
            }
            facts.changed_save |= *first.get_or_insert(hash) != hash;
            facts.games.insert(game.id());
            facts.gen1 |= game.gen1();
            facts.gen2 |= game == Game::Crystal;
            facts.gen3 |= game.gen3();
            facts.party(game, save);
        }
    }
    facts.notebook()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::{
            collection::{Held, Place},
            gen3::{Gen3Member, Ivs},
        },
        session::{Skipped, library::SessionView},
    };

    fn revision(sequence: u64, species: &[u8]) -> RevisionView {
        RevisionView {
            sequence,
            written_unix: None,
            save_sha256: Some(crate::game::sha256(species)),
            player: None,
            location: None,
            party: species
                .iter()
                .map(|&dex| Held {
                    dex,
                    species: String::new(),
                    level: 50,
                    dvs: Dvs::from_packed([0; 2]),
                    shiny: None,
                    place: Place::Party,
                })
                .collect(),
            gen3_party: None,
            damaged_slot: false,
            problem: None,
        }
    }

    fn session(game: Game, revisions: Vec<RevisionView>) -> SessionView {
        SessionView {
            directory: "private-folder".into(),
            session_id: Some("private-session".into()),
            game_id: Some(game.id().into()),
            game: Some(game.name().into()),
            capabilities: Vec::new(),
            parent_session_id: None,
            problem: None,
            unfinished: 0,
            created_unix: None,
            imported: None,
            recovery: Vec::new(),
            revisions,
            dex: None,
        }
    }

    fn book(sessions: Vec<SessionView>) -> Notebook {
        collect(&Library {
            schema_version: library::SCHEMA_VERSION,
            root: "private-root".into(),
            sessions,
        })
    }

    fn earned(notebook: &Notebook, id: &str) -> bool {
        notebook.entries.iter().find(|e| e.id == id).unwrap().earned
    }

    #[test]
    fn no_credit_for_imports_unknown_builds_or_uncertain_saves() {
        let valid = revision(1, &[25]);
        let mut source = session(Game::Crystal, Vec::new());
        source.imported = Some(revision(0, &[133]));
        let mut damaged = valid.clone();
        damaged.damaged_slot = true;
        let mut missing = valid.clone();
        missing.save_sha256 = None;
        let mut bad = valid.clone();
        bad.problem = Some("invalid".into());
        let mut unknown = session(Game::Crystal, vec![valid]);
        let mut recovery = unknown.clone();
        let mut broken = unknown.clone();
        broken.problem = Some("broken".into());
        recovery.recovery.push(Skipped {
            entry: "unfinished".into(),
            reason: "pending".into(),
        });
        unknown.game_id = Some("unidentified".into());
        let invalid = session(Game::Emerald, vec![revision(0, &[]), damaged, missing, bad]);
        let empty = book(vec![source, broken, recovery, unknown, invalid]);
        assert_eq!(empty, Notebook::default());
        assert_eq!((empty.level, empty.xp), (1, 0));
    }

    #[test]
    fn no_merging_parties_even_across_revisions_and_no_rewards_for_copies() {
        let first = session(
            Game::Yellow,
            vec![revision(1, &[1, 4, 25]), revision(2, &[1, 4, 25])],
        );
        let second = session(Game::Yellow, vec![revision(1, &[7, 129, 133])]);
        let split = book(vec![first.clone(), second.clone()]);
        for id in [
            "changed_save",
            "kanto_starters",
            "six_species",
            "full_party",
            "two_games",
        ] {
            assert!(!earned(&split, id));
        }
        assert_eq!(split, book(vec![second.clone(), first.clone(), second]));
        let mut combined = first;
        combined.revisions.push(revision(3, &[7, 129, 133]));
        let same = book(vec![combined]);
        assert!(earned(&same, "changed_save"));
        assert!(!earned(&same, "kanto_starters"));
        assert!(!earned(&same, "full_party"));
    }

    #[test]
    fn level_and_generation_boundaries_and_no_private_identifiers() {
        let mut yellow = revision(1, &[25]);
        yellow.party[0].level = 50;
        let first = session(Game::Yellow, vec![yellow]);
        let start = book(vec![first.clone()]);
        assert_eq!(
            (start.xp, start.level, start.title),
            (100, 2, "Route scout")
        );
        let mut crystal = revision(1, &[155]);
        crystal.party[0].dvs = Dvs::from_packed([0xff; 2]);
        let second = session(
            Game::Crystal,
            vec![crystal, revision(2, &[1, 4, 7, 25, 129, 133])],
        );
        let mut emerald = revision(1, &[]);
        emerald.gen3_party = Some(vec![Gen3Member {
            species_index: 277,
            level: 100,
            hp: 1,
            max_hp: 1,
            personality: 0,
            nature: "Hardy".into(),
            ivs: Ivs::from_packed(0),
            shiny: true,
            egg: true,
        }]);
        let mut third = session(Game::Emerald, vec![emerald]);
        let egg = book(vec![first.clone(), second.clone(), third.clone()]);
        assert!(!earned(&egg, "shiny"));
        assert!(!earned(&egg, "level_100"));
        third.revisions[0].gen3_party.as_mut().unwrap()[0].egg = false;
        let full = book(vec![first, second, third]);
        let ids: BTreeSet<_> = full.entries.iter().map(|entry| entry.id).collect();
        assert_eq!(ids.len(), 16);
        assert_eq!(
            (full.xp, full.level, full.title),
            (400, 5, "Archive keeper")
        );
        let json = serde_json::to_string(&full).unwrap();
        assert!(!json.contains("private-"));
    }
}
