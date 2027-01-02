//! The library only reads published amounts. No worker lock or approval token.
use super::{Entry, Job, Kind, Model};
use pokebrute::session::allowance::Page;
use std::path::{Path, PathBuf};

pub(super) struct Balances {
    directory: PathBuf,
    session_id: String,
    game_id: String,
    rows: Vec<(String, String, String)>,
    index: usize,
    next: Option<String>,
    loading: bool,
    problem: bool,
}

impl Balances {
    fn new(entry: &Entry) -> Option<Self> {
        Some(Self {
            directory: entry.directory.clone(),
            session_id: entry.session_id.clone()?,
            game_id: entry.game_id.clone()?,
            rows: Vec::new(),
            index: 0,
            next: None,
            loading: true,
            problem: false,
        })
    }

    pub(super) fn matches(&self, entry: &Entry) -> bool {
        self.directory == entry.directory
            && entry.session_id.as_ref() == Some(&self.session_id)
            && entry.game_id.as_ref() == Some(&self.game_id)
    }

    pub(super) fn back(&self) -> bool {
        !self.loading && self.index > 0
    }

    pub(super) fn forward(&self) -> bool {
        !self.loading && (self.index + 1 < self.rows.len() || self.next.is_some())
    }

    pub(super) fn text(&self) -> &str {
        if self.loading {
            "Reading shared hunt budgets."
        } else if self.problem {
            "Budget unavailable. Refresh or reopen the library to check this game."
        } else {
            self.rows.get(self.index).map_or(
                "No shared starter budget recorded for this game.",
                |(_, text, _)| text.as_str(),
            )
        }
    }

    pub(super) fn text_ja(&self) -> &str {
        if self.loading {
            "共有の試行回数を確認しています。"
        } else if self.problem {
            "回数を確認できません。更新するか、ライブラリを開き直してください。"
        } else {
            self.rows.get(self.index).map_or(
                "このゲームには共有の試行上限が記録されていません。",
                |(_, _, text)| text.as_str(),
            )
        }
    }

    fn append(&mut self, page: Page) -> bool {
        if page.authorizes_input
            || page.schema_version != 1
            || page.session_id != self.session_id
            || page.game_id != self.game_id
            || page.entries.len() > 16
            || self.rows.len() + page.entries.len() > 4096
            || (page.entries.is_empty() && (page.next_after.is_some() || !self.rows.is_empty()))
            || page.next_after.as_ref().is_some_and(|next| {
                page.entries
                    .last()
                    .is_none_or(|last| next != &last.checkpoint)
            })
        {
            return false;
        }
        self.index = self.rows.len();
        for item in page.entries {
            if self
                .rows
                .last()
                .is_some_and(|(id, _, _)| id >= &item.checkpoint)
                || item.charged.checked_add(item.remaining) != Some(item.limit)
            {
                return false;
            }
            let text = format!(
                "Starter budget {}  /  {} left of {}  /  {} charged\nCheckpoint {}",
                self.rows.len() + 1,
                item.remaining,
                item.limit,
                item.charged,
                item.checkpoint,
            );
            let japanese = format!(
                "共有上限 {}  /  残り {} 回（全 {} 回）  /  計上済み {} 回\nチェックポイント {}",
                self.rows.len() + 1,
                item.remaining,
                item.limit,
                item.charged,
                item.checkpoint
            );
            self.rows.push((item.checkpoint, text, japanese));
        }
        self.next = page.next_after;
        true
    }
}

impl Model {
    pub(super) fn budget_step(&mut self, index: i32, step: i32) -> Option<Job> {
        let entry = self.at(index)?;
        if !self.idle() || entry.kind != Kind::Ready || self.reviewing.is_some() {
            return None;
        }
        let path = entry.directory.clone();
        let after = if step == 0 {
            self.balances = Some(Balances::new(entry)?);
            None
        } else {
            if !self.balances.as_ref()?.matches(entry) {
                return None;
            }
            let view = self.balances.as_mut()?;
            match step {
                -1 if view.back() => {
                    view.index -= 1;
                    return None;
                }
                1 if view.forward() && view.index + 1 < view.rows.len() => {
                    view.index += 1;
                    return None;
                }
                1 if view.forward() => {
                    view.loading = true;
                    view.next.clone()
                }
                _ => return None,
            }
        };
        self.begin("Reading shared hunt budgets.");
        Some(Job::Budgets(path, after))
    }

    pub(super) fn show_budgets(&mut self, directory: &Path, result: Result<Page, String>) {
        let Some(view) = self
            .balances
            .as_mut()
            .filter(|v| v.loading && v.directory == directory)
        else {
            return;
        };
        view.loading = false;
        if !result.is_ok_and(|page| view.append(page)) {
            view.rows.clear();
            view.index = 0;
            view.next = None;
            view.problem = true;
        }
    }
}
