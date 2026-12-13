<!-- What does this change and why? Link the issue it fixes ("Fixes #123"), if there is one. -->

## Checklist

- [ ] A changeset for anything users will notice (`pnpm changeset add …`, see `.changeset/README.md`), or the `no changeset` label if nothing is user-visible
- [ ] Tests for the change; `pnpm check` passes
- [ ] Changed Rust types the UI uses: `ui/src/bindings` regenerated (`cargo test`) and committed
- [ ] A new library feature or option also works in `qk` and `qk mcp` (see AGENTS.md, "Command line and MCP")
- [ ] UI changes checked in the running app, with a screenshot here
- [ ] Manual pages (`docs/manual`) that describe what changed are updated in this pull request
