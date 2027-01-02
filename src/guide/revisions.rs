//! Cartridge identity references only. Never pass a comparison row to an
//! adapter as a substitute for the exact game. See docs/editions.md.
use super::Serialize;

const SOURCE: &str = "https://github.com/Gekkio/gb-hardware-db/blob/4932422e2348a0eb4799f0b05c1631844da649de/config/games.json";

#[derive(Clone, Copy, Serialize)]
pub(super) struct Reference {
    pub id: &'static str,
    pub game_language: &'static str,
    platform: &'static str,
    pub market: &'static str,
    source: &'static str,
    pub source_key: &'static str,
    trust: &'static str,
    identity: &'static str,
    authorizes_input: bool,
    save_access: bool,
    #[serde(skip)]
    group: &'static str,
    #[serde(skip)]
    digest: Option<&'static str>,
}

// Basic CC0 config facts. Omit hashes unless upstream rom_verified is true.
// The group is a presentation key only. All metadata is static, never read
// from a cartridge header, filename or requested interface language.
macro_rules! revisions {
    ($(
        $id:literal, $group:literal, $key:literal, $platform:literal,
        $lang:literal, $market:literal => $digest:expr;
    )*) => {
        &[$(Reference {
            id: $id,
            group: $group,
            source_key: $key,
            platform: $platform,
            game_language: $lang,
            market: $market,
            source: SOURCE,
            digest: $digest,
            trust: if Option::<&str>::is_some(&$digest) {
                "upstream_verified_sha256"
            } else {
                "unverified_reference"
            },
            identity: "catalog_only",
            authorizes_input: false,
            save_access: false,
        }),*]
    }
}

