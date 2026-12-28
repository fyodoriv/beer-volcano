<p align="center">
  <img src="art/BeerVolcano.png" width="120" alt="Beer Volcano with a yellow play button and a red pop-art background">
</p>

<h1 align="center">Beer Volcano</h1>

<p align="center"><strong>Request authorized movies and TV seasons from your Mac, then watch them in Plex.</strong><br>
Start or stop transfers from the menu bar without changing the VPN connection for the rest of your Mac.</p>

<p align="center"><b>0.5.0 source preview</b> · Apple silicon · macOS 13 or later<br>
<a href="INSTALL.md">Install</a> · <a href="#use-cases">Screenshots</a> · <a href="INSTALL.md#troubleshooting">Troubleshooting</a> · <a href="SECURITY.md">Security</a></p>

## Tell your agent

```text
Clone the feature/authorized-media branch of https://github.com/fyodoriv/beer-volcano and run ./setup on my Mac.
```

### Or run this in Terminal

```sh
git clone --branch feature/authorized-media https://github.com/fyodoriv/beer-volcano.git && cd beer-volcano && ./setup
```

### What setup does

**Before you start**, run Docker Desktop and install Plex Media Server on this Mac. You’ll need Apple’s Command Line Tools, Rust and Cargo and a NordVPN subscription. [Check the requirements](INSTALL.md).

1. Both routes download the source into `beer-volcano` and run `./setup`. The installer [checks your Mac](scripts/doctor.sh) and tells you if a prerequisite is missing.
2. Setup installs Beer Volcano in `~/Applications` or reuses a compatible copy. Keep the cloned folder for the [Claude Code and Codex shortcuts](skills/beer-volcano/SKILL.md).
3. On first use, enter your **NordVPN service credentials** in the **Set up NordVPN** window on your Mac. Keep them out of chat. Choose **Save setup**.

**Setup never starts or stops transfers.** When you’re ready, choose **Beer Volcano → Start media apps** in the menu bar. Wait for **Download apps · Protected**. The separate **This Mac** indicator can stay disconnected.

If setup stops, fix the reported problem and run `./setup` again inside the existing folder.

[Requirements and first run](INSTALL.md) · [Troubleshooting](INSTALL.md#troubleshooting)

Named for the beer volcano in the [Church of the Flying Spaghetti Monster](https://www.spaghettimonster.org/)’s account of the afterlife. This independent project has no official affiliation.

## Use cases

| 1 · Control transfers | 2 · Review a request | 3 · Follow progress |
| :--- | :--- | :--- |
| [![Menu bar showing protected download apps and a disconnected Mac VPN](docs/screenshots/session.png)](docs/screenshots/session.png) | [![Permission review for season two of the fictional show Field Notes](docs/screenshots/review.png)](docs/screenshots/review.png) | [![Downloads panel with episode one at 72 percent](docs/screenshots/activity.png)](docs/screenshots/activity.png) |
| Start the media apps and check both VPN indicators. | Find a title in **Downloads**. Check the year, season and rights before confirming. | Check **Activity**. After import, wait for Plex to index the file. |

The screenshots show the Mac app with simulated data. Select a screenshot to enlarge it.

## Features

| | What to expect |
| --- | --- |
| Playback | **Open Plex** shows Plex Web in a Mac window. **Open in Browser** opens regular Plex Web. Both leave Plex pages unchanged. |
| Requests | Search the companion panel for one movie or one TV season. Search alone never submits a request. |
| Quality | Prefer 4K with a 1080p fallback. The default limits are 100 GiB per movie release and 20 GiB per TV release. |
| Subtitles | Look for English tracks. [Configure providers and Plex preferences](INSTALL.md#english-subtitles) if a track is missing. |
| Network | Five media services share a dedicated NordVPN connection through Canada. Plex remains available when you stop them. |

This preview plays completed imports in Plex. It has no early playback or VLC integration. See [how the services work together](INSTALL.md#service-reference).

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

## Before you request anything

**Authorized media only.** The project supplies no media, subscriptions or download sources. Do not use it for piracy, unauthorized sharing or bypassing access controls.

- Use your own recordings or material licensed for automated downloading and sharing. Check the edition, music and subtitles.
- Transfers can **upload to other people** even with a zero seeding target. Starting the services can resume saved work.
- The app cannot establish your rights. A streaming subscription, a VPN or a Plex listing does not grant permission to share a file.
- A selected season can include later episodes. Services may keep looking for releases and upgrades. Cancel if your permission does not cover that scope.

Direct service requests and existing automation operate outside the review panel. [Check those settings before starting](INSTALL.md#first-session).

## Join a local gathering

The [Church of the Flying Spaghetti Monster](https://www.spaghettimonster.org/about/) describes a beer volcano in the afterlife. That’s where **Beer Volcano** gets its name.

Open **Guide → Host a local Flying Spaghetti Monster gathering** to make an invitation for a spaghetti night or pantry drive. You can also open [the guide](resources/Guide.html) locally from a checkout without installing the app.

Each group picks its own cause, edits a plain-text invitation and shares it directly. No central directory, account, dues or payment processing. Anyone can use the media app without participating.

## Privacy and support

Read [where files and credentials live](SECURITY.md#local-data) before setup. Use [private reporting](SECURITY.md) for security problems and the [contributor guide](CONTRIBUTING.md) for bugs and improvements.

[Reuse and third-party terms](NOTICE.md) reserve the project’s rights. No general open-source license has been granted.

Independent of the Church, Plex, NordVPN and Docker. R’Amen.
