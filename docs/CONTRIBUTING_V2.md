# Working on 2.0: contributor guide

> 繁體中文版：[CONTRIBUTING_V2.zh-TW.md](CONTRIBUTING_V2.zh-TW.md)

This guide is for people who want to help build TheraNotes 2.0: how the work is split, which issues you can claim and how, and which designs and rules to read before you start. For the general workflow (branches, commit messages, DCO), see the [contributing guide](../.github/CONTRIBUTING.md).

**Never put real client data in issues, pull requests, screenshots or test data.** Use made-up content when you need examples.

## What 2.0 is

2.0 is a redesign of the whole interface, together with a new way of storing data:

- A new interface with a sidebar (Today, Clients, Calendar, Settings). The app opens on Today.
- The database becomes a single encrypted `.tndb` file, and attachments and drafts are encrypted inside it. Older data is backed up automatically before it is upgraded.
- Interface text comes from string files, so the app can switch between Traditional Chinese and English.

2.0 is developed on the `next` branch and released as `2.0.0-alpha.N` and `2.0.0-beta.N` pre-releases before `2.0.0`. Open every 2.0 pull request against `next`.

## Two stages: foundation and interface

| Stage | Milestone | What it covers | Who works on it |
| --- | --- | --- | --- |
| Foundation | [2.0.0-alpha](https://github.com/theranotes-dev/TheraNotes/milestone/1) | Database format, data migration, encryption, backups, export, the i18n setup, the app shell and shared components | Done; the maintainer handles follow-up fixes |
| Interface | [2.0.0-beta](https://github.com/theranotes-dev/TheraNotes/milestone/2) | Rebuilding each screen on the new design, such as the calendar, settings, empty states and keyboard shortcuts | Open to contributors |

The foundation touches users' existing data, so the maintainer looks after it. Interface work builds on top of it: the database commands, routes and shared components are already there, so a screen usually only needs frontend changes.

Finished screens make good examples: Today (#66), the client page and record editor (#68), the new and edit client forms (#69), and sign-in and first-run setup (#76).

## Claiming an issue

1. **Find an issue you can claim**: one labelled [`help wanted`](https://github.com/theranotes-dev/TheraNotes/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22) with no assignee. If an issue starts with "尚未開放認領" (not open to claim yet), please wait.
2. **Comment to claim it**: say you would like to work on it and briefly how you plan to do it. For a large screen you can suggest splitting it into several pull requests.
3. **Wait to be assigned**: start once the maintainer has assigned you, so two people do not work on the same thing. Claim one issue at a time.
4. **Open a draft pull request early**: within a week of starting, open a draft pull request against `next`, so others can see your progress and discuss the direction early.
5. **When you are done**: mark the pull request ready for review, give it a Conventional Commits title (for example `feat(calendar): add the week view`) and write `Closes #<number>` in the description.
6. **If you cannot finish**: that is fine. Leave a comment on the issue and the maintainer will unassign you so someone else can pick it up. If there is no progress and no reply for two weeks, the maintainer may unassign you.

If you have a question, ask in the issue or in [GitHub Discussions](https://github.com/theranotes-dev/TheraNotes/discussions).

## Designs

Every 2.0 screen is drawn on the maintainer's design canvas, and each screen has a number (for example A0 for the sidebar and A8 for sign-in). Issues and [docs/UI.md](https://github.com/theranotes-dev/TheraNotes/blob/next/docs/UI.md) use these numbers to point to the screen. The canvas is not public: once you are assigned, ask the maintainer in the issue for the designs you need.

- **The screens and wording in the designs have been reviewed by the maintainer. Build them as drawn and do not rewrite the text.** If you think something could be better, raise it in the issue and change it once agreed.
- **Keep every existing feature.** The new interface changes how things look and work, but everything 1.x can do, 2.0 must still do.
- **For states the designs do not show** (errors, very large amounts of data), keep the current 1.x behaviour and describe what you did in the pull request.
- Where a screen behaves differently from the current app, the issue says so under "要做的事" (what to do). Ask in the issue if you are unsure.

## Read before you start

These documents are on the `next` branch:

- [docs/UI.md](https://github.com/theranotes-dev/TheraNotes/blob/next/docs/UI.md): the app shell and routes, where page files live, the shared components (`Button`, `Dialog`, `showToast()`, `Alert`, `Loader` and others) and how to use the design system's styles.
- [docs/I18N.md](https://github.com/theranotes-dev/TheraNotes/blob/next/docs/I18N.md): all interface text comes from string files, and the house style for Traditional Chinese.
- [Development setup in the contributing guide](../.github/CONTRIBUTING.md#development-setup): installing, running the app and the checks to run before a pull request.

A few rules that come up often:

- New screens use the design system's `tn-` classes and token variables, not Tailwind. Do not edit the files in `src/lib/design/` by hand.
- Add text to `zh-TW.json` first. You are welcome to add the English too, but the maintainer reviews every translation before a release.
- Every screen must work with the keyboard alone. Red is only for actions that cannot be undone.
- Put rules such as filtering, sorting and scheduling in plain functions with tests, and name those test files `name.logic.test.ts`.

## Before you open a pull request

- [ ] The pull request targets `next`, its title follows Conventional Commits, and every commit has a `Signed-off-by` line.
- [ ] `npm run check`, `npm run lint` and `npm test` pass; if you changed Rust code, so do `cargo clippy` and `cargo test`.
- [ ] The screen and its wording match the design.
- [ ] No interface text is hard-coded.
- [ ] The description includes screenshots made with made-up data only.
- [ ] The description lists what you tested and what you did not.
