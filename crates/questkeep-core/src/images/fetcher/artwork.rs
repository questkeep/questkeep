//! Artwork the metadata worker adds: backgrounds, logos and tray icons.

use std::sync::PoisonError;

use uuid::Uuid;

use crate::images::{ImageKind, MAX_IMAGE_BYTES};
use crate::model::{ActionKind, Game};
use crate::providers::{ImageCandidate, LibraryProvider};
use crate::seed::is_fake_source;
use questkeep_imaging::{SquareFrom, icon_png_from_bytes, icon_png_from_rgba};

use super::covers::{is_checked, steamgriddb_lookup};
use super::metadata::MetadataShared;
use super::{EXECUTABLE_ICON_SIZE, download, first_image, load_file};

/// Stores a background if the game has none yet. Returns whether one was stored.
pub(super) fn fetch_background(
    shared: &MetadataShared,
    provider: &dyn LibraryProvider,
    game_id: Uuid,
    source_game_id: &str,
) -> bool {
    let Ok(Some(game)) = shared.db.find_game(game_id) else {
        return false;
    };
    if game.background_path.is_some() || crate::images::is_user_image(&game, ImageKind::Background)
    {
        return false;
    }
    let candidates = provider.background_candidates(source_game_id);
    let found = first_image(&shared.http, &candidates).or_else(|| {
        (shared.artwork.is_configured() && !is_checked(&game, ImageKind::Background))
            .then(|| {
                steamgriddb_lookup(
                    &shared.db,
                    &shared.artwork,
                    &shared.http,
                    &game,
                    ImageKind::Background,
                )
            })
            .flatten()
    });
    let Some((ext, bytes)) = found else {
        return false;
    };
    shared
        .images
        .store_image(ImageKind::Background, game_id, ext, &bytes)
        .and_then(|rel| shared.db.set_background_path(game_id, Some(&rel)))
        .inspect_err(|err| tracing::warn!(game = %game_id, %err, "could not store background"))
        .is_ok()
}

/// Stores a logo if the game has none yet, from the store first, then SteamGridDB. Returns
/// whether one was stored.
pub(super) fn fetch_logo(
    shared: &MetadataShared,
    store: Option<(&dyn LibraryProvider, &str)>,
    game_id: Uuid,
) -> bool {
    let Ok(Some(game)) = shared.db.find_game(game_id) else {
        return false;
    };
    if game.logo_path.is_some() || crate::images::is_user_image(&game, ImageKind::Logo) {
        return false;
    }
    let candidates = store
        .map(|(provider, id)| provider.logo_candidates(id))
        .unwrap_or_default();
    let found = first_image(&shared.http, &candidates).or_else(|| {
        (shared.artwork.is_configured() && !is_checked(&game, ImageKind::Logo))
            .then(|| {
                steamgriddb_lookup(
                    &shared.db,
                    &shared.artwork,
                    &shared.http,
                    &game,
                    ImageKind::Logo,
                )
            })
            .flatten()
    });
    let Some((ext, bytes)) = found else {
        return false;
    };
    shared
        .images
        .store_image(ImageKind::Logo, game_id, ext, &bytes)
        .and_then(|rel| shared.db.set_logo_path(game_id, Some(&rel)))
        .inspect_err(|err| tracing::warn!(game = %game_id, %err, "could not store logo"))
        .is_ok()
}

/// The one logo search of a game from before logos: its store (or the store game a manual game
/// is linked to) first, then SteamGridDB. Returns whether a logo was stored.
pub(super) fn backfill_logo(shared: &MetadataShared, game_id: Uuid) -> bool {
    let Ok(Some(game)) = shared.db.find_game(game_id) else {
        return false;
    };
    if is_fake_source(&game.source) {
        return false;
    }
    let target = match (&game.source_game_id, game.linked_store_game()) {
        (_, Some(linked)) => Some(linked),
        (Some(id), None) => Some((game.source.clone(), id.clone())),
        (None, None) => None,
    };
    let provider = target
        .as_ref()
        .and_then(|(source, id)| shared.providers.get(source).map(|p| (p, id.as_str())));
    fetch_logo(
        shared,
        provider.as_ref().map(|(p, id)| (p.as_ref(), *id)),
        game_id,
    )
}

