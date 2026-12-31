//! Identification for read-only support queries. Never construct an adapter here.
use super::*;

#[derive(Clone, Copy, Serialize)]
pub(super) struct Target {
    pub id: &'static str,
    #[serde(skip)]
    digest: &'static str,
    pub next_check: &'static str,
}

const JOHTO: &str = "Verify save recovery and clock rollover independently of Crystal.";
const KANTO: &str = "Verify flash recovery and party reads independently of LeafGreen 1.0.";
const HOENN: &str = "Verify flash recovery and clock continuity independently of Emerald.";

// Revision references in docs/coverage-plan.md. The catalog is deliberately
// separate from Game::ALL and all session and worker selection paths.
pub(super) const TARGETS: [Target; 6] = [
    Target {
        id: "gold-en",
        digest: "fb0016d27b1e5374e1ec9fcad60e6628d8646103b5313ca683417f52b97e7e4e",
        next_check: JOHTO,
    },
    Target {
        id: "silver-en",
        digest: "72b190859a59623cbef6c49d601f8de52c1d2331b4f08a8d2acc17274fc19a8c",
        next_check: JOHTO,
    },
    Target {
        id: "firered-en-1.1",
        digest: "729041b940afe031302d630fdbe57c0c145f3f7b6d9b8eca5e98678d0ca4d059",
        next_check: KANTO,
    },
    Target {
        id: "leafgreen-en-1.1",
        digest: "2f978f635b9593f6ca26ec42481c53a6b39f6cddd894ad5c062c1419fac58825",
        next_check: KANTO,
    },
    Target {
        id: "ruby-en-1.2",
        digest: "0fdd36e92b75bed65d09df4635ab0b707b288c2bf1dc4c6e7a4a4f0eebe9d64c",
        next_check: HOENN,
    },
    Target {
        id: "sapphire-en-1.2",
        digest: "02ca41513580a8b780989dee428df747b52a0b1a55bec617886b4059eb1152fb",
        next_check: HOENN,
    },
];

pub(super) fn by_id(id: &str) -> Option<Target> {
    TARGETS.into_iter().find(|t| t.id == id)
}

pub(super) fn by_rom(bytes: &[u8]) -> Option<Target> {
    let digest = game::sha256(bytes);
    TARGETS.into_iter().find(|t| t.digest == digest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_cannot_open_sessions_or_shadow_an_adapter() {
        for (i, t) in TARGETS.iter().enumerate() {
            assert!(Game::from_id(t.id).is_none());
            assert!(Game::ALL.iter().all(|g| g.rom_sha256() != t.digest));
            assert_eq!(t.digest.len(), 64);
            assert!(t.digest.bytes().all(|c| c.is_ascii_hexdigit()));
            assert!(
                TARGETS[..i]
                    .iter()
                    .all(|other| other.id != t.id && other.digest != t.digest)
            );
        }
    }
}
