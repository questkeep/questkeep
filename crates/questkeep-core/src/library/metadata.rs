//! Artwork and metadata jobs for the fetchers, metadata search and links.

use uuid::Uuid;

use crate::activity::{Actor, Change, EntryKind, reason};
use crate::error::{CoreError, Result};
use crate::events::CoreEvent;
use crate::images::{CoverJob, IGDB_CHECKED_KEY, ImageKind, MetadataJob};
use crate::model::{
    CatalogHit, Game, GameQuery, HiddenFilter, IGDB_SOURCE, KindFilter, MANUAL_SOURCE,
    METADATA_LINK_KEY, MetadataLink,
};
use crate::seed::is_fake_source;

use super::{Library, MetadataSourceInfo};

impl Library {
    /// Cover-fetch jobs for games that don't have a cover yet. Store games always get a job (their
    /// provider is asked first). Manual games and games of unregistered providers can only be
    /// served by SteamGridDB, so they get a job only when an API key is configured. Fake games
    /// never get one.
    pub fn missing_cover_jobs(&self) -> Result<Vec<CoverJob>> {
        let has_key = self
            .settings()
            .steamgriddb_api_key
            .is_some_and(|k| !k.trim().is_empty());
        Ok(self
            .db
            .games_without_cover()?
            .into_iter()
            .map(|(game_id, source, source_game_id)| {
                let (source, source_game_id) = self.store_target(game_id, source, source_game_id);
                (game_id, source, source_game_id)
            })
            .filter(|(_, source, source_game_id)| {
                !is_fake_source(source)
                    && (has_key
                        || (source_game_id.is_some() && self.providers.get(source).is_some()))
            })
            .map(|(game_id, source, source_game_id)| CoverJob {
                game_id,
                source,
                source_game_id,
                force: false,
                by: Actor::app(),
            })
            .collect())
    }

    /// Games that have no icon yet, for the icon fetcher. Icons are otherwise only made after a
    /// game's first metadata download or when the tray lists it, so games fetched before a new
    /// icon source existed would never get one.
    pub fn missing_icon_ids(&self) -> Result<Vec<Uuid>> {
        Ok(self
            .db
            .games_without_icon()?
            .into_iter()
            .filter(|(_, source)| !is_fake_source(source))
            .map(|(id, _)| id)
            .collect())
    }

    /// Games that still get their one logo search (libraries from before logos, marked by a
    /// migration), for the metadata worker.
    pub fn pending_logo_ids(&self) -> Result<Vec<Uuid>> {
        Ok(self
            .db
            .games_with_extra_key(crate::images::LOGO_BACKFILL_KEY)?
            .into_iter()
            .filter(|(_, source)| !is_fake_source(source))
            .map(|(id, _)| id)
            .collect())
    }

    /// Prepares fetching a game's cover and background from SteamGridDB again, replacing the
    /// current ones: clears the "nothing found" markers and returns the job for the cover
    /// fetcher (which also handles the background). Fails when no API key is configured.
    pub fn refetch_artwork(&self, id: Uuid) -> Result<CoverJob> {
        let game = self.db.get_game(id)?;
        if is_fake_source(&game.source) {
            return Err(CoreError::Invalid("Fake games don't get artwork.".into()));
        }
        if !self
            .settings()
            .steamgriddb_api_key
            .is_some_and(|k| !k.trim().is_empty())
        {
            return Err(CoreError::Invalid(
                "Add a SteamGridDB API key in the settings first.".into(),
            ));
        }
        for kind in [ImageKind::Cover, ImageKind::Background, ImageKind::Logo] {
            self.db
                .set_extra_value(id, crate::images::checked_key(kind), None)?;
        }
        Ok(CoverJob {
            game_id: id,
            source: game.source,
            source_game_id: game.source_game_id,
            force: true,
            by: crate::activity::current_actor(),
        })
    }

    /// Metadata jobs for store games whose metadata was never fetched (new games; IGDB is asked
    /// about them too) and, when IGDB is configured, for every game without a description or
    /// genres that IGDB was not asked about yet (manual games, stores without metadata or without
    /// genres, such as Epic). Those jobs carry no store id: the store was asked already (or there
    /// is none), so only IGDB is asked.
    pub fn missing_metadata_jobs(&self) -> Result<Vec<MetadataJob>> {
        let mut jobs: Vec<MetadataJob> = self
            .db
            .games_needing_metadata()?
            .into_iter()
            .filter(|(_, source, _)| self.providers.get(source).is_some())
            .map(|(game_id, source, source_game_id)| MetadataJob {
                game_id,
                source,
                source_game_id: Some(source_game_id),
                igdb: true,
                force: false,
                by: Actor::app(),
            })
            .collect();
        // Games added by hand and linked to a store game whose store was not asked yet (the
        // fetch right after linking failed, e.g. offline).
        for id in self.db.linked_manual_games()? {
            let Ok(game) = self.db.get_game(id) else {
                continue;
            };
            if let Some((store, store_id)) = game.linked_store_game()
                && self.providers.get(&store).is_some()
                && self.db.source_checked(id, &store)?.is_none()
            {
                jobs.push(MetadataJob {
                    game_id: id,
                    source: store,
                    source_game_id: Some(store_id),
                    igdb: true,
                    force: false,
                    by: Actor::app(),
                });
            }
        }
        if self.igdb.is_configured() {
            let known: std::collections::HashSet<Uuid> = jobs.iter().map(|j| j.game_id).collect();
            jobs.extend(
                self.db
                    .games_missing_metadata()?
                    .into_iter()
                    .filter(|g| {
                        !known.contains(&g.id)
                            && !is_fake_source(&g.source)
                            && g.extra.get(IGDB_CHECKED_KEY).is_none()
                    })
                    .map(|g| MetadataJob {
                        game_id: g.id,
                        source: g.source,
                        source_game_id: None,
                        igdb: true,
                        force: false,
                        by: Actor::app(),
                    }),
            );
        }
        Ok(jobs)
    }

