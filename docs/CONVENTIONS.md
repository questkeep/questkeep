# Code conventions

Rules for new and changed code, drawn from the problems the
[2026-12-10 review](reviews/2026-12-10-code-review.md) found more than once. Each rule names the
review findings behind it (H = high, M = medium, L = low) and how it is enforced. "Check" means it
fails `pnpm check`; "Review" means a reviewer (human or agent) looks for it. AGENTS.md keeps the
general conventions; this file is for the ones that protect security, memory and speed.

Existing code that breaks a rule is listed in the review. Fix it when you touch it, or in the
review's follow-up work. New code follows the rules from the start.

## 1. Outside data never reaches a system handler unchecked

*Behind it: H6, M1, M2, L1, L3.*

Outside data means anything Questkeep did not write itself: store files and APIs, plugins,
metadata sources, the command line, the pipe and MCP.

- URIs go through `platform::open_uri`, which accepts only allowed schemes (store schemes,
  `shell:AppsFolder`, `https`, the few `ms-settings:` pages that are needed). Nothing else calls
  `rundll32`, `explorer.exe` or the opener plugin with a data-derived string.
- Stores build `PlayAction::uri` from a fixed scheme plus an id checked against a narrow pattern
  (`[A-Za-z0-9_-]`, a number, a GUID). A URI read whole from a file is never used as it is.
- Paths from data are opened only for what they claim to be: a folder only if `is_dir()`, a
  manual only with a document extension. Anything else is revealed in the file manager, not
  opened.
- Values from data go into a command line as separate arguments (`Command::arg`), never pasted
  into a raw argument string. Where a raw string is unavoidable (`add_raw_args`, `cmd /c`), every
  value is quoted for its target first.
- Something that starts a program (play, install, scripts, tools) says so in its MCP tool
  description and is marked `openWorld`.

**Enforced:** Check: `clippy.toml` `disallowed-methods` for the opener's `open_path` and
`open_url` (`tauri_plugin_opener::Opener::…` and the free functions) and
`std::os::windows::process::CommandExt::raw_arg`, allowed only in the checked helpers
(`core/src/platform/` for links and launch arguments, `src-tauri/src/open.rs` for folders and
documents). Review for the rest.

## 2. Data is never spliced into code

*Behind it: H6, L28, `websearch.rs`.*

Do not build PowerShell, cmd, NSIS, JavaScript or SQL by `format!` or `replace` with data in it.

- Pass data as arguments, environment variables or bound SQL parameters.
- Where a script must contain a value, use one tested quoting helper per language. The model is
  the PowerShell `quote` in `updates.rs` with its `O'Neil` test; it moves into a shared module.
- Templates with placeholders are filled in a single pass, so one inserted value can't create
  another placeholder.

**Enforced:** Review. Check: `scripts/check-patterns.mjs` fails on `.replace("__` in Rust and
TypeScript sources.

## 3. One gate per permission

*Behind it: H1, H2, M14.*

A plugin permission is checked in one function that every path goes through, not at the entry
point that happened to come first.

- Every host path a plugin can see goes through one `MountPolicy::check(path, writable)`: read
  mounts, chosen folders and defaults alike. It refuses Questkeep's data root, `plugins/`,
  `plugin-compiled/` and anything that contains them.
- Every URL a plugin hands to the host (HTTP, image candidates, metadata links) is a `PluginUrl`,
  which can only be built through `check_url` with the plugin's host rules.
- Make the unchecked state impossible to express: the checked type has a private constructor, and
  the code that uses it takes the checked type.

**Enforced:** the type system, plus a test per gate that tries every entry point.

## 4. Every outside input has a budget

*Behind it: M9, M10, M24, L4, L11, L12.*

- **Size:** downloads, pipe messages, plugin host calls and SQL results have a byte cap. Image
  decoding checks `width × height × 4` against a budget before decoding, not only the decoder's
  own limit.
- **Depth:** every hand-written recursive parser (VDF, protobuf, blob formats) has a `MAX_DEPTH`
  and a test that feeds it deeply nested input.
- **Time:** host functions called from plugins take the call's deadline. SQLite gets a
  `progress_handler` that stops at the deadline.
- **Queues:** channels are bounded (`sync_channel`), and a full queue drops the slow consumer
  rather than growing.
- **Threads:** one long-lived worker per key, never one thread per click or request.

