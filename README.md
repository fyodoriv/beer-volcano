<p align="center">
  <img src="art/BeerVolcano.png" width="112" height="112" alt="">
</p>

# Beer Volcano

Request a movie or TV season on Mac or Windows, then watch it in Plex. Require a separate NordVPN connection or use your own network.

**Source beta 0.9.0** · [Mac](#install-on-your-mac) · [Windows](#install-on-windows) · [Troubleshooting](INSTALL.md#troubleshooting)

## Tell your agent

Paste this into Claude Code or Codex on your Mac or Windows PC. It is the same for both.

```text
Clone https://github.com/fyodoriv/beer-volcano and follow its AGENTS.md to set up Beer Volcano on this computer.
```

## Features

Choose the volcano icon in the Mac menu bar or Windows system tray, then **Open Plex**. The **Downloads** panel opens alongside Plex on first launch. Use **Downloads** in the Plex toolbar to hide or reopen the panel. On Mac, **Shift–Command–R** also works.

| Check the connection | Review a request | Follow the download |
| --- | --- | --- |
| [![Menu showing protected downloads with the Mac VPN disconnected](docs/screenshots/session.png)](docs/screenshots/session.png) | [![Permission review for season two of Field Notes](docs/screenshots/review.png)](docs/screenshots/review.png) | [![Activity showing an episode at 72 percent](docs/screenshots/activity.png)](docs/screenshots/activity.png) |
| Check **Download apps** in Settings. | Enter a title and choose **Find**. Check the year and select one movie or season. | **Activity** refreshes every few seconds while the panel is open. |

Select a screenshot to enlarge it. These examples use simulated data. The menu and permission review show the previous layout. Service links now appear under **Advanced tools**.

Searching adds nothing. Choose **Review movie** or **Review season** to [check your selection](INSTALL.md#request-a-movie-or-season). Choose **I have permission · Request** to send it, or **Cancel** if unsure.

- **Picture quality.** Beer Volcano looks for 4K first and falls back to 1080p. The default limits are 100 GiB per movie release and 20 GiB per TV release.
- **Audio and subtitles.** Choose each language during setup. Change either from **Downloads → Change** or **Settings → Languages**, even while stopped. New titles favor your audio language, then English. [Subtitle searches](INSTALL.md#languages) include English too.
- **Session controls.** Choose **Stop media apps** to stop transfers and keep Plex running. Closing the Plex window leaves transfers running.
- **Transfers.** **Activity** shows total download and upload speeds. Each matched transfer shows its own rates. The estimate covers downloading. Import and the Plex scan take extra time.
- **Seeding** is off by default. Stop the media apps before changing it in **Settings → Seeding**. Turning it on removes the upload ratio limit. Active downloads can still upload when seeding is off.
- **Playback.** Watch in Plex after import and a library scan. Use Plex’s full-screen control or the toolbar’s **Full screen** button. Toggle the window with **Control–Command–F** on Mac or **F11** on Windows. The browser icon opens Plex Web in your default browser. Beer Volcano leaves Plex pages unchanged and has no partial playback or VLC integration.

## Before you request anything

Only request media you have permission to download and share. The app provides no media, subscriptions or search sources. A streaming subscription, VPN or Plex listing does not grant sharing rights.

- Check the license for the edition, music and subtitles. A season can include future episodes. Services may keep searching for releases and upgrades.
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

**Setup never starts transfers.** Only the built-in VPN requires a NordVPN subscription.

1. Open **Connection settings** from the Mac menu bar or Windows **Settings**. Select [how downloads connect](INSTALL.md#choose-a-connection), then audio and subtitle languages. Saving leaves transfers off.
2. Open **Media folders**. Point your Plex libraries at its **Movies** and **TV Shows** folders. The **Beer Volcano** folder is in Movies on Mac and Videos on Windows.
3. Choose **Start media apps**. The first run can take several minutes. Wait for **Running**. With NordVPN, confirm **Download apps · Protected**. With your own network, expect **Not checked**.
4. Open **Guide** for help. Open **Advanced tools → Search sources** to add an authorized source. Choose **Open Plex** and sign in.

Keep the cloned folder for the [agent shortcuts](skills/beer-volcano/SKILL.md). On either computer, check status with `/beer-volcano` in Claude Code or `$beer-volcano` in Codex.

## Privacy and support

**Require NordVPN** is the default. A failed check blocks startup or stops the five [media services](INSTALL.md#service-reference). Beer Volcano never switches to another connection on failure.

**Use my own network** skips NordVPN credentials, the tunnel and VPN checks. You manage routing and any kill switch. Downloads and uploads may use your normal connection if your VPN drops.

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
