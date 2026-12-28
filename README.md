<p align="center">
  <img src="art/BeerVolcano.png" width="112" height="112" alt="">
</p>

# Beer Volcano

Request a movie or TV season on your Mac, then watch it in Plex. Beer Volcano runs the download apps through a separate NordVPN connection, so the rest of your Mac keeps its usual connection.

**Mac app · Source beta 0.4.0** · [Install](#install-on-your-mac) · [Troubleshooting](INSTALL.md#if-downloads-are-unavailable)

## Features

Choose **Open Plex** in the Beer Volcano menu. The Mac window adds **↓ Download** to title pages. Regular Plex clients keep their usual controls.

1. **Choose a title.** Click **↓ Download**. An exact movie match by title and year can start a transfer **without another prompt**. Pick a match if asked. For TV, select a season or **All seasons** for a new show.
2. **Follow the download.** The button shows progress. Open **Downloads** in the Plex window to see active transfers or search by title if the button is missing. Progress refreshes every eight seconds while the panel is open.
3. **Watch in Plex.** Once the download finishes, the app imports it into your library. Wait for Plex to scan the file before playing it. Partial downloads cannot play.

The menu bar’s **Downloads** opens Transmission. For requests, stay in the Plex window.

- **Picture quality.** Beer Volcano looks for 4K first and falls back to 1080p. The default limits are 100 GiB per movie release and 20 GiB per TV release.
- **English subtitles.** The app checks for embedded English tracks. Add providers under **Subtitles** and set English as your preferred language in Plex. Availability varies by title.
- **Session controls.** Choose **Stop media apps** to stop transfers and keep Plex running. Closing the Plex window leaves transfers running.

## Before you start

Use only media you have permission to download and share. Beer Volcano provides no media or search sources.

Transfers can upload data to others even with a zero seeding target. **Starting the apps can resume saved transfers.**

## Install on your Mac

You need an Apple silicon Mac with macOS 13 or later and a NordVPN subscription. Install Plex Media Server on this Mac and start Docker Desktop. Building from source requires Xcode Command Line Tools, Rust and Cargo.

[Check the requirements](INSTALL.md#requirements) · [Upgrade an existing installation](INSTALL.md#upgrading-an-existing-installation)

### Tell your agent

Paste this into Claude Code or Codex.

```text
Clone https://github.com/fyodoriv/beer-volcano and run ./setup on my Mac.
```

### Or run this in Terminal

```bash
git clone https://github.com/fyodoriv/beer-volcano.git && cd beer-volcano && ./setup
```

Setup [checks your Mac](scripts/doctor.sh). It installs the app in `~/Applications` or reuses a compatible copy.
**Setup leaves transfers unchanged.** If a check fails, fix the reported issue and rerun `./setup` in the cloned folder.

### First session

1. Choose **Set up NordVPN** in the menu bar. Enter your [NordVPN service credentials](https://support.nordvpn.com/hc/en-us/articles/19685514639633-How-to-find-your-service-credentials-for-manual-NordVPN-setup) in the Mac dialog, never in chat. Choose **Save setup**.
2. Open **Media folders**. Point your Plex libraries at the **Movies** and **TV Shows** folders under `~/Movies/Beer Volcano`.
3. Choose **Start media apps**. The first run can take several minutes. Wait for **Running** and **Download apps · Protected**. **This Mac · Disconnected** is normal if the Mac VPN is off.
4. Open **Guide** for help with local logins. Add an authorized source under **Search sources**. Choose **Open Plex** and sign in.

Keep the cloned folder for the [agent shortcuts](skills/beer-volcano/SKILL.md). Check status with `/beer-volcano` in Claude Code or `$beer-volcano` in Codex.

## What runs on your Mac

| Job | Service |
| --- | --- |
| Find movie and TV releases | Radarr and Sonarr |
| Search the sources you configure | Prowlarr |
| Manage the transfer queue | Transmission |
| Find English subtitles | Bazarr |
| Route those five services through NordVPN in Canada | Gluetun |

The app checks the VPN before downloads start and every 30 seconds while running. Docker fetches missing software over your Mac’s usual connection.

Use a trusted Mac. Other users on it may reach the local service pages. Beer Volcano stores service credentials in unencrypted files under `~/Library/Application Support/Beer Volcano`. Only your account has access by default.

This beta is built from source, signed locally and not notarized by Apple. [Verify a build](INSTALL.md#verify-a-build) · [Report a problem](CONTRIBUTING.md#report-problems-and-ideas)

## Why Beer Volcano?

The app is named for the beer volcano in the [Church of the Flying Spaghetti Monster](https://www.spaghettimonster.org/about/)’s account of the afterlife. This independent project has no affiliation with the Church, Plex, NordVPN or Docker. R’Amen.
