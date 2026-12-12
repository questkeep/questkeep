//! Play history: a game's activity and sessions, statistics and the playtime chart.

use chrono::{Local, TimeZone, Utc};
use uuid::Uuid;

use crate::activity::{Change, EntryKind, NewEntry, reason};
use crate::db::playtime_by_week;
use crate::error::Result;
use crate::events::CoreEvent;
use crate::model::{GameActivity, GameSession};

use super::Library;

impl Library {
    /// A game's playtime per local week for the last 12 weeks and its sessions in them.
    pub fn game_activity(&self, id: Uuid) -> Result<GameActivity> {
        const WEEKS: u32 = 12;
        let today = Local::now().date_naive();
        let since = Utc::now() - chrono::Duration::weeks(i64::from(WEEKS) + 1);
        let entry = self.db.entry_of(id)?;
        let sessions = self.db.entry_sessions_since(entry, since)?;
        let weeks = playtime_by_week(&sessions, today, &Local, WEEKS);
        let first = weeks
            .first()
            .and_then(|w| {
                Local
                    .from_local_datetime(&w.start.and_time(chrono::NaiveTime::MIN))
                    .earliest()
            })
            .map(|t| t.with_timezone(&Utc));
        let count = sessions
            .iter()
            .filter(|s| first.is_none_or(|f| s.end >= f))
            .count();
        Ok(GameActivity {
            weeks,
            sessions: u32::try_from(count).unwrap_or(u32::MAX),
        })
    }

    /// The finished play sessions of a game (all its copies), newest first.
    pub fn game_sessions(&self, id: Uuid) -> Result<Vec<GameSession>> {
        self.db.entry_sessions(self.db.entry_of(id)?)
    }

    /// Adds a finished play session to a game (a session that was not recorded).
    pub fn add_game_session(
        &self,
        id: Uuid,
        started_at: chrono::DateTime<Utc>,
        duration_seconds: u64,
    ) -> Result<()> {
        let entry = self.db.entry_of(id)?;
        let name = self.db.get_entry(entry)?.name;
        let after = session_value(started_at, duration_seconds);
        self.db.record_explicit(
            &Change::by_caller(reason::SESSION_EDIT).kind(EntryKind::Sessions),
            || self.db.add_session(entry, started_at, duration_seconds),
            |_| vec![session_entry(entry, name, None, Some(after))],
        )?;
        self.events
            .publish(CoreEvent::GamesChanged { ids: vec![entry] });
        Ok(())
    }

    /// Changes when a play session started and how long it was credited.
    pub fn update_game_session(
        &self,
        session_id: i64,
        started_at: chrono::DateTime<Utc>,
        duration_seconds: u64,
    ) -> Result<()> {
        let before = self.db.finished_session_by_id(session_id)?;
        let game = self.db.record_explicit(
            &Change::by_caller(reason::SESSION_EDIT).kind(EntryKind::Sessions),
            || {
                self.db
                    .update_session(session_id, started_at, duration_seconds)
            },
            |game| {
                let old = before
                    .as_ref()
                    .map(|(_, s)| session_value(s.started_at, s.duration_seconds));
                let new = session_value(started_at, duration_seconds);
                if old.as_ref() == Some(&new) {
                    return Vec::new();
                }
                let (entry, name) = self.entry_name(*game);
                vec![session_entry(entry, name, old, Some(new))]
            },
        )?;
        self.events.publish(CoreEvent::GamesChanged {
            ids: vec![self.db.entry_of(game)?],
        });
        Ok(())
    }

    /// Deletes a play session; its time leaves the game's playtime.
    pub fn delete_game_session(&self, session_id: i64) -> Result<()> {
        let before = self.db.finished_session_by_id(session_id)?;
        let game = self.db.record_explicit(
            &Change::by_caller(reason::SESSION_EDIT).kind(EntryKind::Sessions),
            || self.db.delete_session(session_id),
            |game| {
                let old = before
                    .as_ref()
                    .map(|(_, s)| session_value(s.started_at, s.duration_seconds));
                let (entry, name) = self.entry_name(*game);
                vec![session_entry(entry, name, old, None)]
            },
        )?;
        self.events.publish(CoreEvent::GamesChanged {
            ids: vec![self.db.entry_of(game)?],
        });
        Ok(())
    }

    /// The entry a game row belongs to and its name (for entries written by hand).
    fn entry_name(&self, game: Uuid) -> (Uuid, String) {
        let entry = self.db.entry_of(game).unwrap_or(game);
        let name = self.db.get_entry(entry).map(|g| g.name).unwrap_or_default();
        (entry, name)
    }

    /// Everything the statistics page shows but the playtime chart (reads this PC's hardware).
    pub fn statistics(&self) -> Result<crate::statistics::Statistics> {
        crate::statistics::statistics(
            &self.db,
            crate::seed::FAKE_SOURCE,
            questkeep_system::system_info(),
            Utc::now(),
        )
    }

    /// The statistics page's playtime chart.
    pub fn playtime_chart(
        &self,
        range: crate::statistics::ChartRange,
        split: crate::statistics::ChartSplit,
    ) -> Result<crate::statistics::PlaytimeChart> {
        crate::statistics::playtime_chart(
            &self.db,
            crate::seed::FAKE_SOURCE,
            range,
            split,
            Utc::now(),
        )
    }
}

/// A play session as the activity log shows it.
fn session_value(started_at: chrono::DateTime<Utc>, duration_seconds: u64) -> serde_json::Value {
    serde_json::json!({ "startedAt": started_at, "durationSeconds": duration_seconds })
}

/// The activity entry of a session the user added (`before` none), changed or deleted.
fn session_entry(
    entry: Uuid,
    name: String,
    before: Option<serde_json::Value>,
    after: Option<serde_json::Value>,
) -> NewEntry {
    NewEntry {
        game_id: Some(entry),
        game_name: name,
        kind: EntryKind::Sessions,
        changes: vec![crate::activity::FieldChange::value(
            "session", before, after,
        )],
        args: None,
    }
}
