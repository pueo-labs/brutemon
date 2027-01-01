use pokebrute::fast_finish::Plan;

pub(super) fn summary(plan: &Plan, language: &str) -> String {
    let ja = language == "ja";
    let mut lines = vec![if ja {
        format!("{}  初めての殿堂入りに向けて（セーブ時点）", plan.game_id)
    } else {
        format!(
            "{}  First Hall of Fame finish, from saved progress",
            plan.game_id
        )
    }];
    let c = &plan.context;
    if let Some(map) = c.map {
        lines.push(if ja {
            format!("セーブした場所  {map}")
        } else {
            format!("Saved map  {map}")
        });
    }
    if let Some(place) = &c.saved_position {
        let label = if ja {
            "セーブしたマップと座標"
        } else {
            "Saved map and coordinates"
        };
        lines.push(format!(
            "{label}  {}.{}  ({}, {})",
            place.group, place.map_id, place.x, place.y
        ));
    }
    for (value, en, jp) in [
        (c.hoenn_badge_mask, "Hoenn badges", "ホウエンのバッジ"),
        (c.johto_badge_mask, "Johto badges", "ジョウトのバッジ"),
        (c.kanto_badge_mask, "Kanto badges", "カントーのバッジ"),
    ] {
        if let Some(mask) = value {
            lines.push(format!(
                "{}  {}/8",
                if ja { jp } else { en },
                mask.count_ones()
            ));
        }
    }
    if plan.state == "finish_recorded" {
        let status = match (c.saved_position.is_some(), ja) {
            (true, true) => "セーブデータにはゲームクリアの記録があります。",
            (true, false) => "The save records that the game was cleared.",
            (false, true) => "殿堂入りの記録があります。",
            (false, false) => "The save records a Hall of Fame entry.",
        };
        lines.push(status.into());
    } else if plan.steps.is_empty() {
        lines.push(
            if ja {
                "進行状況や手持ちを確認できないため、次の目標は保留です。"
            } else {
                "Cannot rank a next objective. Check saved progress and party."
            }
            .into(),
        );
    }
    for step in &plan.steps {
        if ja {
            lines.push(format!("{}. {}", step.rank, japanese(step.id, plan)));
        } else {
            lines.push(format!("{}. {} {}", step.rank, step.summary, step.reason));
        }
    }
    let note = if ja {
        "確認用です。現在位置や所要時間は不明で、最短ルートは保証できません。"
    } else {
        "Advice only. Live position and travel times are unknown. No fastest route is proven."
    };
    lines.push(note.into());
    lines.join("\n")
}

fn japanese(id: &str, plan: &Plan) -> String {
    let check = match id {
        "recover_hp" => "全員ひんしです。先に回復できる場所を確認しましょう。",
        "recover_pp" => "戦える仲間の技のPPがすべてゼロです。先にPPを回復しましょう。",
        "verify_progress" => {
            "手持ちだけでは判断できません。バッジ、現在地、殿堂入りの記録を確認しましょう。"
        }
        "check_league_access" => {
            "バッジは8個で、クリアの記録はありません。リーグへの道と手持ちの回復状況を確認しましょう。"
        }
        "verify_league" => "バッジは8個です。殿堂入りの記録を確認しましょう。",
        "check_badges" => return remaining_gyms(plan),
        "check_surf" => "リーグへの道に備えて「なみのり」を使える仲間を確認しましょう。",
        "check_waterfall" => "リーグへの道に備えて「たきのぼり」を使える仲間を確認しましょう。",
        _ => return milestone(id),
    };
    check.into()
}

fn remaining_gyms(plan: &Plan) -> String {
    let (mask, gyms) = if let Some(mask) = plan.context.hoenn_badge_mask {
        (
            mask,
            [
                "カナズミ",
                "ムロ",
                "キンセツ",
                "フエン",
                "トウカ",
                "ヒワマキ",
                "トクサネ",
                "ルネ",
            ],
        )
    } else if let Some(mask) = plan.context.kanto_badge_mask {
        (
            mask,
            [
                "ニビ",
                "ハナダ",
                "クチバ",
                "タマムシ",
                "セキチク",
                "ヤマブキ",
                "グレン",
                "トキワ",
            ],
        )
    } else {
        return "バッジを確認しましょう。".into();
    };
    let remaining: Vec<_> = gyms
        .iter()
        .enumerate()
        .filter_map(|(i, gym)| (mask & (1 << i) == 0).then_some(*gym))
        .collect();
    format!(
        "未取得のバッジに対応するジム（{}）のうち、今行ける場所を確認しましょう。",
        remaining.join("、")
    )
}

