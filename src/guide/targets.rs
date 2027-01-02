//! Identification for read-only support queries. Never construct an adapter here.
use super::*;

#[derive(Clone, Copy, Serialize)]
pub(super) struct Target {
    pub id: &'static str,
    #[serde(skip)]
    digest: &'static str,
    pub next_check: &'static str,
    pub next_check_ja: &'static str,
    qualification: Qualification,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Identity {
    CatalogOnly,
    ExactRomMatch,
}

#[derive(Clone, Copy, Serialize)]
struct Qualification {
    identity: Identity,
    issue: u16,
    authorizes_input: bool,
    save_access: bool,
    pending: Pending,
}

// Requirements are separate from observations. A byte match changes only
// identity and cannot remove a pending check, including on a sibling build.
#[derive(Clone, Copy, Serialize)]
struct Pending {
    storage: &'static [&'static str],
    observation: &'static [&'static str],
    campaign: &'static [&'static str],
    postgame: &'static [&'static str],
}

const fn planned(issue: u16, pending: Pending) -> Qualification {
    Qualification {
        identity: Identity::CatalogOnly,
        issue,
        authorizes_input: false,
        save_access: false,
        pending,
    }
}

const CAMPAIGN: &[&str] = &[
    "first_badge",
    "alternate_party_resume",
    "midgame",
    "manual_takeover",
    "fresh_start_through_credits",
    "independent_replay",
];

const JOHTO: Qualification = planned(
    320,
    Pending {
        storage: &[
            "blank_boot",
            "save_export_reopen",
            "backup_recovery",
            "rtc_day_rollover",
        ],
        observation: &[
            "party",
            "boxes",
            "bag",
            "map_events",
            "menus",
            "battle",
            "starters",
            "fishing",
            "gifts",
            "breeding",
            "version_exclusives",
        ],
        campaign: CAMPAIGN,
        postgame: &["kanto", "red", "trade_requirements"],
    },
);

const KANTO: Qualification = planned(
    321,
    Pending {
        storage: &[
            "blank_boot",
            "save_export_reopen",
            "flash_slot_recovery",
            "section_checksums",
        ],
        observation: &[
            "party",
            "boxes",
            "map_events",
            "menus",
            "battle",
            "starter_ivs",
            "starter_personality",
            "starter_nature",
            "starter_shiny",
            "version_exclusives",
        ],
        campaign: CAMPAIGN,
        postgame: &["sevii_islands", "trade_requirements"],
    },
);

const HOENN: Qualification = planned(
    322,
    Pending {
        storage: &[
            "blank_boot",
            "save_export_reopen",
            "flash_slot_recovery",
            "section_checksums",
            "rtc_continuity",
        ],
        observation: &[
            "party",
            "boxes",
            "map_events",
            "menus",
            "battle",
            "double_battles",
            "encounters",
            "evolution",
            "nature",
            "shiny",
            "team_events",
            "version_exclusives",
        ],
        campaign: CAMPAIGN,
        postgame: &["battle_tower", "trade_requirements"],
    },
);

// Revision references in docs/coverage-plan.md. The catalog is deliberately
// separate from Game::ALL and all session and worker selection paths.
pub(super) const TARGETS: [Target; 6] = [
    Target {
        id: "gold-en",
        digest: "fb0016d27b1e5374e1ec9fcad60e6628d8646103b5313ca683417f52b97e7e4e",
        next_check: "Verify Gold backup recovery and day rollover on a copy. Keep the original save separate from Crystal.",
        next_check_ja: "金のコピーでバックアップからの復元と日付の切り替わりを確認してください。元のセーブデータをクリスタル版で読み込まないでください。",
        qualification: JOHTO,
    },
    Target {
        id: "silver-en",
        digest: "72b190859a59623cbef6c49d601f8de52c1d2331b4f08a8d2acc17274fc19a8c",
        next_check: "Verify Silver backup recovery and day rollover on a copy. Keep the original save separate from Crystal.",
        next_check_ja: "銀のコピーでバックアップからの復元と日付の切り替わりを確認してください。元のセーブデータをクリスタル版で読み込まないでください。",
        qualification: JOHTO,
    },
    Target {
        id: "firered-en-1.1",
        digest: "729041b940afe031302d630fdbe57c0c145f3f7b6d9b8eca5e98678d0ca4d059",
        next_check: "Verify FireRed 1.1 flash recovery and party data on a copy. Do not use the LeafGreen adapter.",
        next_check_ja: "ファイアレッド 1.1 のコピーでフラッシュメモリの復旧と手持ちを確認してください。リーフグリーン用の処理は使用できません。",
        qualification: KANTO,
    },
    Target {
        id: "leafgreen-en-1.1",
        digest: "2f978f635b9593f6ca26ec42481c53a6b39f6cddd894ad5c062c1419fac58825",
        next_check: "Verify LeafGreen 1.1 flash recovery and party data on a copy. Do not use the 1.0 adapter.",
        next_check_ja: "リーフグリーン 1.1 のコピーでフラッシュメモリの復旧と手持ちを確認してください。1.0 用の処理は使用できません。",
        qualification: KANTO,
    },
    Target {
        id: "ruby-en-1.2",
        digest: "0fdd36e92b75bed65d09df4635ab0b707b288c2bf1dc4c6e7a4a4f0eebe9d64c",
        next_check: "Verify Ruby 1.2 flash recovery and clock continuity on a copy. Do not use the Emerald adapter.",
        next_check_ja: "ルビー 1.2 のコピーでフラッシュメモリの復旧と時計の継続動作を確認してください。エメラルド用の処理は使用できません。",
        qualification: HOENN,
    },
    Target {
        id: "sapphire-en-1.2",
        digest: "02ca41513580a8b780989dee428df747b52a0b1a55bec617886b4059eb1152fb",
        next_check: "Verify Sapphire 1.2 flash recovery and clock continuity on a copy. Do not use the Emerald adapter.",
        next_check_ja: "サファイア 1.2 のコピーでフラッシュメモリの復旧と時計の継続動作を確認してください。エメラルド用の処理は使用できません。",
        qualification: HOENN,
    },
];

pub(super) fn by_id(id: &str) -> Option<Target> {
    TARGETS.into_iter().find(|t| t.id == id)
}

#[cfg(test)]
pub(super) fn by_rom(bytes: &[u8]) -> Option<Target> {
    by_digest(&game::sha256(bytes))
}

pub(super) fn by_digest(digest: &str) -> Option<Target> {
    let mut target = TARGETS.into_iter().find(|t| t.digest == digest)?;
    target.qualification.identity = Identity::ExactRomMatch;
    Some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_cannot_open_sessions_or_shadow_an_adapter() {
        assert!(by_rom(&[]).is_none());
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
