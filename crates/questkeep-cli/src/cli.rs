//! The command line's grammar: `qk <noun> <verb>`, plus shortcuts for the everyday ones.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

const AFTER_HELP: &str = "\
A game is named by its id or its exact name (case-insensitive); `qk game list` shows the ids.
Questkeep must be running: qk talks to it and never starts it.

Exit codes: 0 ok, 1 Questkeep reported an error, 2 usage, 3 Questkeep is not running,
4 qk and Questkeep versions don't match, 5 not found, 6 ambiguous name, 7 needs --yes.";

#[derive(Debug, Parser)]
#[command(
    name = "qk",
    version = concat!(env!("CARGO_PKG_VERSION"), " (Questkeep CLI)"),
    about = "Questkeep's command line: manage the game library of the running Questkeep.",
    after_help = AFTER_HELP
)]
pub struct Cli {
    /// Print JSON instead of text (errors go to stderr as JSON too).
    #[arg(long, global = true)]
    pub json: bool,
    /// The data folder of the Questkeep to talk to (a portable copy's folder works too).
    #[arg(long, global = true, env = "QUESTKEEP_DATA_DIR", value_name = "PATH")]
    pub data_dir: Option<PathBuf>,
    /// Don't ask before removing or deleting (needed when not in a terminal).
    #[arg(long, short = 'y', global = true)]
    pub yes: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Games in the library.
    #[command(subcommand)]
    Game(GameCommand),
    /// Start a game.
    Play(PlayArgs),
    /// Install a game: opens its store's app, where the install happens.
    Install(PlayArgs),
    /// Uninstall a game: opens its store's uninstall dialog or the game's uninstaller.
    Uninstall(PlayArgs),
    /// The games running now.
    Running,
    /// Sync the library with the stores (all of them, or one).
    Scan {
        /// Store id, e.g. steam (see `qk store list`).
        store: Option<String>,
    },
    /// Stores and their accounts.
    #[command(subcommand)]
    Store(StoreCommand),
    /// Store games kept out of the library (removed with --exclude).
    #[command(subcommand)]
    Exclusion(ExclusionCommand),
    /// Categories.
    #[command(subcommand)]
    Category(CategoryCommand),
    /// Games that may be the same game in several stores.
    #[command(subcommand)]
    Duplicates(DuplicatesCommand),
    /// Play sessions (playtime).
    #[command(subcommand)]
    Session(SessionCommand),
    /// Game details from stores and IGDB.
    #[command(subcommand)]
    Metadata(MetadataCommand),
    /// Saved views of the library.
    #[command(subcommand)]
    View(ViewCommand),
    /// Library statistics.
    Stats,
    /// Follow what happens (games started and stopped, syncs, changes) until stopped.
    Watch,
    /// The running Questkeep: version and folders.
    Info,
    /// Which Questkeep qk talks to, and whether it runs (works without it).
    Where,
    /// Serve the library to AI agents as an MCP server on stdin/stdout (for MCP clients to start).
    Mcp {
        /// Only the tools that read (no changes, no starting games).
        #[arg(long)]
        read_only: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum GameCommand {
    /// List games (the same filters as the library's).
    List(Filters),
    /// Count games.
    Count(Filters),
    /// Everything about one game.
    Show { game: String },
    /// Add a game by its executable.
    Add(AddArgs),
    /// Change a game.
    Edit(EditArgs),
    /// Remove games from the library.
    Remove {
        #[arg(required = true)]
        games: Vec<String>,
        /// Also keep their stores from adding them again on the next sync.
        #[arg(long)]
        exclude: bool,
    },
    /// Set, add or remove a game's categories (by name or id).
    Categories(CategoriesArgs),
    /// Combine games into one entry (one game in several stores).
    Combine {
        /// The entry the others join.
        into: String,
        #[arg(required = true)]
        others: Vec<String>,
    },
    /// Make a copy of a combined entry its own entry again.
    Separate {
        game: String,
        /// The copy: its store id (e.g. steam) or its id.
        copy: String,
    },
    /// Play this copy of a combined entry by default.
    Prefer {
        game: String,
        /// The copy: its store id (e.g. steam) or its id.
        copy: String,
    },
    /// Open the game's install folder.
    OpenFolder { game: String },
}

#[derive(Debug, Args)]
pub struct PlayArgs {
    pub game: String,
    /// Which copy of a combined entry: its store id (e.g. steam) or its id.
    #[arg(long)]
    pub copy: Option<String>,
}

#[derive(Debug, Args)]
pub struct AddArgs {
    /// The program to start.
    pub executable: String,
    /// Name (default: from the file name).
    #[arg(long)]
    pub name: Option<String>,
    /// Arguments for the program.
    #[arg(long, allow_hyphen_values = true)]
    pub args: Option<String>,
    #[arg(long)]
    pub working_dir: Option<String>,
    /// Image file to use as cover.
    #[arg(long)]
    pub cover: Option<String>,
}

#[derive(Debug, Args)]
pub struct EditArgs {
    pub game: String,
    #[arg(long)]
    pub name: Option<String>,
    #[arg(long)]
    pub favorite: Option<bool>,
    #[arg(long)]
    pub hidden: Option<bool>,
    /// Game or app.
    #[arg(long, value_enum)]
    pub kind: Option<EntryKind>,
    /// Completion status by name or id, or "none".
    #[arg(long)]
    pub status: Option<String>,
    /// Record play sessions when the game is started outside Questkeep.
    #[arg(long)]
    pub detect_launches: Option<bool>,
}

#[derive(Debug, Args)]
pub struct CategoriesArgs {
    pub game: String,
    /// Replace all categories with these.
    #[arg(long, num_args = 0.., value_delimiter = ',')]
    pub set: Option<Vec<String>>,
    #[arg(long, value_delimiter = ',')]
    pub add: Vec<String>,
    #[arg(long, value_delimiter = ',')]
    pub remove: Vec<String>,
}

/// The library's filters; they start from a view's when `--view` is given.
#[derive(Debug, Args, Default)]
pub struct Filters {
    /// Part of the name.
    #[arg(long)]
    pub search: Option<String>,
    /// Only games of this store (repeatable).
    #[arg(long = "store", value_name = "STORE")]
    pub stores: Vec<String>,
    /// Only games in this category, by name or id (repeatable; "none" for no category).
    #[arg(long = "category", value_name = "CATEGORY")]
    pub categories: Vec<String>,
    #[arg(long, conflicts_with = "not_installed")]
    pub installed: bool,
    #[arg(long)]
    pub not_installed: bool,
    #[arg(long, conflicts_with = "not_favorite")]
    pub favorite: bool,
    #[arg(long)]
    pub not_favorite: bool,
    #[arg(long, conflicts_with = "never_played")]
    pub played: bool,
    #[arg(long)]
    pub never_played: bool,
    /// Only hidden games.
    #[arg(long, conflicts_with = "include_hidden")]
    pub hidden: bool,
    /// Hidden games too.
    #[arg(long)]
    pub include_hidden: bool,
    /// Games, apps or both (default: games).
    #[arg(long, value_enum)]
    pub kind: Option<KindFilter>,
    #[arg(long, value_enum)]
    pub sort: Option<SortField>,
    /// Biggest or latest first (default for every sort but name).
    #[arg(long, conflicts_with = "asc")]
    pub desc: bool,
    #[arg(long)]
    pub asc: bool,
    /// Start from a saved view's filters and sort (by name or id).
    #[arg(long)]
    pub view: Option<String>,
    /// More filters as the library's filter group (JSON, see the manual).
    #[arg(long, value_name = "JSON")]
    pub filter: Option<String>,
    /// At most this many games.
    #[arg(long)]
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum KindFilter {
    Games,
    Apps,
    Both,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum EntryKind {
    Game,
    App,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SortField {
    Name,
    LastPlayed,
    Playtime,
    DateAdded,
    ReleaseDate,
    PlayCount,
    CriticScore,
    CommunityScore,
    UserScore,
    TimeToBeat,
    InstallSize,
    CompletionStatus,
    Developer,
    Publisher,
    Series,
}

impl SortField {
    /// The library's name for it.
    pub fn wire(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::LastPlayed => "lastPlayed",
            Self::Playtime => "playtime",
            Self::DateAdded => "dateAdded",
            Self::ReleaseDate => "releaseDate",
            Self::PlayCount => "playCount",
            Self::CriticScore => "criticScore",
            Self::CommunityScore => "communityScore",
            Self::UserScore => "userScore",
            Self::TimeToBeat => "timeToBeat",
            Self::InstallSize => "installSize",
            Self::CompletionStatus => "completionStatus",
            Self::Developer => "developer",
            Self::Publisher => "publisher",
            Self::Series => "series",
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum StoreCommand {
    /// The stores, whether their client is installed, and their accounts.
    List,
    /// Give a store your categories of its games (Steam collections, GOG Galaxy tags). The
    /// store's client must be closed; otherwise nothing is written and the command fails.
    WriteCategories {
        /// Store id, e.g. steam (see `qk store list`).
        store: String,
    },
    /// Put a store's collections or tags back as they were before categories were last
    /// written to it. The store's client must be closed; otherwise nothing is restored and the
    /// command fails.
    RestoreCategories {
        /// Store id, e.g. steam (see `qk store list`).
        store: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum ExclusionCommand {
    List,
    /// Let a store add the game again.
    Remove {
        store: String,
        /// The game's id in that store (see `qk exclusion list`).
        store_game_id: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum CategoryCommand {
    List,
    Create {
        name: String,
    },
    Rename {
        category: String,
        name: String,
    },
    Delete {
        category: String,
    },
    /// Move every game of one category into another and delete the first.
    Merge {
        from: String,
        into: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum DuplicatesCommand {
    /// Groups of games that look like the same game.
    List,
    /// These games are not the same: stop suggesting them.
    Dismiss {
        #[arg(required = true, num_args = 2..)]
        games: Vec<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum SessionCommand {
    List {
        game: String,
    },
    /// Add playtime by hand.
    Add {
        game: String,
        /// When it started: 'YYYY-MM-DD HH:MM' (local time) or RFC 3339.
        #[arg(long)]
        start: String,
        /// e.g. 1h30m, 90m or seconds.
        #[arg(long)]
        duration: String,
    },
    Edit {
        /// The session's id (see `qk session list`).
        session: i64,
        #[arg(long)]
        start: String,
        #[arg(long)]
        duration: String,
    },
    Delete {
        session: i64,
    },
}

#[derive(Debug, Subcommand)]
pub enum MetadataCommand {
    /// Fetch a game's details again (or every game's with --all).
    Refresh {
        #[arg(required_unless_present = "all", conflicts_with = "all")]
        game: Option<String>,
        #[arg(long)]
        all: bool,
    },
    /// Where details can be searched.
    Sources,
    /// Search a source for a game.
    Search { source: String, query: String },
    /// Link a game to an entry of a source (its details come from there).
    Link {
        game: String,
        source: String,
        /// The game's id at the source (see `qk metadata search`).
        id: String,
        /// Its name there.
        #[arg(long)]
        name: Option<String>,
    },
    /// Remove a game's link.
    Unlink { game: String },
}

#[derive(Debug, Subcommand)]
pub enum ViewCommand {
    List,
    /// The games a view shows.
    Games {
        view: String,
        #[arg(long)]
        search: Option<String>,
        /// At most this many games.
        #[arg(long)]
        limit: Option<usize>,
    },
}