    /// Metadata jobs that refresh one library entry on demand: every store copy, and IGDB (whose
    /// "nothing found" marker is cleared). An error for games that neither a store nor IGDB can
    /// serve (readable, so the UI can say why nothing happens).
    pub fn metadata_jobs(&self, id: Uuid) -> Result<Vec<MetadataJob>> {
        let entry = self.db.get_entry(self.db.entry_of(id)?)?;
        if is_fake_source(&entry.source) {
            return Err(CoreError::Invalid("Fake games don't get metadata.".into()));
        }
        let jobs = self.entry_jobs(&entry);
        if jobs.iter().all(|j| j.source_game_id.is_none()) && !self.igdb.is_configured() {
            return Err(CoreError::Invalid(
                "Add IGDB credentials in Settings → Metadata to get metadata for this game.".into(),
            ));
        }
        self.db.set_extra_value(entry.id, IGDB_CHECKED_KEY, None)?;
        Ok(jobs)
    }

    /// Metadata jobs that refresh every game in the library ("Refresh metadata for all games").
    pub fn all_metadata_jobs(&self) -> Result<Vec<MetadataJob>> {
        let entries = self.db.list_games(&GameQuery {
            hidden: HiddenFilter::All,
            kind: KindFilter::Both,
            ..GameQuery::default()
        })?;
        let mut jobs = Vec::new();
        for entry in entries.iter().filter(|e| !is_fake_source(&e.source)) {
            self.db.set_extra_value(entry.id, IGDB_CHECKED_KEY, None)?;
            jobs.extend(self.entry_jobs(entry));
        }
        Ok(jobs)
    }

    /// One job per store copy of an entry (the first also asks IGDB), or one IGDB job for an
    /// entry without a store.
    fn entry_jobs(&self, entry: &Game) -> Vec<MetadataJob> {
        let mut jobs: Vec<MetadataJob> = entry
            .copies
            .iter()
            .filter(|c| c.source_game_id.is_some() && self.providers.get(&c.source).is_some())
            .map(|c| MetadataJob {
                game_id: c.id,
                source: c.source.clone(),
                source_game_id: c.source_game_id.clone(),
                igdb: false,
                force: true,
                by: crate::activity::current_actor(),
            })
            .collect();
        match jobs.first_mut() {
            Some(first) => first.igdb = true,
            None => {
                let (source, source_game_id) =
                    self.store_target(entry.id, entry.source.clone(), None);
                jobs.push(MetadataJob {
                    game_id: entry.id,
                    source,
                    source_game_id,
                    igdb: true,
                    force: true,
                    by: crate::activity::current_actor(),
                });
            }
        }
        jobs
    }

    /// Where a game's store data comes from: its own store, or for a game added by hand the
    /// store game the user linked it to (when that store is registered).
    fn store_target(
        &self,
        game_id: Uuid,
        source: String,
        source_game_id: Option<String>,
    ) -> (String, Option<String>) {
        if source == MANUAL_SOURCE
            && source_game_id.is_none()
            && let Ok(Some(game)) = self.db.find_game(game_id)
            && let Some((store, id)) = game.linked_store_game()
            && self.providers.get(&store).is_some()
        {
            return (store, Some(id));
        }
        (source, source_game_id)
    }

    /// The sites a game added by hand can be linked to: IGDB when configured, then every store
    /// whose catalog can be searched.
    pub fn metadata_search_sources(&self) -> Vec<MetadataSourceInfo> {
        let mut sources = Vec::new();
        if self.igdb.is_configured() {
            sources.push(MetadataSourceInfo {
                id: IGDB_SOURCE.into(),
                name: "IGDB".into(),
            });
        }
        sources.extend(
            self.providers
                .iter()
                .filter(|p| p.can_search_catalog())
                .map(|p| MetadataSourceInfo {
                    id: p.id().to_string(),
                    name: p.name().to_string(),
                }),
        );
        sources
    }

