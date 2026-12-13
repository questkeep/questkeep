# Screenshots for the manual

The manual's screenshots (`docs/manual/images`) show a made-up library, never a real one: no
account names, real games, or local paths with user names. To get that library:

The hidden instance (`scripts/dev-hidden.ps1`) has its own build folder and library under
`target\hidden`, separate from the user's own dev build in `target\debug` (see AGENTS.md); nothing
here touches the latter.

1. Fill an empty data folder with the demo library (35 games in eight stores, two apps, a few
   years of play sessions, metadata, statuses, scores, categories, one automatic category and
   two uncombined duplicates for the combine dialog):

   ```powershell
   $env:CARGO_TARGET_DIR = "target\hidden"   # keeps the user's target\debug untouched
   cargo run -p questkeep-core --example demo_library -- target\hidden\debug\data
   ```

   `target\hidden\debug\data` is the portable data folder of the hidden build; it must not exist
   yet (it only ever holds demo or test data: delete it to start over).

2. Start the hidden instance in demo mode. `-Demo` implies `-Portable` and keeps sign-ins in
   memory, so the keyring's real accounts never show:

   ```powershell
   scripts/dev-hidden.ps1 -Demo
   ```

3. Once the page is up, draw the artwork (covers, backgrounds, icons) and reload the page:

   ```powershell
   node scripts/demo-art.mjs target\hidden\debug\data
   ```

Screenshots that need the tray icon or native menus (tray popup) need a visible start; only when
the user asked for it, add `-Visible` (`scripts/dev-hidden.ps1 -Demo -Visible`) and let them take the
shot.

Then drive the page through the DevTools protocol (`http://127.0.0.1:9222/json`) with the helpers
in `scripts/cdp.mjs` (`size`, `shot` with a `clip` for single dialogs or panels, `ev`, `click`).
The page's modules can be imported for setup, e.g. `await import('/src/lib/store.ts')` and
`'/src/lib/api.ts'` (scripts, notifications).

Check every shot before committing it: no paths with user names, no account names. Never start a
game from the demo instance: a store's play action would still open the real store.
