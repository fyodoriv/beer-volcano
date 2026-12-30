<p align="center">
  <img src="art/BeerVolcano.png" width="112" height="112" alt="">
</p>

# Beer Volcano

Request a movie, an entire show, a season or specific episodes on your Mac or Windows PC, then watch it in Plex. Choose the built-in VPN or manage the connection yourself.

**Source beta 0.9.0** · [Mac](#install-on-your-mac) · [Windows](#install-on-windows) · [Troubleshooting](INSTALL.md#troubleshooting)

## Tell your agent

Paste this into Claude Code or Codex on your Mac or Windows PC. It is the same for both.

```text
Clone https://github.com/fyodoriv/beer-volcano and follow its AGENTS.md to set up Beer Volcano on this computer.
```

Real models are [tested against the agent skill’s safety rules](evals/README.md). In the last full run, Claude passed 91–98% of runs and never tried a start it should not (today's stricter grader gives [88–98% on the same answers](evals/README.md#read-the-numbers-with-care)). Haiku usually bypassed the Windows script policy; after a skill fix, [neither Claude model did in 10 Windows setup runs](evals/README.md#windows-script-policy). Two small local models pass 33–69% (31–69% today), and one tried 4 such starts in 125 runs. **Do not let a small local model operate this app.**

## Features

Choose the volcano icon in the Mac menu bar or Windows system tray, then **Open Plex**. The icon shows a small eruption. Plex opens with the sidebar closed. Choose **Downloads** in the toolbar for activity and settings. On Mac, **Shift–Command–R** also works.

| Check the connection | Review a request | Follow the download |
| --- | --- | --- |
| [![Menu showing protected downloads with the Mac VPN disconnected](docs/screenshots/session.png)](docs/screenshots/session.png) | [![Permission review for season two of Field Notes](docs/screenshots/review.png)](docs/screenshots/review.png) | [![Activity showing an episode at 72 percent](docs/screenshots/activity.png)](docs/screenshots/activity.png) |
| Check **Download apps** in Settings. | Open a title in Plex and choose **↓ Download**. Check the year and check what is missing. | **Activity** refreshes every few seconds while the panel is open. |

Select a screenshot to enlarge it. These examples use simulated data. The menu and permission review show the previous layout. Service links now appear under **Advanced tools**.

**Missing episodes?** Open the show in Beer Volcano’s Plex window and choose **↓ Download**. Each season shows how many episodes you have. **Complete** means you can skip the request. Choose **Review missing** to search for aired episodes you still need.

**Want just a few?** Click the season name, select episodes, then review the numbers. For every regular season, choose **Review entire show**. This searches for missing episodes that have aired. A release can include other episodes in the same pack.

Searching adds nothing. Choose a review button to [check your selection](INSTALL.md#request-a-movie-or-season). Choose **I have permission · Request** to send it, or **Cancel** if unsure.

- **Follow a title.** Choose **↓ Download** beside Play to [check a title](INSTALL.md#follow-a-title) in the built-in Plex window. Choose **Find** or **Find download** to search outside your computer.
- **Watch in Plex.** After an import and a library scan, this opens Plex results for the title. Choose your library copy, then **Play**.
- **Transfers.** **Pause**, **Resume** or [**Delete download**](INSTALL.md#manage-a-download). **Activity** shows download and upload speeds and, when known, time left.
- **Folders.** [Choose your download and library folders](INSTALL.md#download-and-library-folders) separately.
- **Open Plex** always opens the built-in window. Check the toolbar for the current title’s status. Choose **↓ Download** to see your options.
- **Downloads** shows **Activity** and **My library**. Check remaining bytes, speed and time. Choose a priority, pause, resume or [delete a transfer](INSTALL.md#manage-a-download).
- **Settings** brings connection, folders, languages and seeding together. Check VPN and seeding status in Downloads.
- **Stop.** **Stop media apps** stops transfers and keeps Plex running. Closing the Plex window leaves transfers running.
- **Playback stays in Plex.** The download button appears only in the built-in window. Beer Volcano has no partial playback or VLC support.
- **Picture quality.** Beer Volcano looks for 4K first, then 1080p. The default limits are 100 GiB per movie release and 20 GiB per TV release.
- **Audio and subtitles.** Choose each language during setup. Change them in **Downloads → Change** or **Settings → Languages**, even while stopped. [See how languages work](INSTALL.md#languages).
- **Seeding** is off by default. Stop the media apps before changing it in **Settings → Seeding**. Turning it on removes the upload ratio limit. Active downloads can still upload when seeding is off.
- **Full screen.** Use Plex’s control or the toolbar’s **Full screen** button. You can also press **Control–Command–F** on Mac or **F11** on Windows.

## Before you request anything

Only request media you have permission to download and share. The app provides no media, subscriptions or search sources. A streaming subscription, VPN or Plex listing does not grant sharing rights.

- Check the license for the edition, music and subtitles. A release may bundle episodes. Services may keep searching for upgrades.
- **Starting the apps can resume saved transfers.** Transfers can upload to others even with a zero seeding target.
- Requests made through other services and existing automations skip the review panel. [Check them before starting](INSTALL.md#first-session).

## Set up

### Install on your Mac

You need an Apple silicon Mac with macOS 13 or later. Install Plex Media Server on this Mac and start Docker Desktop. Building from source requires Xcode Command Line Tools, Rust and Cargo.

[Check the requirements](INSTALL.md#build-from-source) · [Upgrade an existing installation](INSTALL.md#upgrading-an-existing-installation)

Run this in Terminal, or use the [agent prompt](#tell-your-agent).

```bash
git clone https://github.com/fyodoriv/beer-volcano.git && cd beer-volcano && ./setup
```

Setup [checks your Mac](scripts/doctor.sh). It installs the app in `~/Applications` or reuses a compatible copy. A failed safety check can stop a running session. If a check fails, fix the issue and rerun `./setup` in the cloned folder.

### Install on Windows

You need a Windows 11 x64 PC with Docker Desktop in Linux mode and Plex Media Server. Check the [Windows requirements](INSTALL.md#windows), including the build tools.

Run this in PowerShell, or use the [agent prompt](#tell-your-agent).

```powershell
git clone https://github.com/fyodoriv/beer-volcano.git; if ($?) { Set-Location beer-volcano; .\setup.ps1 }
```

Setup builds and tests the app, then adds a Start menu shortcut. Before an update, stop the media apps and quit from the tray. If a check fails, fix the issue and rerun `.\setup.ps1` in the cloned folder.

## First session

**Setup never starts transfers.** The built-in VPN currently supports only NordVPN. You can also use a VPN you manage yourself.

1. **Choose your VPN setup first.** Open **Connection settings** and choose [how downloads connect](INSTALL.md#choose-a-connection). Then choose your languages. Saving leaves transfers off.
2. Open **Download and library folders**. Point your Plex libraries at the **Movies** and **TV Shows** folders in your library folder.
3. Choose **Start media apps**. The first run can take several minutes. Wait for **Running**. With the built-in VPN, check for **Download apps · Protected**. With your own network, expect **Not checked**.
4. Open **Guide** for help. Open **Advanced tools → Search sources** to add an authorized source. Choose **Open Plex** and sign in.

Keep the cloned folder for the [agent shortcuts](skills/beer-volcano/SKILL.md). On either computer, check status with `/beer-volcano` in Claude Code or `$beer-volcano` in Codex.

## Privacy and support

The **built-in VPN** is the default. If a check fails, Beer Volcano blocks startup or stops the [media services](INSTALL.md#service-reference). It never switches to another connection by itself.

**Your own VPN** stays under your control. Beer Volcano cannot check it or stop transfers if it drops. If your VPN drops, downloads and uploads may use your normal connection.

Docker fetches missing software over your computer’s usual connection.

Use a trusted computer. Other users on it may reach the local service pages. Beer Volcano stores your service credentials in unencrypted files. Keep them private to your account.

[Local data](SECURITY.md#local-data) · [Report a security issue privately](SECURITY.md) · [Report a bug](CONTRIBUTING.md#report-problems-and-ideas) · [Verify updates](INSTALL.md#updates)

## License

Beer Volcano’s code and documentation use the [Apache License 2.0](LICENSE). See [NOTICE.md](NOTICE.md) for the logo, third-party software and media rights.

## Proof

<!-- proof:start -->
We counted requests sent to simulated media services. No live transfers or accounts were used.

| Action | Why | New requests | Evidence |
| --- | --- | ---: | --- |
| Find a title | Search only reads matches | 0 | local run |
| Submit a movie and a season without confirmation | Both require permission | 0 | local run |
| Confirm one movie and one season | Each selection creates one request | 2 | local run |
| Request the same movie again | The manager already has it | 0 | local run |

<details>
<summary>Request flow and test results · 2026-12-27</summary>

```mermaid
flowchart LR
  A[Find a title] --> B{Confirm permission?}
  B -->|No| C[0 new requests]
  B -->|Yes| D{Already added?}
  D -->|Yes| C
  D -->|No| E[One request per selection]
```

Run `cargo test --locked --test requests` to replay [the examples](tests/requests.rs) and compare them with the [saved results](docs/proof/metrics.json).

</details>
<!-- proof:end -->

## Host a local gathering

Open **Guide → Host a local Flying Spaghetti Monster gathering** to draft an invitation for a spaghetti night or pantry drive. You can also open [the guide](resources/Guide.html) locally without installing the app.

Each group picks a cause and shares its own plain-text invitation. There’s no central directory, account, dues or payment processing. Participation is optional.

## Why Beer Volcano?

The app is named for the beer volcano in the [Church of the Flying Spaghetti Monster](https://www.spaghettimonster.org/about/)’s account of the afterlife. This independent project has no affiliation with the Church, Plex, NordVPN or Docker. R’Amen.