    /// Games named like `query` on IGDB or in a store's catalog, for linking.
    pub fn search_metadata(&self, source: &str, query: &str) -> Result<Vec<CatalogHit>> {
        if query.trim().is_empty() {
            return Ok(Vec::new());
        }
        if source == IGDB_SOURCE {
            return self.igdb.search(query);
        }
        let provider = self
            .providers
            .get(source)
            .filter(|p| p.can_search_catalog())
            .ok_or_else(|| CoreError::Invalid(format!("'{source}' can't be searched.")))?;
        provider
            .search_catalog(query)
            .map_err(|err| CoreError::Provider {
                provider: provider.name().to_string(),
                message: err.to_string(),
            })
    }

    /// Links a game added by hand to a store or IGDB game (`None` removes the link) and returns
    /// the jobs that fetch its metadata and images from there. The previous link's data is
    /// dropped, and so are cover and background that were downloaded (not picked by the user),
    /// so the linked store's replace them.
    pub fn set_metadata_link(
        &self,
        id: Uuid,
        link: Option<MetadataLink>,
    ) -> Result<(Vec<MetadataJob>, Option<CoverJob>)> {
        let game = self.db.get_game(id)?;
        if self.db.entry_of(id)? != id {
            return Err(CoreError::Invalid(
                "Only a game's library entry can be linked to a store or IGDB game.".into(),
            ));
        }
        let link = link
            .map(|l| MetadataLink {
                source: l.source.trim().to_string(),
                id: l.id.trim().to_string(),
                name: l.name.trim().to_string(),
                year: l.year,
            })
            .filter(|l| !l.source.is_empty() && !l.id.is_empty());
        // A game from a store has its store's data already; it can only be pointed at the right
        // IGDB game, for the details its store lacks.
        if game.source != MANUAL_SOURCE && link.as_ref().is_some_and(|l| l.source != IGDB_SOURCE) {
            return Err(CoreError::Invalid(
                "A game from a store can only be linked to an IGDB game.".into(),
            ));
        }
        if let Some(link) = &link {
            let known = link.source == IGDB_SOURCE
                || self
                    .providers
                    .get(&link.source)
                    .is_some_and(|p| p.can_search_catalog());
            if !known {
                return Err(CoreError::Invalid(format!(
                    "'{}' can't be linked.",
                    link.source
                )));
            }
        }
        let old = game.metadata_link();
        if old == link {
            return Ok((Vec::new(), None));
        }
        // Artwork found by name before the link (for the wrong game, maybe) is looked for again.
        let redo_images = game.source == MANUAL_SOURCE && link.is_some();
        self.db.record(
            &Change::by_caller(reason::METADATA_LINK).kind(EntryKind::Edit),
            &[id],
            || self.relink(id, &game, old.as_ref(), link.as_ref(), redo_images),
        )?;
        self.events
            .publish(CoreEvent::GamesChanged { ids: vec![id] });
        if redo_images {
            self.events
                .publish(CoreEvent::ImagesChanged { ids: vec![id] });
        }
        let game = self.db.get_game(id)?;
        let jobs = self.entry_jobs(&game);
        let (source, source_game_id) = self.store_target(id, game.source.clone(), None);
        let cover = (redo_images && game.cover_path.is_none()).then_some(CoverJob {
            game_id: id,
            source,
            source_game_id,
            force: false,
            by: crate::activity::current_actor(),
        });
        Ok((jobs, cover))
    }

    /// The writing part of [`Self::set_metadata_link`].
    fn relink(
        &self,
        id: Uuid,
        game: &Game,
        old: Option<&MetadataLink>,
        link: Option<&MetadataLink>,
        redo_images: bool,
    ) -> Result<()> {
        if let Some(old) = old {
            self.db.delete_source_metadata(id, &old.source)?;
        }
        // IGDB's answer by name is replaced by the linked game's (or asked again by name).
        self.db.delete_source_metadata(id, IGDB_SOURCE)?;
        self.db.set_extra_value(id, IGDB_CHECKED_KEY, None)?;
        let value = link.map(serde_json::to_value).transpose()?;
        self.db.set_extra_value(id, METADATA_LINK_KEY, value)?;
        if redo_images {
            for kind in [ImageKind::Cover, ImageKind::Background, ImageKind::Logo] {
                if crate::images::is_user_image(game, kind) {
                    continue;
                }
                self.images.remove_image(kind, id)?;
                match kind {
                    ImageKind::Cover => {
                        self.db.set_cover_path(id, None)?;
                        crate::images::drop_cover_icon(&self.db, &self.images, game)?;
                    }
                    ImageKind::Logo => self.db.set_logo_path(id, None)?,
                    _ => self.db.set_background_path(id, None)?,
                }
                self.db
                    .set_extra_value(id, crate::images::checked_key(kind), None)?;
            }
        }
        self.resolver.resolve(id)
    }
}
