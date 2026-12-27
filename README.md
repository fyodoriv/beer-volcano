<p align="center">
  <img src="art/PastafarianPlay.png" width="176" height="176" alt="A flying spaghetti monster holding a vinyl record with a play button">
</p>

<h1 align="center">Pastafarian Play</h1>

<p align="center"><strong>A little more pasta in your home cinema.</strong><br>
Apple silicon · macOS 13+ · Source beta 0.5.0</p>

Manage an authorized media library on your Mac. Browse your own videos in Plex and track licensed transfers in a separate panel.

**Authorized use only.** Do not use Pastafarian Play for piracy, unauthorized sharing or bypassing access controls. The app includes no media, download sources or subscriptions. A VPN does not give you permission to copy a work.

## Get started

Choose the attached **Pastafarian-Play-…-source.zip** from the [latest release](https://github.com/fyodoriv/pastafarian-play/releases/latest). [Verify it](INSTALL.md#verify-your-first-download) before you extract it. To set up with Claude Code, paste this prompt.

~~~text
Set up Pastafarian Play from this folder. Follow INSTALL.md. Ask whether I want to use or contribute. Check local commands before merging changes. Run the doctor and explain each failed check. Start /pastafarian-play and guide me through first run. Keep transfers off until I ask. Explain uploads and leave each permission decision to me. Offer to draft an issue or PR for problems.
~~~

To build directly after installing the prerequisites, run this from the project folder.

~~~sh
bash scripts/setup.sh
~~~

## Before you request anything

- Start with your own recordings, a creator-approved release or public-domain material whose status you have checked where you live. Check the exact edition, music and subtitles too.
- Use only sources that allow automated access and redistribution of the requested files. A streaming subscription or a title in Plex does not establish those rights.
- A transfer can **upload parts of the file** even with a zero seeding target. Starting can resume saved transfers. If you cannot verify permission, cancel and leave those sources disconnected.

## Use the app

1. **Browse.** Open Plex to play an existing library. You can do this with the media services stopped. The app leaves Plex pages unchanged.
2. **Review.** In the app’s **Downloads** panel, search by title. Check the year and choose one movie or one TV season. Search alone never submits a request.
3. **Confirm.** Choose **I have permission · Request** only if you can download and share that selection from the configured sources. A season may include later episodes. The services can keep looking for releases and upgrades. Cancel if the permission does not cover this.
4. **Follow progress.** The panel refreshes while open. After import, Plex can index the file in your library. Stop the services when finished.

The confirmation is your declaration. The app cannot check licenses. Each media service has its own controls. Direct requests, existing monitors and external automation can operate outside the panel. Remove any you cannot authorize before starting.

## What the app manages

| Component | Role |
| --- | --- |
| Plex Web | Browse and play your library inside a WebKit window |
| Radarr and Sonarr | Manage movie and TV requests with a 4K preference and 1080p fallback |
| Prowlarr | Connect sources you configure |
| Transmission | Manage authorized peer-to-peer transfers |
| Bazarr | Search for English subtitles from providers you enable |
| Gluetun | Route the five media services through NordVPN Canada |

Movie and TV release limits default to 100 GiB and 20 GiB. English subtitle availability depends on the title and provider. Uploads can occur during a transfer.

## What stays on your Mac

- Setup writes NordVPN service credentials to unencrypted, owner-only files under `~/Library/Application Support/Pastafarian Play`. Keep that directory private.
- Media lives in `~/Movies/Pastafarian Play`. No accounts, media, indexers or library settings ship in this repository.
- The download VPN and Mac VPN have separate indicators. The app checks the gateway before starting downloads and polls its safety checks every 30 seconds while running. Docker fetches missing software over your Mac connection.
- The service interfaces bind to loopback. Other users on the same computer may have access. Use a trusted Mac.

## Beta limits

Early playback of incomplete downloads is not implemented. This release is source only. Local builds use ad hoc signing and have no Apple notarization.

See [installation and verification](INSTALL.md) and [how to report a problem](CONTRIBUTING.md). Use only content you have permission to download.

Inspired by the Church of the Flying Spaghetti Monster. This independent project by **fyodoriv** has no affiliation with the Church, Plex or NordVPN. R’Amen.

## Releases and reuse

[Verify the latest source release](INSTALL.md#verify-an-update) before building. Installation is manual. See the [security policy](SECURITY.md) for private reporting and dependency updates.

Read the [reuse and third-party notice](NOTICE.md). The public source has no general open-source license.
