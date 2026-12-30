# Security policy

Report a suspected security problem through [private vulnerability reporting](https://github.com/fyodoriv/beer-volcano/security/advisories/new). Include the release tag, macOS or Windows version and a minimal example using test data. Omit service credentials, media names, local paths and raw logs. If a credential was published, revoke it at the provider first.

## Local data

See [upgrade steps](INSTALL.md#upgrading-an-existing-installation) before moving an existing installation. The optional invitation editor runs in the local guide page. It sends no messages. Anyone with the exported text file can read it. Use public details only.

- On Mac, the app saves built-in VPN credentials in **unencrypted, owner-only files** under `~/Library/Application Support/Beer Volcano`. Protect that folder and its backups. Never share its contents.
- By default, your media stays under `~/Movies/Beer Volcano`. You can choose other download and library folders. No accounts, indexers, media or personal library settings ship with the source.
- On Windows, protect `%LOCALAPPDATA%\Beer Volcano\Data` and your Videos library. The data folder contains unencrypted service credentials, local service databases and separate WebView2 profiles for Plex and app controls. Use a private account and local storage. Stop the services before quitting, signing out or updating.
- The media service interfaces listen on loopback. Other users on the same computer may reach them. Set local logins and use a trusted computer.

## VPN scope

The **built-in VPN** is the default. NordVPN is the only supported provider now. The app checks the gateway, firewall and provider before starting the workers. It repeats the provider check through the gateway during scheduled checks. It checks their network configuration and schedules a guard every 30 seconds while running. Any failed verification requests a stop, including a failure observed during Refresh or a Downloads request. Keep Beer Volcano running in the menu bar or tray while the services run. Confirm **Stopped** before quitting.

With **your own VPN**, you control network access. It requires confirmation with all services stopped. Beer Volcano runs no provider checks and has no kill switch. It skips provider sign-in and, on Mac, VPN status checks. It keeps service ports on loopback and verifies that the workers share the configured network. It cannot detect an external VPN failure or block traffic if your VPN disconnects. Previously saved service credentials remain on disk. This mode does not mount them.

In built-in mode, the dedicated VPN covers the five media services. Plex and Docker image downloads use your computer’s connection. The app does not change a Mac or PC VPN. A protected network indicator says nothing about permission to download or share a file.

## Plex titles and deletion

The visible built-in Plex window checks local title headings once a second to place **↓ Download**. The page can only ask to open a picker. It receives no library counts, credentials or native message handler. A separate app view checks the title, year, season and episode locally. A summary stays in the native toolbar. The view discards pending choices when the session ends. Priority and deletion apply to a whole transfer. The app verifies the transfer and its episode list again before changing it. Changing titles dismisses the picker. **Find** and **Find download** use the search services. Confirm permission before adding a new download.

**Delete download** asks you to confirm. It deletes only the transfer files. Your library stays, and the media manager can search again.

## Uploads

**Seeding** is off by default. Stop the media apps before changing it in **Settings → Seeding**. Turning it on removes the upload ratio limit. Active downloads can still upload when seeding is off. A custom Transmission ratio stays in effect until you change this setting. Individual transfer overrides can differ.

## Supported updates

See the [Mac](INSTALL.md#build-from-source) and [Windows](INSTALL.md#windows) requirements. Once a verified source ZIP appears in [Releases](https://github.com/fyodoriv/beer-volcano/releases), [verify and install updates](INSTALL.md#updates) manually. Fixes target the default branch. Older builds have no separate maintenance stream. Keep macOS or Windows, Docker Desktop and Plex Media Server updated separately.

Dependabot checks the service image manifest daily and checks GitHub Actions and Rust and NuGet dependencies weekly. Review each proposed digest against its publisher and test offline before merging. These checks do not inventory every package inside an image. Check upstream advisories for [Gluetun](https://github.com/qdm12/gluetun/security) and [LinuxServer](https://www.linuxserver.io/) as well. Keep the checksum for the history scanner in sync with its official release.

## Release controls

Pull requests run read-only checks. A push to main must pass history and source checks, the Apple silicon and Windows desktop builds, the isolated x64 service test and the service image checks before the publishing job can run. Only that job can write releases and request build provenance. GitHub locks published release assets. Fixes ship under a new tag.

The full local test also runs services on an isolated Docker network without live credentials. Hosted builds check the generated configuration and image availability separately. If the LinuxServer registry is unavailable, CI can fetch the identical digest from its Docker Hub mirror. The app keeps the configured registry. Neither test establishes that a live provider is connected. If you require VPN protection, keep the built-in checks enabled or enforce protection independently.
