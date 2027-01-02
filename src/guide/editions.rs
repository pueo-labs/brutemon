//! Language and edition discovery. Only an exact build can ever select an adapter.
use super::{Report, revisions};
use serde::Serialize;

pub(crate) const LANGUAGES: &[&str] = &["en", "ja"];

#[derive(Clone, Copy, Serialize)]
pub(super) struct Edition {
    pub id: &'static str,
    title: &'static str,
    game_language: &'static str,
    platform: &'static str,
}

const fn japanese(id: &'static str, title: &'static str, platform: &'static str) -> Edition {
    Edition {
        id,
        title,
        game_language: "ja",
        platform,
    }
}

// Family identifiers deliberately carry no digest, revision or permission.
pub(super) const EDITIONS: [Edition; 12] = [
    japanese("red-ja", "赤", "GB"),
    japanese("green-ja", "緑", "GB"),
    japanese("blue-ja", "青", "GB"),
    japanese("yellow-ja", "ピカチュウ", "GB"),
    japanese("gold-ja", "金", "GBC"),
    japanese("silver-ja", "銀", "GBC"),
    japanese("crystal-ja", "クリスタル", "GBC"),
    japanese("ruby-ja", "ルビー", "GBA"),
    japanese("sapphire-ja", "サファイア", "GBA"),
    japanese("emerald-ja", "エメラルド", "GBA"),
    japanese("firered-ja", "ファイアレッド", "GBA"),
    japanese("leafgreen-ja", "リーフグリーン", "GBA"),
];

pub(super) fn lookup(id: &str) -> Option<Edition> {
    EDITIONS.into_iter().find(|e| e.id == id)
}

pub(super) fn goal_label(goal: &str) -> &'static str {
    match goal {
        "play" => "手動プレイ",
        "starter-search" => "最初のパートナー探し",
        "hunt" => "野生のポケモン探し",
        "odd-egg" => "育て屋のタマゴ（Odd Egg）",
        "habitat" => "出現場所の確認",
        "route-checks" => "ルートの検証",
        "campaign" => "ストーリー攻略",
        "party-goal" => "手持ちのレベル目標の記録（自動育成なし）",
        "grind" => "1番道路で先頭のポケモンを育成",
        "travel" => "1番道路とトキワシティ周辺の移動",
        "rotate-lead" => "先頭の入れ替え",
        "train-reserve" => "控えの育成",
        "export" => "セーブデータの書き出し",
        _ => unreachable!("catalog goals only"),
    }
}

impl Report<'_> {
    pub(super) fn describe(
        &mut self,
        edition: Option<Edition>,
        reference: Option<revisions::Reference>,
        language: &str,
    ) {
        if let Some(reference) = reference {
            self.reference_build = Some(reference);
            self.reason = Some("unsupported_revision");
            self.next_step = Some(reference.next());
            if language == "ja" {
                self.summary_ja = Some(reference.summary(true));
            }
            return;
        }
        if let Some(id) = self
            .game_id
            .or_else(|| self.planned_build.map(|t| t.id))
            .or_else(|| edition.map(|e| e.id))
        {
            self.reference_ids = revisions::grouped(id);
        }
        if let Some(edition) = edition {
            self.edition = Some(edition);
            self.reason = Some("unverified_edition");
            self.next_step = Some(
                "Japanese edition only. No revision is verified for play. Do not use an English save adapter.",
            );
        }
        if language != "ja" {
            return;
        }
        let mut lines = vec![];
        if let Some(edition) = edition {
            lines.push(format!(
                "ポケットモンスター {}（日本語版、{}）",
                edition.title, edition.platform
            ));
            lines.push("対応を計画中です。動作確認済みの版はありません。英語版用のセーブ処理は使用できません。".into());
        } else if let Some(target) = self.planned_build {
            lines.push(format!(
                "{}（英語版）を識別できます。プレイにはまだ対応していません。",
                target.id
            ));
            lines.push(
                if self.source == "rom" {
                    "ROM 照合済み"
                } else {
                    "一覧から検索"
                }
                .into(),
            );
            lines.push(target.next_check_ja.into());
        } else if let Some(id) = self.game_id {
            let source = if self.source == "rom" {
                "ROM 照合済み"
            } else {
                "一覧から検索"
            };
            lines.push(format!("{id}（英語版、{source}）"));
            lines.push("コマンドの対応状況です。現在のセーブデータで実行できるかどうかは別途確認してください。".into());
            for item in &self.goals {
                let status = if item.supported {
                    "対応"
                } else {
                    "未対応"
                };
                lines.push(format!(
                    "{}（{}）: {status}",
                    goal_label(item.name),
                    item.name
                ));
            }
        } else {
            lines.push(
                "この版は識別できません。ゲームの種類、言語、バージョンを確認してください。".into(),
            );
        }
        if !self.reference_ids.is_empty() {
            lines.push(format!("未対応の版：{}", self.reference_ids.join("、")));
        }
        lines.push("ゲームの操作やセーブデータの変更は行いません。".into());
        self.summary_ja = Some(lines.join("\n"));
    }
}