**Enforced:** Check: `disallowed-methods = ["std::sync::mpsc::channel"]` (with a reason pointing
here). Review for the rest.

## 5. Retry or fall back only on the error you mean

*Behind it: M10, L24.*

Match the error kind before retrying or using a fallback: a lock error gets the copy fallback, a
`NotFound` or a syntax error does not. A fallback on "any error" turns every bug into repeated
expensive work.

**Enforced:** Review.

## 6. Read what you need, not the whole library

*Behind it: H4, H5, M18, M23, L21.*

- DB reads that serve a few games take their ids and filter in SQL. A function that reads every
  game says so in its name (`*_all`) and is not called per change.
- Lookups by a unique key are a direct `SELECT`, never "load all, then find".
- Lists use a slim DTO with only what the grid and list show. The full `Game` is for the details
  panel and the edit dialog.
- To count, call `countGames`; to show the first N, pass a limit. Never fetch a list to read its
  `.length` or `.slice()` it.
- Membership checks in loops use a `HashSet`, built once.
- UI events carry ids; the UI updates those games and reloads the whole view only when the change
  can move games in or out of it.

**Enforced:** Review. Check: a grep step flags `listGames(` followed by `.length` or `.slice(` on
the same line.

## 7. Locks and the recording turn are for short work only

*Behind it: M21, L16, L24.*

No network calls, file copies, `VACUUM` or plugin calls while holding the DB connection, an
account mutex or inside a `record_*` closure. Fetch first, then take the lock and write.

**Enforced:** Debug builds: `Database::conn()` logs a warning with the caller when the guard is
held for more than 100 ms.

## 8. One user action, one transaction

*Behind it: M22, L15.*

An action that makes more than one write runs them in `Database::transaction(|tx| …)`, so it
either happens completely or not at all. Settings are changed through one
`update(|settings| …)` under a single lock, never read-modify-write across two calls.

**Enforced:** Review. The `transaction` and `update` helpers make the right way the easy way.

## 9. Schema: every foreign key has an index

*Behind it: M17.*

Each `REFERENCES` column in a migration gets an index, and queries in a new feature are checked
with `EXPLAIN QUERY PLAN` against the migrated schema.

**Enforced:** Check: a test in `db/migrations.rs` that lists `pragma_foreign_key_list` for every
table and fails when the child column is not the first column of an index.

## 10. Markup from outside never goes into `innerHTML`

*Behind it: M3.*

Only one component (`SafeSvg`) may set `innerHTML`. It sanitizes with DOMPurify's SVG profile,
or renders the markup as an `<img src="data:image/svg+xml,…">`. Text and HTML from stores,
metadata and plugins go through the existing markdown and DOMPurify path.

**Enforced:** Check: a grep step that fails on `innerHTML` in `ui/src/components` outside
`SafeSvg.tsx` and `ExtensionIcon.tsx` (trusted extension code).

## 11. Solid: stable keys and handled errors

*Behind it: M25, M26, M27.*

- Data is loaded with `createResource` from `ui/src/lib/resource.ts`, not with an async memo: those
  hold the whole page back until the data is there.
- Sources of `createResource` are primitives (`` `${id}:${version}` ``), not fresh arrays or
  objects. A memo that returns an object has an explicit `equals`.
- Every resource fetcher catches its error or the component reads `resource.error`. Pages and
  dialogs sit inside a `LoadBoundary` or `DialogBoundary` (`Errored` with Retry): an error that no
  boundary takes stops every update of the page.
- A signal shows its new value only once the current task ends. Code that has to read it back uses
  the updater form (`setX((x) => …)`), `flush()`, or `createLiveSignal` for state that plain code
  reads (settings, plugins, themes). Work on the updated page (focus, measuring) goes through
  `afterUpdate`, never a bare `queueMicrotask`.
- An effect reads what it depends on in its first function and acts in its second; a signal read
  only for its value of the moment is wrapped in `untrack`. No signals, memos or effects are made in
  a `ref` callback.
- A text field whose text is saved later (on Enter, on leaving it) has a draft signal or
  `defaultValue`: a `value` bound to the saved text is written back over what is being typed.
- `aria-*` states are the strings "true" and "false" (`ariaBool`); a boolean `false` removes them.
- Shared behavior (drag to reorder, pointer tracking) lives in one helper in `lib/`, with
  `pointercancel` handled, not copied into each component.

