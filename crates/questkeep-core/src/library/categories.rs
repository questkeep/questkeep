//! Categories and completion statuses.

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::activity::{Change, EntryKind, NewEntry, reason};
use crate::error::Result;
use crate::events::CoreEvent;
use crate::model::{Category, CompletionSettings, Game, GameQuery};

use super::Library;

impl Library {
    pub fn list_categories(&self) -> Result<Vec<Category>> {
        self.db.list_categories()
    }

    /// Creates a category (or returns the one with that name already).
    pub fn create_category(&self, name: &str) -> Result<Category> {
        let known: Vec<String> = self
            .db
            .list_categories()?
            .into_iter()
            .map(|c| c.id)
            .collect();
        let category = self.db.record_explicit(
            &Change::by_caller(reason::CATEGORY_CREATE),
            || self.db.create_category(name),
            |c| {
                if known.contains(&c.id) {
                    return Vec::new();
                }
                vec![library_note(serde_json::json!({ "name": c.name }))]
            },
        )?;
        self.events.publish(CoreEvent::CategoriesChanged);
        Ok(category)
    }

    pub fn rename_category(&self, id: &str, name: &str) -> Result<Category> {
        let old = self.db.category(id)?.name;
        let category = self.db.record_explicit(
            &Change::by_caller(reason::CATEGORY_RENAME),
            || self.db.rename_category(id, name),
            |c| {
                if c.name == old {
                    return Vec::new();
                }
                let mut note = library_note(serde_json::json!({ "name": old, "to": c.name }));
                note.changes = vec![crate::activity::FieldChange::value(
                    "categoryName",
                    Some(serde_json::json!(old)),
                    Some(serde_json::json!(c.name)),
                )];
                vec![note]
            },
        )?;
        self.events.publish(CoreEvent::CategoriesChanged);
        Ok(category)
    }

    /// Deletes a category; the games that had it are recorded with it taken off.
    pub fn delete_category(&self, id: &str) -> Result<()> {
        let name = self.db.category(id)?.name;
        self.db.record_batch(
            &Change::by_caller(reason::CATEGORY_DELETE)
                .kind(EntryKind::Categories)
                .args(serde_json::json!({ "name": name })),
            Some(library_note(serde_json::json!({ "name": name }))),
            || self.db.delete_category(id),
        )?;
        self.events.publish(CoreEvent::CategoriesChanged);
        Ok(())
    }

    /// Puts the categories in this order (the rest follow in their old order).
    pub fn reorder_categories(&self, ids: &[String]) -> Result<()> {
        self.db.reorder_categories(ids)?;
        self.events.publish(CoreEvent::CategoriesChanged);
        Ok(())
    }

    /// Merges `from` into `into` (games and store categories) and returns `into`.
    pub fn merge_categories(&self, from: &str, into: &str) -> Result<Category> {
        let args = serde_json::json!({
            "name": self.db.category(from)?.name,
            "to": self.db.category(into)?.name,
        });
        let changed = self.db.record_batch(
            &Change::by_caller(reason::CATEGORY_MERGE)
                .kind(EntryKind::Categories)
                .args(args.clone()),
            Some(library_note(args)),
            || self.db.merge_categories(from, into),
        )?;
        self.categories_changed(changed);
        self.db.category(into)
    }

    /// Gives a store category merged into `id` its own category again and returns that one.
    pub fn separate_category_source(&self, id: &str, source: &str, name: &str) -> Result<Category> {
        let args = serde_json::json!({
            "name": self.db.category(id)?.name,
            "store": source,
            "to": name,
        });
        let (target, changed) = self.db.record_batch(
            &Change::by_caller(reason::CATEGORY_SEPARATE)
                .kind(EntryKind::Categories)
                .args(args.clone()),
            Some(library_note(args)),
            || self.db.separate_category_source(id, source, name),
        )?;
        self.categories_changed(changed);
        self.db.category(&target)
    }