pub(crate) fn history_ja(history: &pokebrute::session::goals::History) -> String {
    let mut lines = vec![format!(
        "レベル目標の履歴（全{}件、新しい順）",
        history.events
    )];
    for entry in &history.entries {
        let action = match entry.action.as_str() {
            "start" => "開始",
            "retarget" => "目標変更",
            "pause" => "一時停止",
            "resume" => "再開",
            "check" => "確認",
            "cancel" => "キャンセル",
            _ => "不明",
        };
        let p = &entry.progress;
        lines.push(format!(
            "記録{}・セーブ{}：{}（{}）。目標レベル{}、{}匹中{}匹が到達。",
            entry.event,
            entry.revision,
            action,
            state_ja(entry.state),
            p.target,
            p.eligible,
            p.at_goal
        ));
    }
    lines.join("\n")
}

pub(super) fn state_ja(state: pokebrute::session::goals::State) -> &'static str {
    use pokebrute::session::goals::State;
    match state {
        State::Idle => "未設定",
        State::Active => "進行中",
        State::Paused => "一時停止中",
        State::Cancelled => "キャンセル済み",
        State::Complete => "達成済み",
    }
}

pub(crate) fn preview_ja(p: &pokebrute::session::goals::Preview) -> String {
    format!(
        "プレビュー（未記録）：セーブ{}。{}から{}へ。目標レベル{}、対象{}匹中{}匹が到達。合計であと{}レベル必要です。ゲームは操作しません。",
        p.revision,
        state_ja(p.from_state),
        state_ja(p.proposed_state),
        p.progress.target,
        p.progress.eligible,
        p.progress.at_goal,
        p.progress.remaining_levels
    )
}

pub(crate) fn party_summary_ja(report: &pokebrute::session::goals::Report) -> String {
    let state = state_ja(report.state);
    let mut lines = vec![format!("レベル目標：{state}")];
    if let Some(last) = &report.last {
        lines.push(format!(
            "目標レベル：{}（前回確認したセーブ番号：{}）",
            last.target, last.observed.revision
        ));
    }
    if let Some(p) = report.progress() {
        if p.eligible == 0 {
            lines.push("対象となるポケモンがいません。".into());
        } else {
            lines.push(format!(
                "現在の手持ちで目標に達したのは{}匹中{}匹です。合計であと{}レベル必要です。",
                p.eligible, p.at_goal, p.remaining_levels
            ));
            if let Some(slot) = p.pending_slots.first() {
                lines.push(format!("一番レベルが低いのは手持ちの{slot}番目です。"));
            }
        }
        if !p.slot_changes.is_empty() {
            let slots = p
                .slot_changes
                .iter()
                .map(|c| format!("{}番目", c.slot))
                .collect::<Vec<_>>();
            lines.push(format!("前回から変化した枠：{}", slots.join("、")));
        }
    }
    if report.changed_since_receipt {
        lines.push(
            "セーブデータが前回の確認時から変わっています。続ける前に手持ちを確認してください。"
                .into(),
        );
    }
    if report.current.party.is_empty() {
        lines.push("セーブデータに手持ちがありません。".into());
    } else {
        let levels = report
            .current
            .party
            .iter()
            .map(|m| {
                if m.egg {
                    "タマゴ".into()
                } else {
                    m.level.to_string()
                }
            })
            .collect::<Vec<_>>();
        lines.push(format!("現在の手持ちのレベル：{}", levels.join("、")));
    }
    lines.push("タマゴを除く現在の手持ち全員が対象です。進み具合を記録するだけで、自動で育成することはありません。".into());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guide::{Game, targets};

    #[test]
    fn japanese_editions_are_disjoint_from_verified_and_planned_builds() {
        for (i, e) in EDITIONS.iter().enumerate() {
            assert!(Game::from_id(e.id).is_none());
            assert!(targets::by_id(e.id).is_none());
            assert!(!EDITIONS[..i].iter().any(|other| other.id == e.id));
            let r = crate::guide::catalog(e.id, Some("play"), "ja").unwrap();
            assert!(!r.supported && r.goals.is_empty() && r.game_id.is_none());
            assert!(r.summary_ja.unwrap().contains(e.title));
        }
        for goal in crate::guide::GOALS {
            assert!(!goal_label(goal).is_empty());
        }
    }
}
