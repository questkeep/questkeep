//! Saved views and their sections, the last page and per-view UI state.

use std::collections::BTreeMap;

use crate::error::Result;
use crate::model::{
    GameQuery, LibraryView, NewView, SectionOrder, SyncTimes, ViewSection, ViewUiState, ViewUpdate,
};

use super::Library;

impl Library {
    /// The start page (`"home"`) or view id that was open last.
    pub fn last_page(&self) -> Result<Option<String>> {
        self.db.last_page()
    }

    pub fn set_last_page(&self, page: &str) -> Result<()> {
        self.db.set_last_page(page)
    }

    /// What each view remembers between restarts (panel, selection, collapsed groups).
    pub fn view_ui_states(&self) -> Result<BTreeMap<String, ViewUiState>> {
        self.db.view_ui_states()
    }

    pub fn set_view_ui_state(&self, id: &str, state: &ViewUiState) -> Result<()> {
        self.db.set_view_ui_state(id, state)
    }

    /// How many games each query matches, in order (the sidebar's view counts).
    pub fn count_games(&self, queries: &[GameQuery]) -> Result<Vec<u64>> {
        queries.iter().map(|q| self.db.count_matching(q)).collect()
    }

    pub fn list_views(&self) -> Result<Vec<ViewSection>> {
        self.db.list_views()
    }

    pub fn create_view(&self, view: &NewView) -> Result<LibraryView> {
        self.db.create_view(view)
    }

    pub fn update_view(&self, id: &str, update: &ViewUpdate) -> Result<LibraryView> {
        self.db.update_view(id, update)
    }

    pub fn duplicate_view(&self, id: &str) -> Result<LibraryView> {
        self.db.duplicate_view(id)
    }

    pub fn delete_view(&self, id: &str) -> Result<()> {
        self.db.delete_view(id)
    }

    pub fn create_view_section(&self, name: &str) -> Result<ViewSection> {
        self.db.create_section(name)
    }

    pub fn rename_view_section(&self, id: &str, name: &str) -> Result<()> {
        self.db.rename_section(id, name)
    }

    pub fn delete_view_section(&self, id: &str) -> Result<()> {
        self.db.delete_section(id)
    }

    pub fn arrange_views(&self, order: &[SectionOrder]) -> Result<()> {
        self.db.arrange_views(order)
    }

    /// When each store, and the last "sync all", finished syncing.
    pub fn sync_times(&self) -> Result<SyncTimes> {
        self.db.sync_times()
    }
}
