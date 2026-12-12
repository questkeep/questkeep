//! One entry for a game in several stores: combining, separating, duplicates.

use uuid::Uuid;

use crate::activity::{Change, EntryKind, reason};
use crate::error::{CoreError, Result};
use crate::events::CoreEvent;
use crate::images::ImageKind;
use crate::model::{CombinePlan, Game};

use super::Library;

impl Library {
    /// Combines other entries into `into`'s entry (one game owned in several stores) and
    /// returns the combined entry.
    pub fn combine_games(&self, into: Uuid, others: &[Uuid]) -> Result<Game> {
        let mut ids = vec![into];
        ids.extend_from_slice(others);
        let combined = self.db.record(
            &Change::by_caller(reason::COMBINE).kind(EntryKind::Combine),
            &ids,
            || {
                let combined = self.db.combine_games(into, others)?;
                self.resolver.resolve(combined.entry)?;
                Ok(combined)
            },
        )?;
        if !combined.absorbed.is_empty() {
            self.events.publish(CoreEvent::GamesRemoved {
                ids: combined.absorbed.clone(),
            });
        }
        self.events.publish(CoreEvent::GamesChanged {
            ids: vec![combined.entry],
        });
        self.events.publish(CoreEvent::CategoriesChanged);
        self.get_game(combined.entry)
    }

    /// Combines several entries keeping what the combine screen chose, and returns the result.
    pub fn combine_with_plan(&self, plan: &CombinePlan) -> Result<Game> {
        let parse = |id: &str| {
            Uuid::parse_str(id)
                .map_err(|_| CoreError::Invalid("That game no longer exists.".into()))
        };
        // The chosen edited details, with the own links of the entries whose links stay.
        let mut edits = self.db.user_edits(parse(&plan.details_from)?)?;
        let mut links: Vec<crate::model::GameLink> = Vec::new();
        for id in &plan.links_from {
            for link in self.db.user_edits(parse(id)?)?.meta.links {
                if !links.iter().any(|l| l.url == link.url) {
                    links.push(link);
                }
            }
        }
        edits.meta.links = links;
        let images = (plan.images_from != plan.base)
            .then(|| self.db.get_game(parse(&plan.images_from)?))
            .transpose()?;
        let images_taken = images.is_some();

        let mut ids = vec![parse(&plan.base)?];
        for id in &plan.entries {
            ids.push(parse(id)?);
        }
        let combined = self.db.record(
            &Change::by_caller(reason::COMBINE).kind(EntryKind::Combine),
            &ids,
            || self.combine_planned(plan, &edits, images),
        )?;
        let entry = combined.entry;
        if !combined.absorbed.is_empty() {
            self.events.publish(CoreEvent::GamesRemoved {
                ids: combined.absorbed.clone(),
            });
        }
        self.events
            .publish(CoreEvent::GamesChanged { ids: vec![entry] });
        if images_taken {
            self.events
                .publish(CoreEvent::ImagesChanged { ids: vec![entry] });
        }
        self.events.publish(CoreEvent::CategoriesChanged);
        self.get_game(entry)
    }

    /// The writing part of [`Self::combine_with_plan`].
    fn combine_planned(
        &self,
        plan: &CombinePlan,
        edits: &crate::model::UserEdits,
        images: Option<Game>,
    ) -> Result<crate::db::Combined> {
        let combined = self.db.combine_with_plan(plan, edits)?;
        let entry = combined.entry;
        // The chosen game's images become the entry's own, picked by the user so fetchers keep them.
        if let Some(source) = images {
            for (kind, path) in [
                (ImageKind::Cover, source.cover_path.as_deref()),
                (ImageKind::Background, source.background_path.as_deref()),
                (ImageKind::Logo, source.logo_path.as_deref()),
                (ImageKind::Icon, source.icon_path.as_deref()),
            ] {
                let Some(file) = path.and_then(|p| self.images.resolve(p)) else {
                    continue;
                };
                let copied = self
                    .images
                    .import_image(kind, entry, &file)
                    .and_then(|relative| {
                        match kind {
                            ImageKind::Cover => self.db.set_cover_path(entry, Some(&relative))?,
                            ImageKind::Background => {
                                self.db.set_background_path(entry, Some(&relative))?
                            }
                            ImageKind::Logo => self.db.set_logo_path(entry, Some(&relative))?,
                            ImageKind::Icon => self.db.set_icon_path(entry, Some(&relative))?,
                        }
                        self.db.set_extra_value(
                            entry,
                            crate::images::user_image_key(kind),
                            Some(serde_json::Value::Bool(true)),
                        )
                    });
                if let Err(err) = copied {
                    tracing::warn!(%err, %entry, "could not take over an image when combining");
                }
            }
        }
        self.resolver.resolve(entry)?;
        Ok(combined)
    }

    /// Takes a store's copy out of its entry again and returns the remaining entry.
    pub fn separate_copy(&self, copy: Uuid) -> Result<Game> {
        let entry = self.db.record(
            &Change::by_caller(reason::SEPARATE).kind(EntryKind::Combine),
            &[copy],
            || {
                let entry = self.db.separate_copy(copy)?;
                self.resolver.resolve(entry)?;
                self.resolver.resolve(copy)?;
                Ok(entry)
            },
        )?;
        self.events.publish(CoreEvent::GamesChanged {
            ids: vec![entry, copy],
        });
        self.events.publish(CoreEvent::CategoriesChanged);
        self.get_game(entry)
    }

    /// Makes a copy the one Play starts (when installed) and returns its entry.
    pub fn prefer_copy(&self, copy: Uuid) -> Result<Game> {
        let entry = self.db.record(
            &Change::by_caller(reason::PREFER_COPY).kind(EntryKind::Combine),
            &[copy],
            || self.db.prefer_copy(copy),
        )?;
        self.events
            .publish(CoreEvent::GamesChanged { ids: vec![entry] });
        self.get_game(entry)
    }

    /// Groups of entries that look like the same game in different stores.
    pub fn find_duplicates(&self) -> Result<Vec<Vec<Game>>> {
        Ok(self
            .db
            .find_duplicates()?
            .into_iter()
            .map(|group| group.into_iter().map(|g| self.resolve_images(g)).collect())
            .collect())
    }

    /// Remembers that these entries are different games.
    pub fn dismiss_duplicates(&self, ids: &[Uuid]) -> Result<()> {
        self.db.dismiss_duplicates(ids)
    }
}
