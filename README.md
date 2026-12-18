<div align="center">

<img src="static/logo.png" alt="TheraNotes logo" width="120">

# TheraNotes

**Session notes for counseling practitioners, stored only on your computer.**

Secure. Local first. Open source and free forever.

[![Version](https://img.shields.io/github/v/release/theranotes-dev/TheraNotes?label=version&color=blue)](https://github.com/theranotes-dev/TheraNotes/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-green.svg)](LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-2.0-brightgreen.svg)](https://tauri.app/)
[![Svelte](https://img.shields.io/badge/Svelte-5.0-orange.svg)](https://svelte.dev/)

[Website](https://theranotes.net/en/) • [Download](https://theranotes.net/en/TheraNotesDownload) • [Roadmap](https://theranotes.net/en/roadmap) • [Discussions](https://github.com/theranotes-dev/TheraNotes/discussions) • [Sponsor](https://portaly.cc/TheraNotes/support)

**English** | [繁體中文](README.zh-TW.md)

</div>

---

## About

TheraNotes is a desktop app for counselors, psychologists and other helping professionals to manage cases and write session notes. Everything is kept in an encrypted database on your own computer. No account, no cloud.

> The interface is currently in Traditional Chinese only. An English interface is planned for version 2.0.

| Case overview | Tabbed workspace | Session export |
| --- | --- | --- |
| ![Case overview](docs/screenshots/case-overview.png) | ![Tabbed workspace](docs/screenshots/case-tabs.png) | ![Session export](docs/screenshots/session-export.png) |

### Why it exists

> Hi, I'm Ori_Lee, the developer of TheraNotes.
>
> I started building it as a counseling psychology intern in the third year of my master's program. As my caseload grew, I could no longer keep every client's situation in my head. That wears the helper down, it hurts the client's right to an effective session, and it makes learning feel futile.
>
> I first tried Google Sheets, but cloud storage is a security risk. I moved to Excel and found it a poor fit for long text. So TheraNotes was born: a local-first case management system that takes data security seriously.

TheraNotes was built by one counseling practitioner and is now maintained together with its community.

---

## Features

- **Security first**: a SQLCipher (AES-256) encrypted database, protected by a password you set on first launch.
- **Local first**: works fully offline. Your records never leave your computer.
- **Open source and free forever**: released under GPL-3.0-or-later, with every feature available at no cost.
- **Case management**: basic details, risk level and reporting status, case status, regular session times, tags, and up to three attachments per case.
- **Customizable database**: choose which of the 41 case fields appear in your forms.
- **Session notes**: session content, assessment, follow-up plan and private practitioner notes, with a structured default template.
- **Tabbed workspace**: open several cases at once, like browser tabs.
- **Calendar view**: see cases laid out by their regular session times.
- **Search and sort**: search by name, code, status, ID or tag, and sort by next session, creation date or name.
- **Export**: export case records and selected sessions to PDF, Word or plain text.
- **Backup and restore**: manual and scheduled automatic backups.
- **Autosave**: form drafts are saved automatically and can be recovered after an unexpected close.
- **Keyboard shortcuts**: `Ctrl + S` to save, `Alt + 1` for the overview, `Alt + N` for a new case, `Alt + F` to search, `F1` for help.

Planned: an English interface, a statistics dashboard, and a note template library. See the [roadmap](https://theranotes.net/en/roadmap).

---

## Download

### Windows

Windows 10 or 11 (64-bit).

- **[Microsoft Store](https://get.microsoft.com/installer/download/9NMC2R1T4QBX)** (recommended): installs and updates automatically.
- **[GitHub Releases](https://github.com/theranotes-dev/TheraNotes/releases/latest)**: download `TheraNotes_x.x.x_x64-setup.exe`. This build does not update itself, so new versions need to be downloaded manually.

### macOS (beta)

Download the build for your Mac's chip from [GitHub Releases](https://github.com/theranotes-dev/TheraNotes/releases/latest): `aarch64` for Apple silicon, `x86_64` (or `x64`) for Intel.

TheraNotes is not yet signed with an Apple certificate, so macOS blocks it on first launch. The [download page](https://theranotes.net/en/TheraNotesDownload) explains how to allow it. PDF export does not work on macOS yet.

### First launch

On first launch you set a database password. **Keep it safe. A lost password cannot be recovered.**

With the Windows installer, data is stored in `%APPDATA%\com.orilee.theranotes\` by default. You can view and change the location in Settings. Turn on automatic backups, or copy `TheraNotes.db` to a safe place regularly.

---

## Tech stack

- **Frontend**: SvelteKit 2 + Svelte 5, TypeScript, Tailwind CSS 3, Vite 6
- **Desktop shell**: Tauri 2 (Rust 2021)
- **Database**: SQLite with SQLCipher encryption

## Building from source

You need [Node.js](https://nodejs.org/) 20 or later, stable [Rust](https://www.rust-lang.org/tools/install), and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your operating system.

```bash
git clone https://github.com/theranotes-dev/TheraNotes.git
cd TheraNotes
npm install
npm run tauri dev      # run the development build
npm run check          # type check
npm run tauri build    # build installers
```

To run the database migration tests, run `cargo test --lib` inside `src-tauri`.

### OpenSSL on Windows

Database encryption uses SQLCipher, which needs OpenSSL 3 (64-bit) on Windows. The OpenSSL DLLs are not kept in the repository, so prepare them before building:

1. Install the full Win64 build of OpenSSL 3 (for example `choco install openssl`, or the non-Light [Win64 OpenSSL](https://slproweb.com/products/Win32OpenSSL.html) installer).
2. Set the `OPENSSL_DIR` environment variable to the install path, for example `C:\Program Files\OpenSSL-Win64`. If the build cannot find `libcrypto.lib`, also set `OPENSSL_LIB_DIR` to the full path of `lib\VC\x64\MD`.
3. Copy `libcrypto-3-x64.dll` and `libssl-3-x64.dll` from the `bin` folder of the install path into `src-tauri/`. They are bundled into the installer and are listed in `.gitignore`.

macOS and Linux do not need this step. Release installers are built by GitHub Actions; see [.github/workflows/build.yml](.github/workflows/build.yml). The Microsoft Store package (MSIX) is produced by the same workflow; see [docs/MICROSOFT_STORE.md](docs/MICROSOFT_STORE.md) (Traditional Chinese).

---

## Contributing

Bug reports, ideas and code contributions are welcome.

- Questions and ideas: [GitHub Discussions](https://github.com/theranotes-dev/TheraNotes/discussions)
- Bug reports and feature requests: [GitHub Issues](https://github.com/theranotes-dev/TheraNotes/issues)
- Before contributing code, please read the [contributing guide](.github/CONTRIBUTING.en.md) and the [code of conduct](.github/CODE_OF_CONDUCT.en.md). See [GOVERNANCE.md](.github/GOVERNANCE.md) for how decisions are made.
- Please do not report security vulnerabilities in public. Email [contact@theranotes.net](mailto:contact@theranotes.net) instead.

**Never include real client data in issues, pull requests, screenshots or test data.**

## Support the project

TheraNotes started as a one-person project and is free forever. If it helps you, you are welcome to recommend it to colleagues, report problems, or [sponsor the project](https://portaly.cc/TheraNotes/support). Every sponsor, and every contributor who submits a pull request, gets a star in the [Contributor Universe](https://theranotes.net/en/Contributor/Contributor).

---

## License

Copyright © 2025 Ori_Lee and TheraNotes contributors

TheraNotes is free software, released under the [GNU General Public License, version 3 or (at your option) any later version](LICENSE) (SPDX: `GPL-3.0-or-later`). You may use, study, modify and redistribute it. If you distribute a modified version, you must release it under the same terms and make the source available. The software comes with no warranty. See the license text for details.

The TheraNotes name and logo identify this project. If you distribute a modified version, please make clear that it differs from the official release.

Third-party components and their licenses are listed in [THIRD_PARTY_NOTICES.md](docs/THIRD_PARTY_NOTICES.md).

## Acknowledgements

Thank you to every practitioner who uses TheraNotes. Your feedback keeps the project improving. Special thanks to [Tauri](https://tauri.app/), [Svelte](https://svelte.dev/) and [SQLCipher](https://www.zetetic.net/sqlcipher/).

Release history is in [CHANGELOG.md](CHANGELOG.md). Contact: [contact@theranotes.net](mailto:contact@theranotes.net)

<div align="center">

**Made with ❤️ by Ori_Lee**

</div>
