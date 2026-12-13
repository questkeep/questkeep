# Adding a built-in store

Most stores can be [store plugins](./Tutorial-Store-Plugin.md). A store belongs **in Questkeep
itself** when it needs something plugins can't do yet:

- **account sign-in** (a login window, tokens in the system keyring, a website session),
- a credentials form (an API key),
- the **Windows registry**, other apps' SQLite databases, AppX packages or other platform APIs,
- it is popular enough that every user should have it without installing anything.

Built-in stores implement the same ideas as plugins, with the richer `LibraryProvider` trait of
`questkeep-store-api`.

## Steps

1. **Create a crate** `crates/stores/<id>` named `questkeep-store-<id>`, depending on
   `questkeep-store-api`. Look at a store of similar shape:

   | Shape | Good example |
   |---|---|
   | Local files only | `lutris` |
   | Registry and install folders (Windows) | `ubisoft`, `ea` |
   | Account sign-in with a login window | `gog`, `epic` |
   | Website session | `battlenet` |
   | API key as an alternative | `steam` |

2. **Implement `LibraryProvider`**: id, name, an `icon.svg` next to `src/`, `scan_installed`,
   and what else the store supports (`scan_owned`, `install_action`, `uninstall_action`,
   `metadata`, `cover_candidates`, `scan_categories`, `launcher`, `launcher_process`, …).
   If the store opens links (play, install, uninstall, launcher pages), `uri_schemes()` returns
   a fixed list of their schemes, lowercase without the colon (`["steam"]`). Questkeep opens a
   store's link only if its scheme is in that list or it is `https`.
3. **Accounts** (optional): an `AccountSession` from the injected `TokenStore`, and a
   `LoginWindow` describing the login page, which navigation carries the code and what to
   capture. The shell draws the window without knowing the store. Signed out, `scan_owned`
   returns `NotConfigured`, so syncs fall back to installed games.
4. **Settings** (optional): `settings()` with options (switches) and/or `credentials` (a form whose
   secret fields go to the keyring).
5. **Register it** in `questkeep_stores::builtin` (`crates/questkeep-stores`).
6. **Tests with fixtures:** real files from the launcher, personal data removed, in `fixtures/`
   next to `src/`. Parse them in unit tests.
   Test the schemes with the helpers behind the `testing` feature of `questkeep-store-api`:
   `questkeep_store_api::testing::provider_uris(&provider, &ids)` collects the URIs the provider
   hands out, and `assert_uri_schemes(&provider, &uris)` fails if one uses a scheme that is not
   listed (or the list is not lowercase).
7. Add the logo where stores are listed if needed, a changeset, and the store to the
   [Stores](../user/Stores.md) page of this manual.

No core, shell, UI or database changes are needed: everything store-specific stays in its crate.

## Rules that apply to every store

- Install and uninstall are always handed to the store's client; Questkeep never deletes game
  files.
- Read other apps' files read-only, and tolerate missing or half-written files.
- Ids that end up in a URI or on a command line are checked with `questkeep_store_api::is_plain_id`
  (only `A-Z a-z 0-9 _ -`, not empty, not starting with `-`).
- Image addresses go through `ImageCandidate::url(…)` (or `image_url`): `https` stays,
  `http` and `//host/…` are upgraded to https, anything else is dropped (`None`).
- Store code that needs no HTTP settings of its own uses `shared_http_agent()`, one agent for the
  whole app that reuses its connections.
- Never log tokens or personal data; `UreqHttp` redacts request secrets from errors.
- Keep the store's game ids stable forever: they connect the user's playtime and categories to
  the games.
- Logic derived from Playnite is re-implemented and marked as such (see `AGENTS.md`).
