//! Published receipts are safe to ask for during play. They carry neither
//! the change token nor a claim that the active party is still the same.
use super::{LANGUAGES, editions::state_ja};
use pokebrute::{Result, session};
use serde_json::Value;
use std::path::Path;

pub(crate) const RECEIPTS: &[&str] = &["goal", "allowances"];

pub(crate) fn receipts(
    directory: &Path,
    kind: &str,
    after: Option<&str>,
    language: &str,
) -> Result<Value> {
    if !LANGUAGES.contains(&language) {
        return Err("Use en or ja for the receipt language".into());
    }
    let ja = language == "ja";
    let (mut report, summary) = match kind {
        "goal" => {
            if after.is_some() {
                return Err("Only allowances take an after cursor".into());
            }
            let goal = session::goals::latest(directory)?;
            let summary = match &goal.last {
                Some(last) => {
                    let progress = &last.progress;
                    if ja {
                        format!(
                            "最後の記録（セーブ{}、{}）。目標レベル{}に{}匹中{}匹が到達。あと合計{}レベル。現在の手持ちは未確認です。",
                            last.revision,
                            state_ja(last.state),
                            progress.target,
                            progress.eligible,
                            progress.at_goal,
                            progress.remaining_levels
                        )
                    } else {
                        format!(
                            "Last recorded at save {}. {} of {} reached level {}. {} levels left across the party. Current party unchecked.",
                            last.revision,
                            progress.at_goal,
                            progress.eligible,
                            progress.target,
                            progress.remaining_levels
                        )
                    }
                }
                None if ja => "手持ちのレベル目標はまだ記録されていません。".into(),
                None => "No saved party goal has been recorded.".into(),
            };
            (serde_json::to_value(goal)?, summary)
        }
        "allowances" => {
            let page = session::allowance::list(directory, after)?;
            let mut lines = vec![if ja {
                "最初のパートナー探しの予約枠。実際の試行回数は未確認です。".into()
            } else {
                "Starter searches. Charges count reserved attempts, including interrupted batches."
                    .into()
            }];
            if page.entries.is_empty() {
                lines.push(if ja {
                    "予約の記録はありません。".into()
                } else {
                    "No reservations recorded.".into()
                });
            }
            for item in &page.entries {
                lines.push(if ja {
                    format!(
                        "{}：上限{}回、予約済み{}回、残り{}回。",
                        item.checkpoint, item.limit, item.charged, item.remaining
                    )
                } else {
                    format!(
                        "{} holds {} of {} attempts. {} left.",
                        item.checkpoint, item.charged, item.limit, item.remaining
                    )
                });
            }
            if page.next_after.is_some() {
                lines.push(if ja {
                    "続きは next_after を指定してください。".into()
                } else {
                    "Use next_after for the next page.".into()
                });
            }
            (serde_json::to_value(page)?, lines.join("\n"))
        }
        _ => return Err("Choose goal or allowances for receipts".into()),
    };
    report[if ja { "summary_ja" } else { "summary" }] = summary.into();
    Ok(report)
}