/// Makes the game's tray icon if it has none (or its file is gone). Returns whether one was
/// stored. Sources, best first: the store's icon, the executable's icon (Windows), a square crop
/// of the cover.
pub(super) fn fetch_icon(shared: &MetadataShared, id: Uuid) -> bool {
    let forget = || {
        shared
            .icons_seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id);
    };
    let Ok(Some(game)) = shared.db.find_game(id) else {
        forget();
        return false;
    };
    let has_file = |path: &Option<String>| {
        path.as_deref()
            .is_some_and(|p| shared.images.resolve(p).is_some())
    };
    // Fake games stay in the "attempted" set, so the tray doesn't queue them again this run.
    if has_file(&game.icon_path)
        || is_fake_source(&game.source)
        || crate::images::is_user_image(&game, ImageKind::Icon)
    {
        return false;
    }
    let Some((png, from_cover)) = build_icon(shared, &game) else {
        tracing::debug!(game = %id, "no icon found");
        if !has_file(&game.cover_path) {
            // The cover is the last resort and may still arrive; try again then.
            forget();
        }
        return false;
    };
    let stored = shared
        .images
        .store_image(ImageKind::Icon, id, "png", &png)
        .and_then(|rel| shared.db.set_icon_path(id, Some(&rel)))
        .and_then(|()| {
            shared.db.set_extra_value(
                id,
                crate::images::ICON_FROM_COVER_KEY,
                from_cover.then_some(serde_json::Value::Bool(true)),
            )
        })
        .inspect_err(|err| tracing::warn!(game = %id, %err, "could not store icon"))
        .is_ok();
    // Done: the game may be queued again later (its icon is dropped when the cover it was made
    // from changes); while an icon exists the tray does not ask for one.
    forget();
    stored
}

/// The 32 px icon PNG for a game from the first source that yields a valid image, and whether it
/// was cropped from the cover.
fn build_icon(shared: &MetadataShared, game: &Game) -> Option<(Vec<u8>, bool)> {
    let from_provider = || {
        let source_id = game.source_game_id.as_deref()?;
        let provider = shared.providers.get(&game.source)?;
        provider
            .icon_candidates(source_id)
            .iter()
            .find_map(|candidate| {
                // A provider may name an executable whose icon to use (Battle.net games start
                // through a URI, so their executable is not the play action).
                if let ImageCandidate::File(path) = &candidate
                    && path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                {
                    let icon = crate::platform::executable_icon(path, EXECUTABLE_ICON_SIZE)?;
                    return icon_png_from_rgba(&icon, SquareFrom::Icon);
                }
                let loaded = match candidate {
                    ImageCandidate::File(path) => load_file(path),
                    ImageCandidate::Url(url) => download(&shared.http, url),
                };
                icon_png_from_bytes(&loaded?.1, SquareFrom::Icon)
            })
    };
    let from_executable = || {
        let action = game.play_action.as_ref()?;
        if action.kind != ActionKind::File {
            return None;
        }
        let path = std::path::Path::new(&action.target);
        if !path.is_file() {
            return None;
        }
        let icon = crate::platform::executable_icon(path, EXECUTABLE_ICON_SIZE)?;
        icon_png_from_rgba(&icon, SquareFrom::Icon)
    };
    let from_cover = || {
        let path = shared.images.resolve(game.cover_path.as_deref()?)?;
        if std::fs::metadata(&path).ok()?.len() > MAX_IMAGE_BYTES {
            return None;
        }
        icon_png_from_bytes(&std::fs::read(path).ok()?, SquareFrom::CoverTop)
    };
    from_provider()
        .or_else(from_executable)
        .map(|png| (png, false))
        .or_else(|| from_cover().map(|png| (png, true)))
}
