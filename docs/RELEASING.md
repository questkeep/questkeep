# Releasing Questkeep

Releases are cut from a manual GitHub Actions run. Versions come from git tags and from
**changesets**: small markdown files that each pull request adds to `.changeset/`.

## Changesets

```md
---
bump: minor   # major | minor | patch
type: feat    # breaking | security | feat | improve | perf | fix
plugins: [store]   # optional: store, extension, theme or all; for plugin authors
---
Add Epic, GOG and Xbox providers.
```

```sh
pnpm changeset add <major|minor|patch> <type> "<summary>" [--plugins <kinds>] [--slug <words>]   # creates .changeset/<yyyyMMddHHmmss>-<slug>.md
pnpm changeset status                                 # current version, pending files, next version
```

- Add one per user-visible change, written as `.changeset/README.md` describes (wording, and
  updating pending changesets a later change makes outdated). Docs/CI-only changes need none.
- The **Changeset required** check (`changeset.yml`) fails a pull request that changes code without
  adding or editing a changeset. Not needed for changes to `docs/`, `.github/`, markdown files or
  `mise.toml` only, for Dependabot's pull requests (dependency updates stay out of the notes),
  and for pull requests with the `no changeset` label (refactoring, tests, build scripts: nothing
  users notice). Setting the label re-runs only that check.
- **Release notes**: the changes for players grouped by `type` (breaking, security, features,
  improvements, performance, fixes), then "🧩 For plugin authors" with the changesets that have
  `plugins`, grouped the same way and tagged `[Store]`, `[Extension]`, `[Theme]`. The tool
  knows nothing of plugins: `plugins` and that part come from this repository's extension,
  `scripts/release/changeset-plugins.mjs` (listed under `extensions` in `.changeset/config.json`,
  tested by `scripts/release/changeset-plugins.test.mjs`). Each bullet
  ends with the pull requests that added or changed its file (or the commit, outside a pull
  request), following renames, and the authors' GitHub logins. The `prepare` job gets them from
  the full git history and GitHub's API with the workflow token (`pull-requests: read`); a local
  `pnpm changeset notes` without `GITHUB_TOKEN` names commits and git names instead.
- **Current version** = the highest `vX.Y.Z` git tag (no tag means `0.0.0`).
- **Next version** = current bumped by the highest pending bump. Pre-1.0 is plain semver: `major`
  on 0.x gives 1.0.0, `minor` gives 0.(x+1).0.
