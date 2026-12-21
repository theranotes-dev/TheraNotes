# Contributing to TheraNotes

> 繁體中文版：[CONTRIBUTING.zh-TW.md](CONTRIBUTING.zh-TW.md)

Thank you for your interest in TheraNotes, a local-first counseling record system built for mental health practitioners. Bug reports, ideas, documentation improvements and code are all welcome.

By taking part in this project you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## ⚠️ Never submit real client data

TheraNotes handles highly sensitive psychotherapy records. Do not put real client data or any personally identifiable information in issues, pull requests, discussions, screenshots, logs, test data or database files. Use fictional content when you need sample data.

## Ways to take part

| I want to... | Go to |
| --- | --- |
| Ask a question, share an idea, discuss | [GitHub Discussions](https://github.com/theranotes-dev/TheraNotes/discussions) |
| Report a bug | [Issue: Bug report](https://github.com/theranotes-dev/TheraNotes/issues/new?template=bug_report.yml) |
| Request a feature | [Issue: Feature request](https://github.com/theranotes-dev/TheraNotes/issues/new?template=feature_request.yml) |
| Report a security vulnerability | Do not report it in public. Email [contact@theranotes.net](mailto:contact@theranotes.net) |

If this is your first contribution, issues labelled [`good first issue`](https://github.com/theranotes-dev/TheraNotes/labels/good%20first%20issue) are a good place to start.

For larger changes, such as new features or changes to the database schema or architecture, please open an issue or a discussion first so we can agree on the direction before you spend time on it.

Issues and pull requests can be written in Traditional Chinese or English.

## Development setup

TheraNotes is built with [Tauri 2](https://tauri.app/) (Rust) and [SvelteKit](https://svelte.dev/) (Svelte 5, TypeScript) with Tailwind CSS.

You will need:

- [Node.js](https://nodejs.org/) 20 or later
- [Rust](https://www.rust-lang.org/tools/install) stable
- The [Tauri system dependencies](https://tauri.app/start/prerequisites/) for your operating system

```bash
git clone https://github.com/<your-account>/TheraNotes.git
cd TheraNotes
npm install
npm run tauri dev    # run the app in development mode
npm run check        # type check
```

Before opening a pull request, run the same checks CI runs. A pull request can only be merged when the `CI passed` check is green.

```bash
npm run check                                  # type check
npm run lint                                   # lint frontend code (ESLint)
npm run format                                 # format frontend code (Prettier)
npm test                                       # run frontend tests (Vitest)
cd src-tauri
cargo fmt                                      # format Rust code
cargo clippy --all-targets -- -D warnings      # lint Rust code
cargo test                                     # run tests
```

Some Rust tests (forced shutdown during database writes, large attachments) run with small numbers by default. To run them more thoroughly, set `TNDB_CRASH_ITERS` (iterations per test, default 6) and `THERANOTES_ATTACHMENT_TEST_MB` (total size, default 256), or run the **CI** workflow by hand from the Actions tab with **thorough-tests** ticked, which runs them on all three platforms with 100 iterations and 1024 MB. Run it before a release.

New screens take their text from the string files instead of hard-coding it. See [docs/I18N.md](../docs/I18N.md).

New screens follow the design canvas and use the design system's components; Tailwind is only for the 1.x screens. See [docs/UI.md](../docs/UI.md) for the app shell, routes and shared components.

Frontend tests live next to the file they test and are named `*.test.ts`. `src/lib/utils/tagUtils.test.ts` is an example for a plain function, and `src/lib/components/Tab.test.ts` for a component. Use made-up data in tests.

ESLint reports some existing issues in the current screens as warnings. They do not block a pull request, but please do not add new ones.

Version numbers are updated by release-please. Do not change them by hand.

## Pull request workflow

### Which branch to target

| Branch | Purpose | Open your pull request here when |
| --- | --- | --- |
| `main` | The current stable line (1.6.x) | Fixing a bug in the current version, documentation, CI |
| `next` | Development of 2.0, released as `2.0.0-alpha.N` and `2.0.0-beta.N` pre-releases | Working on 2.0 features and UI, that is, issues in the 2.0.0-alpha, 2.0.0-beta or 2.0.0 milestones |

If you are unsure, ask in the issue. Where the steps below say `main`, use `next` for 2.0 work.

### Steps

1. Fork the repository and create a branch from `main`, for example `fix/calendar-refresh`.
2. Make your change and test it locally.
3. Sign off every commit (see DCO below) and follow Conventional Commits for commit messages.
4. Push to your fork, open a pull request against `main` and fill in the template.
5. The pull request is merged once the automated checks pass and the maintainer approves it.

Please keep each pull request focused on one thing. It makes review much easier.

### Commit messages and PR titles: Conventional Commits

We use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/), and the changelog and version numbers are generated from them.

```
<type>(<optional scope>): <short description>
```

| Type | Use for | Version effect |
| --- | --- | --- |
| `feat` | A new feature | Minor (1.6.6 to 1.7.0) |
| `fix` | A bug fix | Patch (1.6.6 to 1.6.7) |
| `docs` | Documentation | None |
| `refactor` | Refactoring with no behaviour change | None |
| `perf` | Performance improvement | Patch |
| `test` | Tests | None |
| `build`, `ci`, `chore` | Build, CI, housekeeping | None |

Mark a breaking change with `!` after the type (for example `feat!: change the database format`) or with a `BREAKING CHANGE: description` footer. This bumps the major version.

Examples:

```
feat(calendar): add week view
fix: restore Chinese fonts in PDF export
docs: update installation guide
```

The description can be in Chinese or English. Pull requests are squash merged and **the PR title becomes the commit message on `main`**, so the PR title must follow this format too. CI checks it.

### DCO: sign off your commits

This project uses the [Developer Certificate of Origin (DCO) 1.1](https://developercertificate.org/). There is no Contributor License Agreement (CLA) to sign. The DCO is a short statement that you have the right to submit your contribution and agree to release it under the project's license.

You certify it by adding a `Signed-off-by` line to every commit message. The `-s` flag does this for you:

```bash
git commit -s -m "fix: calendar does not refresh"
```

The message will end with:

```
Signed-off-by: Your Name <you@example.com>
```

The name and email come from your git configuration (`git config user.name`, `git config user.email`). You can use your GitHub `noreply` address if you prefer not to publish a personal email.

If you forgot to sign off:

```bash
git commit --amend -s --no-edit          # the last commit only
git rebase --signoff main                # every commit on your branch
git push --force-with-lease
```

CI checks that every commit in a pull request is signed off.

### Database changes and data migration

Users' counseling records are the most important thing TheraNotes holds. Any change to the database schema or data format must include a migration that preserves existing data when users upgrade, and the pull request should explain how you tested the upgrade.

Every schema version has a fixture database, and CI upgrades each one to the latest schema and compares the contents. A new migration must come with a fixture for the new version. See [src-tauri/tests/fixtures/README.md](../src-tauri/tests/fixtures/README.md).

### Dependencies and the Tauri version

Dependabot opens dependency update pull requests every week. Tauri is the exception: the `@tauri-apps/*` packages in `package.json` and `tauri`, `tauri-build` and `tauri-plugin-*` in `src-tauri/Cargo.toml` must be on the same major and minor version, or `tauri build` fails. Both sides are pinned to one minor version with `~`, and Dependabot only updates patch versions.

To move to a new Tauri minor version, change both sides in one pull request:

```bash
# 1. Change the ~ versions in package.json and src-tauri/Cargo.toml to the new minor version
npm install
cd src-tauri && cargo update tauri tauri-build tauri-plugin-shell tauri-plugin-opener tauri-plugin-process tauri-plugin-dialog
# 2. Check that it builds, then run the app and test it
npm run tauri build
```

## Releases

Versions follow [Semantic Versioning](https://semver.org/). [release-please](https://github.com/googleapis/release-please) opens a release pull request automatically from the commits on `main` (stable releases) and `next` (2.0 pre-releases), with the new version number and changelog. After the maintainer merges it, the installers are built automatically and published once the maintainer approves. Contributors do not need to edit version numbers or the changelog by hand. The full process is described in [docs/RELEASING.md](../docs/RELEASING.md) (Traditional Chinese).

## License

TheraNotes is released under the [GNU General Public License, version 3 or (at your option) any later version](../LICENSE) (SPDX: `GPL-3.0-or-later`). Your contributions are licensed under the same terms.

## Governance

See [GOVERNANCE.md](GOVERNANCE.md) for how decisions are made.
