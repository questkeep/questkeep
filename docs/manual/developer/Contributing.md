# Contributing

Thanks for wanting to help! Bug reports, ideas and pull requests are welcome.

## Reporting bugs and ideas

Open an [issue](https://github.com/questkeep/questkeep/issues). For bugs, include:

- the Questkeep version (Settings → About) and your system (Windows 11, Ubuntu 24.04, …),
- what you did, what you expected and what happened,
- the relevant part of the log (`<data>/logs/`, opened from Settings → About).

Ideas that are already planned are in
[`docs/ROADMAP.md`](https://github.com/questkeep/questkeep/blob/main/docs/ROADMAP.md).

## Making a change

1. [Build from source](./Building-From-Source.md) and make sure `pnpm check` passes before you start.
2. Make the change, with tests (see below).
3. Run `pnpm check` again. It must pass; CI runs the same on Windows and Linux.
4. Add a **changeset** for anything users will notice:

   ```sh
   pnpm changeset add minor feat "Filters can match a game's notes."
   ```

   `patch` for fixes, `minor` for features. The type (`breaking`, `security`, `feat`, `improve`,
   `perf` or `fix`) picks the section of the release notes; a change for plugin authors adds
   `--plugins store` (or `extension`, `theme`, `all`). Write the summary for players, not
   developers: it becomes a line in the release notes, followed by your pull request and GitHub
   name. Docs and CI changes need none. A code change nobody notices (refactoring, tests, build
   scripts) needs none either, but its pull request gets the `no changeset` label. The rules are in
   [`.changeset/README.md`](https://github.com/questkeep/questkeep/blob/main/.changeset/README.md).
5. Commit with a [Conventional Commits](https://www.conventionalcommits.org) message:
   `feat(ui): …`, `fix(core): …`, `docs: …`. Keep commits small.
6. Open a pull request to `main`; nobody pushes to it directly. It can be merged once the checks
   **CI passed** (everything `pnpm check` runs, plus the builds, on Windows and Linux) and
   **Changeset required** are green. The pull request template has a short checklist.

## The manual

This manual lives in [`docs/manual`](https://github.com/questkeep/questkeep/tree/main/docs/manual)
in the repository, so a change and the pages that describe it go in the same pull request; every
page has a **Suggest a change to this page** link at the bottom. Preview it with
`pnpm --filter questkeep-manual dev`. The site shows the latest release: a merged change appears
there with the next release, which also means pages on `main` describe what is coming, not what
is out.

## Conventions

**Rust**

- No `unwrap()`/`expect()` outside tests (clippy enforces it). Errors are `CoreError` with
  messages a user can read.
- Log with `tracing`. The core stays synchronous (threads, not async).
- Schema changes: append a step to `db/migrations.rs`; never edit a released step.
- Changed a type the UI uses? Run `cargo test` to regenerate `ui/src/bindings` and commit both.
- Logic ported from [Playnite](https://github.com/JosefNemec/Playnite) is re-implemented, never
  copied, and marked with a comment (see `THIRD_PARTY_NOTICES.md`).

**UI**

- No literal colors or sizes outside `ui/src/theme.css` and the built-in themes in
  `ui/src/themes/`: everything is a `--qk-*` variable, so themes can change it.
- Buttons have labels (visible or accessible), and every action has a keyboard path.
- Pure logic goes into `ui/src/lib/` with vitest tests.
- Tooltips use `data-tooltip="…"`, never the native `title` attribute.
- Every text goes through the translations in `ui/src/i18n/` (English, German, French, Italian,
  Spanish, Portuguese).
- Check UI changes in the running app, not only in tests: jsdom doesn't do layout.

**Dependencies** are only installed when they are at least two days old (pnpm's
`minimumReleaseAge`, Cargo's `min-publish-age`).

**Decisions** that aren't obvious get a line or two in
[`docs/DECISIONS.md`](https://github.com/questkeep/questkeep/blob/main/docs/DECISIONS.md).

## Translations

Translations live next to the English texts in `ui/src/i18n/*.ts`, one file per area. To fix a
translation, edit the language's object in the right file; a test checks that every language has
every key. To add a language, add it to `ui/src/i18n/index.ts` and to every file.

## Releases

Releases are cut by the maintainer with the manual Release workflow, which turns the pending
changesets into the version and the release notes. The `changeset` command is the
[@questkeep/changeset](https://github.com/questkeep/changeset) package, which the plugin template
and the plugins use too; changes to the tool go to that repository. See
[`docs/RELEASING.md`](https://github.com/questkeep/questkeep/blob/main/docs/RELEASING.md).

## License

By contributing you agree that your contribution is licensed under the
[MIT license](https://github.com/questkeep/questkeep/blob/main/LICENSE).