- No pending changesets means nothing to release; the workflow ends successfully with a notice.
- The `changeset` command is the [@questkeep/changeset](https://github.com/questkeep/changeset)
  package (a root dev dependency, shared with the plugins). `.changeset/config.json` lists the
  files `version --write` puts the version into: `tauri.conf.json`, `ui/package.json`, the Cargo
  manifests and lock file, and the `docs/ROADMAP.md` heading. `pnpm check` runs
  `pnpm changeset check` (changeset names, headers including `type`, and the config). Changes to the tool itself go to that
  repository; update the dependency here to use a new release.
- Because the repository has no tag yet, the very first release computes from `0.0.0`
  (`minor` gives 0.1.0, `patch` gives 0.0.1). To start somewhere else, push a tag first
  (`git tag v0.1.0 && git push origin v0.1.0`).

## Cutting a release

1. Make sure `main` is green and contains the changesets you want to ship.
2. GitHub, Actions, **Release**, **Run workflow** on `main`. Tick **dry_run** to compute the
   version, render the notes (see the run summary) and build the installers without committing,
   tagging or publishing anything. A dry run may run from any branch; a real release only from `main`.
   A dry run on `main` also signs the updater bundles and shows `latest.json` in the run summary;
   from other branches the `sign` job is skipped (they never get the signing key).
3. The workflow:
   1. `prepare` computes current/next version and the notes. No changesets: stop.
   2. `build` (Windows, Ubuntu 22.04) writes the version into `src-tauri/tauri.conf.json`,
      `Cargo.toml` (workspace version both crates inherit), `ui/package.json` and the two crate
      entries in `Cargo.lock` (the release commit also sets the crates' version in the example
      store's own lockfile, `scripts/release/example-lock.mjs`), builds `qk` (`node scripts/build-cli.mjs --archive <version>`: into
      `src-tauri/binaries/` for the bundle, plus `qk_X.Y.Z_windows_x64.zip` / `qk_X.Y.Z_linux_x86_64.tar.gz` with
      the license files for portable and AppImage users), then runs `pnpm tauri build` with
      `src-tauri/tauri.cli-<os>.conf.json` (Windows: `<install>\bin\qk.exe`, put on the user's PATH by
      `windows/hooks.nsh`; Linux deb/rpm: `/usr/bin/qk`). Bundles: NSIS `.exe`, `.msi` and the
      portable exe (`Questkeep_X.Y.Z_x64_portable.exe`, a copy of `target/release/questkeep.exe`)
      for Windows; `.AppImage`, `.deb` and `.rpm` for Linux. The Windows build also uploads
      `questkeep.pdb` and `qk.pdb` (debug symbols for crash dumps: the release profile writes line
      tables into them, the exes stay without debug info); they are release assets, not part of
      the installers. The build runs **without** the signing key.
   3. `sign` (only on `main`, in the `release` Environment) downloads the bundles and runs
      `tauri signer sign --app-version X.Y.Z` on each updater bundle (NSIS `-setup.exe`, `.msi`,
      `.AppImage`, `.deb`, `.rpm`). That one step is the only one with `TAURI_SIGNING_PRIVATE_KEY`
      and its password in its `env`; it writes the `.sig` files, and the next step builds
      `latest.json` from them (`scripts/release/latest-json.mjs`). It uploads the `.sig` files and
      `latest.json` as the `signatures` artifact.
      `latest.json` gets one entry per package type (`windows-x86_64-nsis`, `-msi`,
      `linux-x86_64-appimage`, `-deb`, `-rpm`) and the plain `windows-x86_64` / `linux-x86_64`
      keys (NSIS, AppImage) for older versions. The portable exe has no entry: a copy that isn't
      installed (Windows: no installer registry entry or `uninstall.exe` for its folder) links to
      the release page instead of updating. The release notes get a "Portable use" and a
      "Command line (qk)" note. A local `pnpm build` leaves `qk` out; to bundle it, run
      `node scripts/build-cli.mjs` and add `--config src-tauri/tauri.cli-windows.conf.json`.
   4. `release` (not on dry runs) fails if `main` moved during the build, then commits
      `chore(release): vX.Y.Z` (version files, deleted changesets, and `docs/ROADMAP.md` with
      "Done in the next release" renamed to "Done in vX.Y") as the release app's bot user,
      pushes it and the annotated tag `vX.Y.Z` with the app's token, and runs `gh release create`
      with the notes and every asset: the bundles and PDBs from `build`, the `.sig` files and
      `latest.json` from `sign`, also as the app. The workflow token of this job is read-only;
      only the commit step (to look up the bot user) and the `gh release` step get the app's
      token as `GH_TOKEN`.
4. Only one release runs at a time (`concurrency: release`). If the `release` job fails after the
   tag was pushed, re-run the failed job: it detects the existing tag and only publishes the
   release (uploading with `--clobber` if the release already exists).

`main` requires pull requests; the release commit is the one direct push, made by the release
GitHub App that the `main` ruleset lets bypass (setup below). Without the app configured, the
`release` job fails at its first step, before anything is tagged or published. Because the push
uses the app's token and not `GITHUB_TOKEN`, CI runs on the release commit, and the GitHub release
starts workflows that listen to `release` events; nothing loops, as the Release workflow only
starts by hand.

## Auto-update signing setup (one time)

The app updates itself through `tauri-plugin-updater`: it reads
`https://github.com/questkeep/questkeep/releases/latest/download/latest.json` and verifies the
installer signature against the public key in `src-tauri/tauri.conf.json`. You generate the key:

1. Generate a key pair (pick a password or leave it empty):

   ```sh
   pnpm tauri signer generate -w ~/.tauri/questkeep.key
   ```

   This writes the private key to `~/.tauri/questkeep.key` and the public key to
   `~/.tauri/questkeep.key.pub`. **Never commit the private key; back it up.** If it is lost, installed
   apps can never verify a new key and users must reinstall manually.
2. Create the `release` Environment (it keeps the key away from other branches and from the build):
   1. GitHub, Settings, Environments, **New environment**, name `release`.
   2. **Deployment branches and tags**: **Selected branches and tags**, add the rule `main` (branch).
      No other branch or tag.
   3. Under **Environment secrets** add:
      - `TAURI_SIGNING_PRIVATE_KEY`: the **content** of `~/.tauri/questkeep.key`
      - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: the password (empty string if none)
   4. If these two exist as **repository** secrets (Settings, Secrets and variables, Actions,
      Repository secrets), delete them there. Repository secrets reach every job of every branch,
      so the Environment's branch rule only protects the key once it lives in the Environment alone.
3. Paste the content of `~/.tauri/questkeep.key.pub` as `plugins.updater.pubkey` in
   `src-tauri/tauri.conf.json` (it currently holds a `REPLACE_WITH_PUBLIC_KEY...` placeholder) and
   commit it.

Create the Environment before the first run on `main`: GitHub creates a missing Environment named
in a workflow on the fly, without a branch rule.

Without the secrets the workflow still works: `sign` warns and signs nothing, and the release is
published without `latest.json`, so it does not auto-update installed apps. With the secrets set
but the placeholder public key still in place, `sign` fails on purpose.

Why a separate job: the build runs every build script and proc macro of several hundred crates and
the JS packages; none of them should be able to read the key. The `sign` job installs only the
root package (the Tauri CLI) from the lockfile, without cache, and passes the key to the one step
that runs `tauri signer sign`. A dry run from a branch cannot get the key: the job is skipped, and
a branch that edits the workflow to run it anyway fails on the Environment's branch rule.

## Release app and main ruleset (one time)

The `release` job pushes to `main` as a GitHub App, the only actor allowed past the ruleset that
requires pull requests. Its key lives in the `release` Environment, so only a job on `main` can use
it.

1. Create the app under the organization (org Settings, Developer settings, GitHub Apps, **New
   GitHub App**), e.g. `questkeep-release`:
   - Homepage URL: the repository. No callback URL, no user authorization, **Webhook** inactive.
   - Repository permissions: **Contents: Read and write** only (Metadata is added by itself). No
     Workflows permission: the release commit never touches `.github/workflows`.
   - Installable **Only on this account**.
2. On the app's page note the **Client ID** (or App ID) and **Generate a private key** (`.pem`).
3. **Install App** on the organization, **Only select repositories**: `questkeep/questkeep`.
4. In the `release` Environment add the variable `RELEASE_APP_ID` (the Client ID or App ID) and the
   secret `RELEASE_APP_PRIVATE_KEY` (the whole `.pem` content). Not as repository secrets. A lost
   key is no problem: generate a new one on the app's page.
5. Repository Settings, Rules, Rulesets, **New branch ruleset** `main`, Active, targeting the
   default branch: bypass list the app (**Always allow**); rules **Restrict deletions**, **Block
   force pushes**, **Require a pull request before merging** with 0 required approvals (you cannot
   approve your own), and **Require status checks to pass** with two checks: **CI passed** (the
   `ci-passed` job of `ci.yml`, which fails unless every other CI job succeeded) and **Changeset
   required** (`changeset.yml`). They only show up in the picker after they ran once. A new CI job
   goes into `ci-passed`'s `needs`, not into the ruleset.

The job asks for a token with only `contents: write` on this repository, so even a leaked token of
a run cannot change workflows or other repositories, and it expires after an hour.

## The manual on questkeep.github.io

The manual (`docs/manual`, VitePress) is published to https://questkeep.github.io by
`.github/workflows/docs.yml` into the
[questkeep/questkeep.github.io](https://github.com/questkeep/questkeep.github.io) repository. The
site always shows the **latest release**, at the root (`/user/Stores`); the top bar names it. `main`
is not published: its pages are readable in `docs/manual` on GitHub.

- **A release** publishes itself: the release app pushes the tag `vX.Y.Z`, and a push by an app
  starts workflows, so the Release workflow needs no docs step. A tag older than the newest release
  is refused, so a re-run can't bring back older pages.
- **A fix to the released pages** (a typo, a wrong setting name) waits for the next release, or:
  create the branch `release-docs` from the release tag (`git switch -C release-docs vX.Y.Z`),
  cherry-pick or make the fix, push it, then **Actions → Docs → Run workflow** with "Use workflow
  from: release-docs". The top bar still names the release the branch was made from. Delete the
  branch afterwards, or reset it the next time.
- **Before the first release with a manual** (v0.9.0 has none), run the workflow once from `main`.

`scripts/docs/publish.mjs` replaces everything in the site repository except its `README.md`,
`.nojekyll` and `CNAME`.

The build job has no key. The publish job runs in the `docs` Environment and pushes as the docs
GitHub App, which can write to the site repository only. Setup (one time):

1. Create the app under the organization (like the release app): Webhook inactive, **Contents:
   Read and write** only, installed **only on `questkeep/questkeep.github.io`**.
2. Create the `docs` Environment: deployment branches and tags `main` and `release-docs`
   (branches) and `v*` (tag); variable `DOCS_APP_ID` (Client ID or App ID), secret `DOCS_APP_PRIVATE_KEY` (the `.pem`).
3. In `questkeep.github.io`, Settings, Pages: deploy from the branch `main`, folder `/`.

## Builds without the key

`bundle.createUpdaterArtifacts` is `false` in `tauri.conf.json`, so `pnpm build`, CI and the
release build work without the private key. Tauri 2's updater bundles are the installers and
packages themselves, so the release signs them afterwards (`sign` job) instead of building with
updater artifacts on. To sign a local build by hand: `pnpm tauri signer sign --app-version X.Y.Z
<bundle>` with `TAURI_SIGNING_PRIVATE_KEY` (and its password) set. Dev builds (`pnpm dev`) are not
affected. The update commands return "no update" in debug builds.

Dev builds (`pnpm dev`, `scripts/dev-hidden.ps1`) present the version the pending changesets will
release (`pnpm changeset dev-version`) instead of the released one, so plugins
that need the next version install and load. Set `QUESTKEEP_APP_VERSION` yourself to override it.

## Update commands (for the UI)

- `check_update() -> Option<UpdateInfo>` where
  `UpdateInfo { version: string, notes: string | null, date: string | null, manual: boolean }`
  (`manual`: a downloaded copy; `install_update` opens the release page instead) (`date` is RFC 3339).
  Rejects with a user-readable string if the endpoint or signature setup is broken.
- `install_update() -> ()` downloads, installs and restarts the app (on Windows the installer runs
  in passive mode). It returns normally only when there was no newer release.