fn milestone(id: &str) -> String {
    let goal = match id {
        "mystery_egg" => "ウツギ博士にふしぎなタマゴを届ける依頼",
        "zephyr" => "キキョウジムのバッジ",
        "slowpoke_well" => "ヤドンのいどの救出",
        "hive" => "ヒワダジムのバッジ",
        "hm01" => "ウバメのもりでの「いあいぎり」の入手",
        "C1" => "コガネジムのバッジ",
        "C2" => "ゼニガメじょうろの入手",
        "C3" => "ウソッキーの通せんぼの解決",
        "C4" => "やけたとうの伝説の3匹の解放",
        "C5" => "「なみのり」の入手",
        "C6" => "エンジュジムのバッジ",
        "C7" => "「かいりき」の入手",
        "C8" => "灯台でのミカンからの依頼",
        "C9" => "ひでんのくすりの入手",
        "C10" => "タンバジムのバッジ",
        "C12" => "アサギジムのバッジ",
        "C13" => "ワタルとの協力",
        "C14" => "ロケット団のアジトと「うずしお」の入手",
        "C15" => "チョウジジムのバッジ",
        "C16" => "地下の扉の解錠",
        "C17" => "カードキーの入手",
        "C18" => "ラジオとうの解放",
        "C19" => "「たきのぼり」の入手",
        "C20" => "こおりのぬけみちの通過",
        "C21" => "イブキとのジム戦",
        "C22" => "フスベジムのバッジ",
        "C23" => "ポケモンリーグへの道",
        "C24" => "四天王とワタルとの対戦",
        "C25" => "殿堂入り",
        _ => "物語",
    };
    format!("{goal}の進み具合を確認しましょう。（{id}）")
}

#[cfg(test)]
mod tests {
    use super::*;
    use pokebrute::{
        fast_finish,
        game::{Game, make_valid_yellow_save},
    };

    #[test]
    fn both_languages_keep_the_same_saved_goal_and_limit() {
        let plan = fast_finish::plan(Game::Yellow, &make_valid_yellow_save()).unwrap();
        let en = summary(&plan, "en");
        let ja = summary(&plan, "ja");
        assert!(en.contains("Boulder") && en.contains("No fastest route"));
        assert!(ja.contains("ニビ") && ja.contains("最短ルートは保証できません"));
        assert!(!ja.contains("Boulder"));
        assert_eq!(en.matches("1. ").count(), 1);
        assert_eq!(ja.matches("1. ").count(), 1);
    }

    #[test]
    fn hoenn_uses_the_matching_region_and_distinguishes_the_last_badge_from_clear() {
        let mut p = Plan {
            game_id: Game::Emerald.id(),
            goal: "first_hall_of_fame",
            state: "badge_checklist",
            authorizes_input: false,
            optimality_proven: false,
            team: vec![],
            steps: vec![],
            missing: vec![],
            context: fast_finish::Context {
                hoenn_badge_mask: Some(0x7f),
                saved_position: Some(fast_finish::Position {
                    group: 1,
                    map_id: 4,
                    x: 7,
                    y: 12,
                }),
                ..Default::default()
            },
        };
        assert!(japanese("check_badges", &p).contains("ルネ"));
        assert!(!japanese("check_badges", &p).contains("トキワ"));
        p.context.hoenn_badge_mask = Some(255);
        assert!(japanese("check_league_access", &p).contains("クリアの記録はありません"));
        p.context.hall_of_fame = Some(true);
        p.state = "finish_recorded";
        let jp = summary(&p, "ja");
        assert!(
            jp.contains("ホウエンのバッジ  8/8") && jp.contains("ゲームクリアの記録があります")
        );
    }
}