const ROWS: &[Reference] = revisions! {
    "red-ja-1.0", "red-ja", "DMG-APAJ-0", "GB", "ja", "Japan" => Some("392ce450d708c8d127aaed7afc20001a48625bd83a5fa5325be82f5c0972ccfa");
    "red-ja-1.1", "red-ja", "DMG-APAJ-1", "GB", "ja", "Japan" => Some("751abb1fb2b2d6b91dc631fa10ed36bd07f682cb5c3febe6c8f0e3dabc1fae1c");
    "green-ja-1.0", "green-ja", "DMG-APBJ-0", "GB", "ja", "Japan" => None;
    "green-ja-1.1", "green-ja", "DMG-APBJ-1", "GB", "ja", "Japan" => Some("3f0dc460ca8d06be1c9ac96307c939c0ea7baa366b40c2f1f4ad63242b6c4816");
    "blue-ja-1.0", "blue-ja", "DMG-APEJ-0", "GB", "ja", "Japan" => Some("71a70e5f77c109177d21c998310ffe01a68e8cd2f41e72e7129093b890c7d3d1");
    "yellow-ja-1.0", "yellow-ja", "DMG-APSJ-0", "GB", "ja", "Japan" => Some("09a083624c4f84ccae99165d4091e7c5403aaf9ae44329a9349b4d59b4095436");
    "yellow-ja-1.1", "yellow-ja", "DMG-APSJ-1", "GB", "ja", "Japan" => None;
    "yellow-ja-1.2", "yellow-ja", "DMG-APSJ-2", "GB", "ja", "Japan" => Some("2c67561f6b2de4ca3a1150f04dc736aead4bf7b5a98ce38196cef899a91be2fd");
    "yellow-ja-1.3", "yellow-ja", "DMG-APSJ-3", "GB", "ja", "Japan" => Some("1349408f328f633b33e059e654edabd19810530df9c883eda03a85d5bb10161a");
    "gold-ja-1.0", "gold-ja", "DMG-AAUJ-0", "GBC", "ja", "Japan" => Some("7cfeceae00737a1f0713c9ab0b3a9e6eb8d05ff6002eb81308072a6f85e385e7");
    "gold-ja-1.1", "gold-ja", "DMG-AAUJ-1", "GBC", "ja", "Japan" => Some("27a07a1d3faf9c6a0b1b60d5e88ee3a4159a751a47b4c46ab09f1202d52bac3e");
    "silver-ja-1.0", "silver-ja", "DMG-AAXJ-0", "GBC", "ja", "Japan" => None;
    "silver-ja-1.1", "silver-ja", "DMG-AAXJ-1", "GBC", "ja", "Japan" => Some("99e5267fbf5a7748d4f3b75ba1990cb5d91348339468607a04bfbc6081c62d71");
    "crystal-ja-1.0", "crystal-ja", "CGB-BXTJ-0", "GBC", "ja", "Japan" => Some("136ada06cb68656b7de475fa4b278d37dbeff8f5257e7dfdf7f4a4aec19a90f3");
    "ruby-ja-1.0", "ruby-ja", "AGB-AXVJ-0", "GBA", "ja", "Japan" => Some("e911caa1ffbf8704cd45bbe064ade40e24efa50dfdce82adf4b2899b5f733852");
    "ruby-ja-1.1", "ruby-ja", "AGB-AXVJ-1", "GBA", "ja", "Japan" => None;
    "sapphire-ja-1.0", "sapphire-ja", "AGB-AXPJ-0", "GBA", "ja", "Japan" => Some("6a5ff7656531ab41d1ea9cd8f2d045ab6228405b43f3ee09ea3ff5077c0f60c9");
    "sapphire-ja-1.1", "sapphire-ja", "AGB-AXPJ-1", "GBA", "ja", "Japan" => Some("1d0d335740875c52cec8bf185dba6a38887f5c66f6fbef1ba2919008dab75baf");
    "emerald-ja-1.0", "emerald-ja", "AGB-BPEJ-0", "GBA", "ja", "Japan" => Some("33f5610b9186b4add09fef68895deb00f552b997b3d133b5a961e5123506343c");
    "firered-ja-1.0", "firered-ja", "AGB-BPRJ-0", "GBA", "ja", "Japan" => Some("1e4af44b0c75cc8649bfb8649dc4ae5850bf5358bd6b9cd0bf779c99f9db1486");
    "firered-ja-1.1", "firered-ja", "AGB-BPRJ-1", "GBA", "ja", "Japan" => None;
    "leafgreen-ja-1.0", "leafgreen-ja", "AGB-BPGJ-0", "GBA", "ja", "Japan" => Some("2957b392dc09fc8df45a660af5493368d7bd378d299862f4cc115998e9da0bf2");
    "leafgreen-ja-1.1", "leafgreen-ja", "AGB-BPGJ-1", "GBA", "ja", "Japan" => None;
    "crystal-en-1.0", "crystal-en-1.1", "CGB-BYTE-0", "GBC", "en", "USA" => Some("d6702e353dcbe2d2c69183046c878ef13a0dae4006e8cdff521cca83dd1582fe");
    "crystal-en-au-1.0", "crystal-en-1.1", "CGB-BYTU-0", "GBC", "en", "Australia" => Some("3321b0e495a10952b9a75ce91445f94542f889261c411f7069861e42cef9ff05");
    "firered-en-1.0", "firered-en-1.1", "AGB-BPRE-0", "GBA", "en", "USA, Europe" => Some("3d0c79f1627022e18765766f6cb5ea067f6b5bf7dca115552189ad65a5c3a8ac");
    "ruby-en-1.0", "ruby-en-1.2", "AGB-AXVE-0", "GBA", "en", "USA, Europe" => Some("53d591215de2cab847d14fbcf8c516f0128cfa8556f1236065e0535aa5936d4e");
    "ruby-en-1.1", "ruby-en-1.2", "AGB-AXVE-1", "GBA", "en", "USA, Europe" => Some("0d80909998a901c7edef5942068585bc855a85aec7e083aa6aeff84a5b2f8ec0");
    "sapphire-en-1.0", "sapphire-en-1.2", "AGB-AXPE-0", "GBA", "en", "USA, Europe" => Some("c36c1b899503e8823ee7eb607eea583adcef7ea92ff804838b193c227f2c6657");
    "sapphire-en-1.1", "sapphire-en-1.2", "AGB-AXPE-1", "GBA", "en", "USA, Europe" => Some("2f680a43e5c57aede4cb3b2cb04f7e15079efc122c88edaacfd6026db6e920ac");
};

