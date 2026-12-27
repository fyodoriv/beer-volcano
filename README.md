<p align="center">
  <img src="art/PastafarianPlay.png" width="176" height="176" alt="A flying spaghetti monster holding a vinyl record with a play button">
</p>

<h1 align="center">Pastafarian Play</h1>

<p align="center"><strong>A little more pasta in your home cinema.</strong><br>
Apple silicon · macOS 13+ · Source beta 0.4.0</p>

Browse Plex, download a movie or show, and follow its progress from one Mac window. Five media services use a dedicated NordVPN connection. You decide when they run.

## Get started

Choose the attached **Pastafarian-Play-…-source.zip** from the [latest release](https://github.com/fyodoriv/pastafarian-play/releases/latest). [Verify it](INSTALL.md#verify-your-first-download) before you extract it. To set up with Claude Code, paste this prompt.

~~~text
Set up Pastafarian Play from this folder. Follow INSTALL.md. Ask whether I want to use or contribute. Check local commands before merging changes. Run the doctor and explain each failed check. Start /pastafarian-play and guide me through first run. Keep downloads off until I ask. Offer to draft an issue or PR for problems.
~~~

To build directly after installing the prerequisites, run this from the project folder.

~~~sh
bash scripts/setup.sh
~~~

## A night at the movies

1. **Browse.** Open Pastafarian Play and sign in to Plex in the player window.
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

- Setup writes NordVPN service credentials to unencrypted, owner-only files under `~/Library/Application Support/Pastafarian Play`. Keep that directory private.
- Media lives in `~/Movies/Pastafarian Play`. No accounts, media, indexers or library settings ship in this repository.
- The download VPN and Mac VPN have separate indicators. The app checks the gateway before starting downloads and polls its safety checks every 30 seconds while running. Docker fetches missing software over your Mac connection.
- The service interfaces bind to loopback. Other users on the same computer may have access. Use a trusted Mac.

## Beta limits

These controls appear in the Mac window opened by Pastafarian Play. They add content to your server library. Standard Plex clients keep their usual offline controls. If the button is missing, open Downloads and search by title. Early playback of incomplete downloads is not implemented. This release is source only. Local builds use ad hoc signing and have no Apple notarization.

See [installation and verification](INSTALL.md) and [how to report a problem](CONTRIBUTING.md). Use only content you have permission to download.

Inspired by the Church of the Flying Spaghetti Monster. This independent project by **fyodoriv** has no affiliation with the Church, Plex or NordVPN. R’Amen.

## Releases and reuse

[Verify the latest source release](INSTALL.md#verify-an-update) before building. Installation is manual. See the [security policy](SECURITY.md) for private reporting and dependency updates.

Read the [reuse and third-party notice](NOTICE.md). The public source has no general open-source license.
