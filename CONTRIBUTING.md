# Contributing to Questkeep

Thanks for wanting to help! Bug reports, ideas and pull requests are welcome. The full guide is the
wiki's [Contributing](https://github.com/questkeep/questkeep/wiki/Contributing) page; in short:

- **Bugs and ideas:** open an [issue](https://github.com/questkeep/questkeep/issues/new/choose).
  Questions and open-ended ideas fit [Discussions](https://github.com/questkeep/questkeep/discussions)
  better. Security problems go to a [private report](https://github.com/questkeep/questkeep/security/advisories/new),
  never a public issue (see [SECURITY.md](https://github.com/questkeep/.github/blob/main/SECURITY.md)).
- **Set up:** [Building from source](https://github.com/questkeep/questkeep/wiki/Building-From-Source)
  (`mise install`, `pnpm install`, `pnpm dev`).
- **Every change goes through a pull request** to `main`, which needs two checks: **CI passed**
  (formatting, lints, tests and builds on Windows and Linux) and **Changeset required**.
- **Before you push:** run `pnpm check`; CI runs the same steps.
- **Changesets:** anything users will notice gets one:
  `pnpm changeset add <major|minor|patch> <type> "summary" --slug <words>`. The rules and the
  types are in [`.changeset/README.md`](.changeset/README.md). A pull request that changes code
  without a user-visible effect (refactoring, tests, build scripts) gets the `no changeset` label
  instead; docs, workflows and markdown need neither.
- **Commits:** [Conventional Commits](https://www.conventionalcommits.org) (`feat(ui): …`,
  `fix(core): …`, `docs: …`), small.
- **Conventions:** [`docs/CONVENTIONS.md`](docs/CONVENTIONS.md) has the rules for security, memory
  and speed; [`AGENTS.md`](AGENTS.md) has the commands, the module map and the rest, for people and
  coding agents alike.

By contributing you agree that your contribution is licensed under the [MIT license](LICENSE).