pub(super) fn ids() -> impl Iterator<Item = &'static str> {
    ROWS.iter().map(|r| r.id)
}

pub(super) fn grouped(id: &str) -> Vec<&'static str> {
    ROWS.iter()
        .filter(|r| r.group == id)
        .map(|r| r.id)
        .collect()
}

pub(super) fn by_id(id: &str) -> Option<Reference> {
    ROWS.iter().copied().find(|r| r.id == id)
}

pub(super) fn by_digest(digest: &str) -> Option<Reference> {
    let mut record = ROWS.iter().copied().find(|r| r.digest == Some(digest))?;
    record.identity = "exact_rom_match";
    Some(record)
}

impl Reference {
    pub(super) fn next(self) -> &'static str {
        if self.digest.is_some() {
            "Identification only. This revision needs independent save, input and replay tests."
        } else {
            "Catalog entry only. No verified SHA-256 for matching files. Keep saves separate."
        }
    }
    pub(super) fn summary(self, ja: bool) -> String {
        let status = match (ja, self.identity, self.digest.is_some()) {
            (true, _, false) => "一覧のみ。照合用のハッシュ値は未確認です",
            (true, "exact_rom_match", _) => "ROM の SHA-256 が一致しました",
            (true, _, _) => "一覧から検索。ROM は照合していません",
            (false, _, false) => "unverified reference",
            (false, "exact_rom_match", _) => "exact ROM match",
            (false, _, _) => "catalog lookup",
        };
        if ja {
            let language = if self.game_language == "ja" {
                "日本語版"
            } else {
                "英語版"
            };
            format!(
                "{}（{language}、{}）\n{status}。この版のプレイとセーブデータの読み込みには対応していません。",
                self.id, self.source_key
            )
        } else {
            format!(
                "{} ({}, {}, {}, {status}) - {}",
                self.id,
                self.game_language,
                self.market,
                self.source_key,
                self.next()
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guide::{Game, comparison_ids, targets};
    use std::collections::BTreeSet;

    #[test]
    fn reference_hashes_are_disjoint_and_never_select_an_adapter() {
        let mut identifiers: BTreeSet<_> = comparison_ids().collect();
        let mut hashes = BTreeSet::new();
        let mut keys = BTreeSet::new();
        for entry in ROWS {
            assert!(identifiers.insert(entry.id));
            assert!(keys.insert(entry.source_key));
            assert!(comparison_ids().any(|group| group == entry.group));
            assert_eq!(entry.game_language == "ja", entry.market == "Japan");
            assert_eq!(entry.id.contains("-ja-"), entry.game_language == "ja");
            assert_eq!(entry.identity, "catalog_only");
            assert!(Game::from_id(entry.id).is_none());
            if let Some(hash) = entry.digest {
                assert_eq!(hash.len(), 64);
                assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()));
                assert!(hashes.insert(hash));
                assert!(Game::ALL.iter().all(|g| g.rom_sha256() != hash));
                assert!(targets::by_digest(hash).is_none());
                let matched = by_digest(hash).unwrap();
                assert_eq!(matched.identity, "exact_rom_match");
                assert_eq!(matched.id, entry.id);
                assert!(!matched.authorizes_input && !matched.save_access);
                assert_eq!(matched.trust, "upstream_verified_sha256");
            } else {
                assert_eq!(entry.trust, "unverified_reference");
            }
        }
        assert_eq!((keys.len(), hashes.len()), (30, 24));
        assert!(by_digest("").is_none());
        // Independently reported CGB-BXTJ-0 digest. See docs/editions.md.
        assert_eq!(
            by_digest("136ada06cb68656b7de475fa4b278d37dbeff8f5257e7dfdf7f4a4aec19a90f3")
                .unwrap()
                .id,
            "crystal-ja-1.0"
        );
    }
}
