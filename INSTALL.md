# Install or update Beer Volcano

This guide covers **Beer Volcano 0.9.0**. Open **Downloads** in the app window to review requests. On Mac, the volcano in the menu bar follows the system appearance. In the Plex window, the toolbar has Back, Forward, Reload, a shortcut to your web browser and **Downloads**. Check the version in [app/Info.plist](app/Info.plist) if your controls look different.

[Windows](#windows) · [Mac](#build-from-source) · [First session](#first-session) · [Languages](#languages) · [Troubleshooting](#troubleshooting) · [Updates](#updates)

## Windows

Use a trusted Windows 11 x64 PC. Each Windows user has separate settings. Run one media session per PC because the ports are shared.

1. Install [Docker Desktop](https://docs.docker.com/desktop/setup/install/windows-install/) in its default all-users location. Enable the WSL 2 backend and switch to Linux containers. Start Docker Desktop.
2. Install [Plex Media Server](https://www.plex.tv/media-server-downloads/) on this PC. Open [local Plex Web](http://127.0.0.1:32400/web/) to check it.
3. Install Git, the [.NET 10 x64 SDK](https://dotnet.microsoft.com/download/dotnet/10.0), [Rust with MSVC](https://rustup.rs/), Visual Studio Build Tools with Desktop development with C++ and the [WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Use a standard x64 PowerShell window. Keep script and system security policies enabled.

Tell your agent **Clone https://github.com/fyodoriv/beer-volcano and run .\setup.ps1 on my Windows PC.**

Or open PowerShell in the trusted source folder and run `.\setup.ps1`. The script checks Docker, builds and tests the app, adds **Beer Volcano** to Start and opens setup. The build can briefly show test windows. A local build has no publisher signature. Use only trusted, verified source.

Choose a connection and both languages. Leave the services off until you are ready. Open **Settings** on the toolbar or use the tray icon. Open **Media folders** and add **Movies** and **TV Shows** to Plex. The default location is the **Beer Volcano** folder in Videos. Use **Downloads** in the toolbar to hide or reopen the panel. Closing the window keeps the tray and checks running. Stop the apps before choosing **Quit menu**.

For updates, stop the services, quit the tray app and rerun setup from the new [verified source](#verify-your-first-download). The installed program lives in `%LOCALAPPDATA%\Beer Volcano\App`. Keep the sibling **Data** folder and Videos folder. Removing them can erase settings, the queue and media.

CI tests Windows startup and the controls without credentials. A separate Linux x64 runner exercises isolated Docker setup. Verify Docker Desktop on your PC before relying on transfers. Beer Volcano checks the download network independently of the PC’s VPN.

## Tell your agent

```text
Clone https://github.com/fyodoriv/beer-volcano and run ./setup on my Mac.
```

### Or run this in Terminal

```sh
git clone https://github.com/fyodoriv/beer-volcano.git && cd beer-volcano && ./setup
```

### What setup does

**Before you start**, run Docker Desktop and install Plex Media Server on this Mac. You’ll need Apple’s Command Line Tools, Rust and Cargo. Only the built-in VPN requires a NordVPN subscription. [Check the requirements](#build-from-source).

1. Both routes download the source into `beer-volcano` and run `./setup`. The installer [checks your Mac](scripts/doctor.sh) and tells you if a prerequisite is missing.
2. Setup installs Beer Volcano in `~/Applications` or reuses a compatible copy. Keep the cloned folder for the [Claude Code and Codex shortcuts](skills/beer-volcano/SKILL.md).
3. On first use, [choose a connection](#choose-a-connection) in the Mac dialog. Keep credentials out of chat. The next dialog asks for your [audio and subtitle languages](#languages).

**Setup never starts transfers.** If a running session fails a required safety check, the app requests a stop. When you’re ready, choose the volcano icon and **Start media apps** in the menu bar. Check the status for your chosen mode before requesting a title.

If setup stops, fix the reported problem and run `./setup` again inside the existing folder.

Use `/beer-volcano` in Claude Code or `$beer-volcano` in Codex to check status. Start a new agent session if the shortcut is missing. The [first session](#first-session) shows the selected connection and whether Beer Volcano checks it.

## Build from source

Use a trusted Apple silicon Mac with macOS 13 or later. Choose a version of each dependency that supports your Mac.

1. Install Xcode Command Line Tools with `xcode-select --install` if needed. They include Git. Install [stable Rust and Cargo](https://rustup.rs/) for source builds. The first build downloads locked crates. The installed app needs no Rust tools.
2. Put [Docker Desktop](https://docs.docker.com/desktop/setup/install/mac-install/) in Applications. Open it and wait for the local engine to start.
3. Install [Plex Media Server](https://www.plex.tv/media-server-downloads/) on this Mac. Check that [local Plex Web](http://127.0.0.1:32400/web/) opens.
4. For **Require NordVPN** only, have a NordVPN subscription and [manual setup service credentials](https://support.nordvpn.com/hc/en-us/articles/19685514639633-How-to-find-your-service-credentials-for-manual-NordVPN-setup). Keep them out of chat and Terminal.

The build checks use fictional data. Local builds use ad hoc signing and have no Apple notarization. Keep macOS security protections enabled.

### Upgrading an existing installation

Stop the media services in the previous app and quit its menu before upgrading. Back up the app, settings and media. Keep just one installed copy.

If the previous version used different folder names, move its settings folder to `~/Library/Application Support/Beer Volcano` and its media folder to `~/Movies/Beer Volcano` while stopped. If either destination already exists, stop and check both copies. Never merge or overwrite folders. Update your Plex library paths before scanning. Open **Connection settings** again to refresh the service paths. Check **Media folders** before starting transfers.

## First session

Read the [authorized-use rules](README.md#before-you-request-anything) and [local storage details](SECURITY.md#local-data). Starting can resume old transfers. Leave the services stopped if you cannot verify the queue, sources or existing monitors. Keep automatic watchlist imports off.

### Choose a connection

On first use, select **Choose connection**. To change modes later, stop the media apps, wait for **Stopped** and open **Connection settings**. Saving never starts transfers.

- **Require NordVPN** is the default for new and existing installations. Enter both NordVPN service credentials and select **Require NordVPN**. The app checks the Canadian gateway before starting any media app. A failed check blocks startup or triggers a safety stop. It never switches modes automatically.
- **Use my own network** skips NordVPN entirely. Leave the fields empty and confirm the warning. Beer Volcano provides no VPN or VPN kill switch in this mode. Check that your own provider or network covers [Docker Desktop traffic](https://docs.docker.com/desktop/features/networking/) before starting. If it disconnects, downloads and uploads may continue over your regular connection.

Your choice persists across launches. Switching modes keeps the queue and media. Previously saved NordVPN credentials stay in their private files and are not mounted in self-managed mode.

### Connect once

1. Save the connection choice above. Leave transfers off until you have reviewed your library and sources.
2. Choose **Media folders**. In Plex Media Server, create separate libraries pointing to the **Movies** and **TV Shows** folders inside `~/Movies/Beer Volcano` on a new installation.
3. Choose **Open Plex** to sign in. You can play an existing library with transfers stopped.

### Start and check the connection

Choose **Start media apps**. The first run can take several minutes while Docker fetches software. Wait for **Running**. For NordVPN, confirm **Download apps · Protected**. For your own network, **Not checked** means Beer Volcano cannot confirm VPN protection.

**This Mac · Disconnected** can be normal. It describes the separate Mac VPN. See the [example menu](docs/screenshots/session.png).

On first use, set local logins in the media managers when prompted. Open **Advanced tools → Search sources** and configure only sources that permit automated access and sharing. There are no bundled sources.

### Request a movie or season

1. In the Mac window, use **Downloads**. If the panel is closed, choose **Downloads** or press **Shift–Command–R**. Type a title and choose **Find**.
2. Check the year. For TV, choose one season. Select **Review movie** or **Review season**.
3. Read the [permission prompt](docs/screenshots/review.png). Choose **Cancel** if unsure. Otherwise choose **I have permission · Request**.
4. Watch [Activity](docs/screenshots/activity.png). The panel refreshes every eight seconds while open. Once the manager imports the file, give Plex time to scan the library.

To end the session, choose **Stop media apps**. Wait for **Stopped** before choosing **Quit menu**. Closing the Plex window leaves transfers running.

### If downloads are unavailable

If startup fails, select **Open guide** and follow **Privacy and troubleshooting**. Check **Download apps** in the Beer Volcano menu. **This Mac** tracks a separate connection.

In the Plex window, **Downloads → Start apps** starts the media services and may resume saved downloads and uploads. If you see **Blocked**, review **Connection settings** before restarting. A failed connection check disables search. Check the selected mode and wait for **Running** before refreshing Downloads.

## Languages

Choose **Preferred audio** and **Preferred subtitles**, then **Save languages**. Both start in English. **Cancel** keeps your previous choices. Each Mac user has separate preferences.

Change either choice in the volcano menu under **Languages** or in **Downloads → Change** beside Plex. You can save while stopped. The app applies subtitle changes when the services next run. Saving never starts a transfer.

- **Audio** helps rank releases for new movies and new shows within the quality settings. Your choice ranks ahead of English. Other audio can still appear if the release lacks accurate language information or neither language is available. Existing shows keep their original profile.
- **Subtitles** asks for English and your chosen language, including for titles using the managed profile. Add authorized providers in **Advanced tools → Subtitles**. Setup enables embedded subtitles. Availability varies. If the app cannot apply a change, check Bazarr and save again. Custom profiles need manual configuration.
- **Playback** stays under your control in Plex. Choose tracks in the player for the current video. For account defaults, use **Plex playback settings** and [Audio & Subtitle Settings](https://support.plex.tv/articles/204985278-account-audio-subtitle-language-settings/). Saving in Beer Volcano leaves your Plex account unchanged.

## Troubleshooting

| What you see | What to do |
| --- | --- |
| Build stops before the app opens | Run `bash scripts/doctor.sh`. Check the named tool, Docker Desktop location and local engine. |
| **Blocked** | Check Docker and the selected connection. If you require NordVPN, check your service credentials. Retry only when the issue is resolved. |
| **Settings changed. Repeat setup.** | Stop the services. Review the new settings or image pins, then save **Connection settings** again. |
| No Downloads panel in the browser | Use **Open Plex** from the menu bar. The companion panel lives in the Mac app. |
| No results or no transfer | Check the year, source permissions, configured indexers and release limits. Avoid duplicate requests. |
| Transfer finished but Plex shows nothing | Check the import in Radarr or Sonarr. Confirm the library folder, then scan the matching Plex library. |

If the issue persists, [report it without private data](CONTRIBUTING.md).

## Service reference

With the media apps running, choose the volcano icon in the menu bar and open **Advanced tools**. Use these services for configuration. Review new requests in the Plex window.

| Menu item | Service | Purpose |
| --- | --- | --- |
| Add a movie | Radarr | Movie profiles and imports |
| Add a show | Sonarr | TV seasons and episode imports |
| Search sources | Prowlarr | Authorized indexers |
| Transfer queue | Transmission | Transfer queue and upload settings |
| Subtitles | Bazarr | Subtitle providers |

In NordVPN mode, Gluetun supplies the VPN network for all five services. The **Downloads** button in the Plex window opens the companion panel. Direct changes in the service interfaces can bypass its confirmation step.

## Updates

Beer Volcano is built from source. Check [Releases](https://github.com/fyodoriv/beer-volcano/releases) before using the verification commands below. They require a published, immutable release with a named source ZIP. A branch checkout and GitHub’s generic source archives do not carry that release verification.

For an update, stop the media apps and quit the menu. Keep your current bundle and back up your private settings and media. Build the reviewed source in a separate folder. Replace the bundle only after the new build passes its checks. Repeat setup while stopped if the pinned images changed.

### Verify your first download

Download the named source ZIP from the [latest release](https://github.com/fyodoriv/beer-volcano/releases). Use the current [GitHub CLI](https://cli.github.com/) signed in to GitHub. In the download folder, run these commands together. They verify the exact release asset and the workflow that built it.

~~~sh
(
  set -eu
  repo=fyodoriv/beer-volcano
  tag=$(gh api "repos/$repo/releases/latest" --jq 'select(.immutable) | .tag_name')
  test -n "$tag"
  asset="Beer-Volcano-$tag-source.zip"
  gh release verify-asset "$tag" "$asset" -R "$repo"
  gh attestation verify "$asset" --repo "$repo" --deny-self-hosted-runners \
    --signer-workflow "$repo/.github/workflows/ci.yml" --source-ref refs/heads/main \
    --source-digest "$(gh api "repos/$repo/commits/$tag" --jq .sha)"
)
~~~

Extract the archive only if both checks pass. Continue with [Build from source](#build-from-source) using the extracted folder instead of cloning.

### Verify an update

Use **Watch → Custom → Releases** on GitHub for notifications. From a trusted copy of this repository, use Rust, Cargo and a current [GitHub CLI](https://cli.github.com/) signed in to GitHub.

~~~sh
bash scripts/update.sh
~~~

The command checks the latest immutable release, the archive's GitHub provenance, its commit on the main workflow and its SHA-256 checksum. It extracts verified source into a new folder in Downloads. It never executes the download or changes your installed app. If verification fails, keep your current copy and check [security guidance](SECURITY.md).

Review the changes and follow [Upgrading an existing installation](#upgrading-an-existing-installation). The attached source ZIP is the verified asset. GitHub also generates separate, generic source archives.

## Agent troubleshooting

If a shortcut already exists, the helper keeps it. Review the [skill](skills/beer-volcano/SKILL.md) alongside that copy before deciding which to use. Run `scripts/bv check` for status. To open Plex without starting transfers, use `scripts/bv open`. These steps also work without agentbrew.

The helper and skill files have automated checks. The interactive agent hosts still need a manual check after installation. See [Contributing](CONTRIBUTING.md) to report a problem.