    /// Sets or clears a category's filter (an auto category); the games matching it get the
    /// category right away, later ones as they are added or change.
    pub fn set_category_filter(&self, id: &str, filter: Option<&GameQuery>) -> Result<Category> {
        let args = serde_json::json!({
            "name": self.db.category(id)?.name,
            "filter": filter.is_some(),
        });
        let changed = self.db.record_batch(
            &Change::by_caller(reason::CATEGORY_FILTER)
                .kind(EntryKind::Categories)
                .args(args.clone()),
            Some(library_note(args)),
            || {
                self.db.set_category_filter(id, filter)?;
                if filter.is_some() {
                    self.db.apply_auto_categories(None)
                } else {
                    Ok(Vec::new())
                }
            },
        )?;
        self.categories_changed(changed);
        self.db.category(id)
    }

    /// Whether games keep an auto category after they stop matching its filter. Turned off,
    /// the games it gave that no longer match lose it right away.
    pub fn set_category_auto_keep(&self, id: &str, keep: bool) -> Result<Category> {
        let args = serde_json::json!({
            "name": self.db.category(id)?.name,
            "keep": keep,
        });
        let changed = self.db.record_batch(
            &Change::by_caller(reason::CATEGORY_FILTER)
                .kind(EntryKind::Categories)
                .args(args.clone()),
            Some(library_note(args)),
            || {
                self.db.set_category_auto_keep(id, keep)?;
                self.db.apply_auto_categories(None)
            },
        )?;
        self.categories_changed(changed);
        self.db.category(id)
    }

    fn categories_changed(&self, games: Vec<Uuid>) {
        self.events.publish(CoreEvent::CategoriesChanged);
        if !games.is_empty() {
            self.events.publish(CoreEvent::GamesChanged { ids: games });
        }
    }

    /// Gives a game exactly these categories.
    pub fn set_game_categories(&self, id: Uuid, category_ids: &[String]) -> Result<Game> {
        self.db.record(
            &Change::by_caller(reason::SET_CATEGORIES).kind(EntryKind::Categories),
            &[id],
            || self.db.set_game_categories(id, category_ids),
        )?;
        self.events.publish(CoreEvent::CategoriesChanged);
        self.events
            .publish(CoreEvent::GamesChanged { ids: vec![id] });
        self.get_game(id)
    }

    pub fn completion_settings(&self) -> Result<CompletionSettings> {
        self.db.completion_settings()
    }

    /// Replaces the completion status list and rules (see
    /// [`Database::set_completion_settings`]).
    pub fn set_completion_settings(
        &self,
        settings: &CompletionSettings,
        replacements: &BTreeMap<String, Option<String>>,
    ) -> Result<CompletionSettings> {
        let saved = self.db.record_batch(
            &Change::by_caller(reason::COMPLETION_SETTINGS).kind(EntryKind::Status),
            None,
            || self.db.set_completion_settings(settings, replacements),
        )?;
        let ids = self.db.entry_ids()?;
        self.events.publish(CoreEvent::GamesChanged { ids });
        Ok(saved)
    }

    /// Sets the completion status of games (`None` clears it).
    pub fn set_completion_status(&self, ids: &[Uuid], status: Option<&str>) -> Result<()> {
        self.db.record_group(
            &Change::by_caller(reason::COMPLETION_STATUS).kind(EntryKind::Status),
            ids,
            || self.db.set_completion_status(ids, status),
        )?;
        let entries = ids
            .iter()
            .filter_map(|id| self.db.entry_of(*id).ok())
            .collect();
        self.events
            .publish(CoreEvent::GamesChanged { ids: entries });
        Ok(())
    }
}

/// A library-level activity entry about categories (no game), described by `args`.
fn library_note(args: serde_json::Value) -> NewEntry {
    NewEntry {
        game_id: None,
        game_name: String::new(),
        kind: EntryKind::Categories,
        changes: Vec::new(),
        args: Some(args),
    }
}
