<p align="center">
  <img src="art/BeerVolcano.png" width="176" height="176" alt="Beer Volcano with a yellow play button and a red pop-art background">
</p>

<h1 align="center">Beer Volcano</h1>

<p align="center"><strong>Browse Plex, request movies and shows, and track downloads on your Mac.</strong><br>
Apple silicon · macOS 13+ · Source beta 0.4.0</p>

Five media services share a dedicated NordVPN connection. You decide when they run. The rest of your Mac keeps its own connection. Only request media you have permission to download and share.

## Tell your agent

```text
Clone https://github.com/fyodoriv/beer-volcano and run ./setup on my Mac.
```

### Or run this in Terminal

```sh
git clone https://github.com/fyodoriv/beer-volcano.git && cd beer-volcano && ./setup
```

### What setup does

**Before you start**, run Docker Desktop and install Plex Media Server on this Mac. You’ll need Apple’s Command Line Tools, Rust and Cargo and a NordVPN subscription. [Check the requirements](INSTALL.md).

1. Both routes download the source into `beer-volcano` and run `./setup`. The installer [checks your Mac](scripts/doctor.sh) and tells you if a prerequisite is missing.
2. Setup installs Beer Volcano in `~/Applications` or reuses a compatible copy. Keep the cloned folder for the [Claude Code and Codex shortcuts](skills/beer-volcano/SKILL.md).
3. On first use, enter your **NordVPN service credentials** in the **Set up NordVPN** window on your Mac. Keep them out of chat. Choose **Save setup**.

**Setup never starts or stops transfers.** When you’re ready, choose **Beer Volcano → Start media apps** in the menu bar. Wait for **Download apps · Protected**. The separate **This Mac** indicator can stay disconnected.

If setup stops, fix the reported problem and run `./setup` again inside the existing folder.

[Requirements and first run](INSTALL.md) · [Agent shortcut](commands/beer-volcano.md)

## A night at the movies

1. **Browse.** Open Beer Volcano and sign in to Plex in the player window.
2. **Download.** Select **↓ Download** on a title page. One exact movie match by title and year starts a search for a release. Pick a season for TV or choose All seasons for a new show. Ambiguous results need a selection.
3. **Follow progress.** The button shows the status of the selected download. Open **Downloads** for the queue, season choices, manual title search and session controls. Progress refreshes every eight seconds while the window is visible.
4. **Play.** Once the file is imported and Plex indexes the library, open it in Plex. Stopping the session leaves Plex Media Server running.

## What the app manages

| Component | Role |
| --- | --- |
| Plex Web | Browse and play your library inside a WebKit window |
| Radarr and Sonarr | Manage movie and TV requests with a 4K preference and 1080p fallback |
| Prowlarr | Connect sources you configure |
| Transmission | Manage the queue with a zero seeding ratio target |
| Bazarr | Search for English subtitles from providers you enable |
| Gluetun | Route the five media services through NordVPN Canada |

Movie and TV release limits default to 100 GiB and 20 GiB. English subtitle availability depends on the title and provider. Uploads can occur during a transfer.

## What stays on your Mac

- Setup writes NordVPN service credentials to unencrypted, owner-only files under `~/Library/Application Support/Beer Volcano`. Keep that directory private.
- Media lives in `~/Movies/Beer Volcano`. No accounts, media, indexers or library settings ship in this repository.
- The download VPN and Mac VPN have separate indicators. The app checks the gateway before starting downloads and polls its safety checks every 30 seconds while running. Docker fetches missing software over your Mac connection.
- The service interfaces bind to loopback. Other users on the same computer may have access. Use a trusted Mac.

## Beta limits

These controls appear in the Mac window opened by Beer Volcano. They add content to your server library. Standard Plex clients keep their usual offline controls. If the button is missing, open Downloads and search by title. Early playback of incomplete downloads is not implemented. This release is source only. Local builds use ad hoc signing and have no Apple notarization.

See [installation and verification](INSTALL.md) and [how to report a problem](CONTRIBUTING.md). Use only content you have permission to download.

## Why Beer Volcano?

The name comes from the beer volcano in the [Church of the Flying Spaghetti Monster](https://www.spaghettimonster.org/about/)’s account of the afterlife. This independent project has no affiliation with the Church, Plex or NordVPN. R’Amen.
