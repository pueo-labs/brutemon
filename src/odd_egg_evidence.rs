//! Offline reference for the international Crystal Odd Egg. No session reads,
//! input, live eligibility decision or executable hints.
use crate::{
    Result,
    game::{
        self, Dvs, Game,
        methods::{self, OddEgg},
    },
};
use serde_json::{Value, json};

const REVISION: &str = "96e5274b540c3b7f82be6622c18b6c419ea81f72";
// Independent readback of the pinned source, in selector order. Six bytes
// per outcome: nominal weight, species, Attack, Defense, Speed and Special.
// A changed adapter needs a new source review before using these citations.
const TABLE_SHA256: &str = "7a7720473811d7ba2606c7dd51efe853304f1e29973c50d032a8dc9f2db29d71";
const PICHU: u8 = 172;

#[derive(Default)]
struct Counts {
    all: u32,
    shiny: u32,
    pichu: u32,
    shiny_pichu: u32,
}

impl Counts {
    fn add(&mut self, egg: &OddEgg, weight: u32) {
        self.all += weight;
        if egg.shiny {
            self.shiny += weight;
        }
        if egg.species == PICHU {
            self.pichu += weight;
            if egg.shiny {
                self.shiny_pichu += weight;
            }
        }
    }

    fn rates(&self) -> Value {
        let ratio = |numerator: u32, denominator: u32| json!({ "numerator": numerator, "denominator": denominator });
        json!({
            "shiny": ratio(self.shiny, self.all),
            "pichu": ratio(self.pichu, self.all),
            "shiny_pichu": ratio(self.shiny_pichu, self.all),
            "shiny_given_pichu": ratio(self.shiny_pichu, self.pichu),
        })
    }
}

fn counts(table: &[OddEgg]) -> Result<(Counts, Counts)> {
    let bytes: Vec<_> = table
        .iter()
        .flat_map(|e| {
            let d = e.dvs;
            [
                e.percent, e.species, d.attack, d.defense, d.speed, d.special,
            ]
        })
        .collect();
    if game::sha256(&bytes) != TABLE_SHA256
        || table.iter().any(|e| {
            let expected = if e.shiny { [0x2a, 0xaa] } else { [0, 0] };
            e.dvs != Dvs::from_packed(expected)
        })
    {
        return Err("Odd Egg evidence does not match the reviewed outcomes".into());
    }
    let mut nominal = Counts::default();
    let mut words = Counts::default();
    for egg in table {
        nominal.add(egg, u32::from(egg.percent));
        // First inclusive threshold covering the unsigned word wins.
        // The first interval includes zero and the last ends at 65535.
        let end = 1 + nominal.all * u32::from(u16::MAX) / 100;
        words.add(egg, end - words.all);
    }
    Ok((nominal, words))
}

/// Report the documented rules for this exact build. The caller supplies
/// the edition, never a source URL, a replacement table or an instruction.
pub fn report(game: Game) -> Result<Value> {
    if game != Game::Crystal {
        return Err("Odd Egg evidence is limited to English Crystal 1.1".into());
    }
    let (nominal, words) = counts(&methods::odd_eggs())?;
    let root = format!("https://github.com/pret/pokecrystal/blob/{REVISION}");
    Ok(json!({
        "schema_version": 1,
        "event": "odd_egg",
        "state": "documented",
        "confidence": "Source and adapter weights agree. Current gift availability is unknown.",
        "game_id": game.id(),
        "rom_sha256": game.rom_sha256(),
        "edition": "Original English Crystal 1.1 (USA, Europe Rev A)",
        "engine": "mGBA 0.11.0 playback scope. No engine used for this report.",
        "source": {
            "origin": "pret/pokecrystal",
            "revision": REVISION,
            "date": "2026-11-26",
            "table_sha256": TABLE_SHA256,
            "weights_and_dvs": format!("{root}/data/events/odd_eggs.asm#L5-L389"),
            "selection": format!("{root}/engine/events/odd_egg.asm#L1-L41"),
            "gift": format!("{root}/maps/DayCare.asm#L8-L53"),
        },
        "requirements": {
            "location": "Route 34 Day Care, facing the Day-Care Man inside",
            "scene": "overworld",
            "party_size": {"min": 1, "max": 5},
            "unclaimed_gift": true,
            "restrictions": "No time or external event gate in the reviewed gift script. The man can be outside for a breeding egg.",
            "gifts_per_save": 1,
        },
        "nominal": nominal.rates(),
        "selector_words": words.rates(),
        "interpretation": "Nominal weights and counts of possible 16-bit selector words. Delay trials need not be uniform or independent. Separate branches cannot combine gifts.",
        "shiny_dvs": Dvs::from_packed([0x2a, 0xaa]),
        "plain_dvs": Dvs::from_packed([0, 0]),
        "impossible": ["perfect_shiny", "perfect_dvs", "held_item"],
        "eligible_now": null,
        "receipt": null,
        "authorizes_input": false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hunt::{self, Method, Target};

    #[test]
    fn nominal_weights_and_selector_words_have_distinct_denominators() {
        let packet = report(Game::Crystal).unwrap();
        for (key, all, shiny, pichu, both) in [
            ("nominal", 100, 14, 9, 1),
            ("selector_words", 65536, 9177, 5899, 656),
        ] {
            let ratio = |n: u32, d: u32| json!({"numerator":n, "denominator":d});
            assert_eq!(packet[key]["shiny"], ratio(shiny, all));
            assert_eq!(packet[key]["pichu"], ratio(pichu, all));
            assert_eq!(packet[key]["shiny_pichu"], ratio(both, all));
            assert_eq!(packet[key]["shiny_given_pichu"], ratio(both, pichu));
        }
    }

    #[test]
    fn a_different_edition_or_stale_table_cannot_reuse_the_evidence() {
        for game in Game::ALL {
            assert_eq!(report(game).is_ok(), game == Game::Crystal);
        }
        let mut table = methods::odd_eggs();
        table.swap(0, 1);
        assert!(counts(&table).is_err());
        table.swap(0, 1);
        table[0].shiny = true;
        assert!(counts(&table).is_err());
    }

    #[test]
    fn reference_is_neither_an_action_nor_a_receipt() {
        let packet = report(Game::Crystal).unwrap();
        assert_eq!(packet["game_id"], "crystal-en-1.1");
        assert_eq!(packet["state"], "documented");
        assert_eq!(packet["authorizes_input"], false);
        assert_eq!(packet["requirements"]["gifts_per_save"], 1);
        for field in ["eligible_now", "receipt"] {
            assert_eq!(packet.get(field), Some(&Value::Null));
        }
        for key in ["weights_and_dvs", "selection", "gift"] {
            assert!(packet["source"][key].as_str().unwrap().contains(REVISION));
        }
        for target in [
            Target::PerfectDvs,
            Target::PerfectShiny,
            Target::HeldItem(1),
        ] {
            assert!(hunt::admit_target(Method::OddEgg, target).is_err());
        }
    }
}