**Enforced:** Check: a grep step that fails on `createResource(() => [` and
`createResource(() => ({`, and on `queueMicrotask` outside `afterUpdate.ts`. Review for the rest.

## 12. `unsafe` and FFI

*Behind it: L27.*

- Every `unsafe` block has a `// SAFETY:` comment, and holds one unsafe operation where
  practical.
- Resources from Win32 and COM are owned by RAII guards (`Com`, `OwnedHandle`, a `Library`
  guard). Raw `CoInitializeEx`, `LoadLibraryW` and `CloseHandle` appear only inside those guards.
- Every `extern "system"` callback wraps its body in `std::panic::catch_unwind`, because a panic
  there aborts the whole app.

**Enforced:** Check: clippy `undocumented_unsafe_blocks` (on) and `multiple_unsafe_ops_per_block`
(on) in `[workspace.lints.clippy]`; `disallowed-methods` for the raw calls outside their guard modules.

## 13. CI and release

*Behind it: H3, M5–M8.*

- Secrets are set on the one step that needs them, never at job level. The signing key lives in a
  GitHub Environment that only `main` can use.
- Actions are pinned to a full commit SHA with a `# vX` comment.
- No `secrets: inherit`. A reusable workflow gets the one secret it needs by name, at a pinned
  SHA.
- Cargo commands in CI use `--locked`.

**Enforced:** Check (CI only): the `zizmor` job in `ci.yml` audits `.github/workflows/`. Local
run: `cargo install zizmor`, then `zizmor .` (it also checks `.github/dependabot.yml`; its settings are
in `.github/zizmor.yml`). To pin an action, resolve its tag
with `gh api repos/<owner>/<repo>/commits/<tag> --jq .sha` and keep the tag as a comment.

## 14. Shared helpers live in one place

*Behind it: L30, L18.*

- Store code uses the helpers in `questkeep-store-api`: URL encoding, the HTTP agent, code and id
  checks, and https-only image URLs. A second copy in a store crate is a bug.
- No `Box::leak` outside startup statics.

**Enforced:** Check: `disallowed-methods` for `std::boxed::Box::leak` and
`ureq::Agent::config_builder` outside `questkeep-store-api`.

---

## Rollout

Turning on the checks fails `pnpm check` until the existing breaks are fixed. Order:

1. **On** (with the fixes they needed):
   - the foreign-key index test in `db/migrations.rs` and `activity/migrations.rs` (migration 26
     adds the two missing indexes, M17);
   - `scripts/check-patterns.mjs` with the `.replace("__` rule (`websearch.rs` fills its
     template in one pass now); new grep rules go into its `rules` list;
   - clippy `undocumented_unsafe_blocks` (SAFETY comments in `shortcut.rs` and
     `questkeep-system`);
   - `--locked` for clippy and tests in CI, and a lockfile check before the Windows build;
   - `zizmor` as a CI job. Actions are pinned to SHAs, checkouts keep no credentials (except the
     release job that pushes), and the toolchain workflow gets its one secret by name;
   - `disallowed-methods` for `ureq::Agent::config_builder` (`clippy.toml`): the shared store
     helpers moved into `questkeep-store-api` (L30), and the other agents carry an
     `#[expect(..., reason = ...)]`.
2. **Next, with the matching fixes:**
   - `disallowed-methods` for the opener, `raw_arg`, `mpsc::channel` and `Box::leak`. **Done**
     (package F: the URI gate and `open.rs`, H6, L11; the fetchers' work queues carry an
     `#[expect]`; L18: plugin login texts are owned now, no `Box::leak` left for them);
   - `multiple_unsafe_ops_per_block`, with `disallowed-methods` for raw `CoInitializeEx`,
     `LoadLibrary(Ex)W` and `CloseHandle` outside their guards. **Done** (package H);
   - moving the updater signing key out of the build (H3; zizmor does not catch it). **Done:**
     only the `sign` job of `release.yml` gets the key, in one step, from the main-only `release`
     Environment;
   - the `innerHTML` and `createResource` greps. **Done** (package E): resource sources that
     are fresh arrays or objects (also across lines), and files whose resources nothing handles
     (an allow-list for those inside an error view).

   Each lands together with the fix for its review findings, so `main` stays green.
3. **Review-only rules** (5, 6, 7, 8) are summarized in AGENTS.md (one line each, with rule 1–2)
   with a link to this file.
