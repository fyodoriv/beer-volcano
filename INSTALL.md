# Install or update Beer Volcano

This guide covers **Beer Volcano 0.9.0** on Mac and Windows. The volcano icon sits in the Mac menu bar or Windows system tray. The Plex toolbar has Back, Forward, Reload, **Full screen** and **Downloads**. If your controls look different, check the version in [app/Info.plist](app/Info.plist).

[Mac](#build-from-source) · [Windows](#windows) · [First session](#first-session) · [Languages](#languages) · [Troubleshooting](#troubleshooting) · [Updates](#updates)

## Set up

### Tell your agent

Paste this into Claude Code or Codex on your Mac or Windows PC. It is the same for both.

```text
Clone https://github.com/fyodoriv/beer-volcano and follow its AGENTS.md to set up Beer Volcano on this computer.
```

### Or run this in Terminal

On your Mac, in Terminal:

```sh
git clone https://github.com/fyodoriv/beer-volcano.git && cd beer-volcano && ./setup
```

On Windows, in PowerShell:

```powershell
git clone https://github.com/fyodoriv/beer-volcano.git; if ($?) { Set-Location beer-volcano; .\setup.ps1 }
```

### What setup does

**Before you start**, run Docker Desktop and install Plex Media Server on this computer. Check the [Mac](#build-from-source) or [Windows](#windows) requirements. Decide on your [VPN setup](#choose-a-connection) first.

1. Both routes download the source into `beer-volcano`. Mac runs `./setup`, which [checks your Mac](scripts/doctor.sh). Windows runs `.\setup.ps1`, which builds and tests the app.
2. Mac setup installs Beer Volcano in `~/Applications` or reuses a compatible copy. Windows setup installs it for your user and adds it to Start. Keep the cloned folder for the [agent skill](skills/beer-volcano/SKILL.md).
3. On first use, [choose a connection](#choose-a-connection) in the app’s dialog. Keep credentials out of chat. Then choose your [audio and subtitle languages](#languages).

**Setup never starts transfers.** If a running session fails a required safety check, the app requests a stop. When you’re ready, choose **Start media apps** from the volcano icon. Check the status for your chosen mode before requesting a title.

If setup stops, fix the reported problem and run it again inside the existing folder.

On either computer, use `/beer-volcano` in Claude Code or `$beer-volcano` in Codex to check status. The [first session](#first-session) shows the selected connection and whether Beer Volcano checks it.

## Build from source

Use a trusted Apple silicon Mac with macOS 13 or later. Choose a version of each dependency that supports your Mac.

1. Install Xcode Command Line Tools with `xcode-select --install` if needed. They include Git. Install [stable Rust and Cargo](https://rustup.rs/) for source builds. The first build downloads locked crates. The installed app needs no Rust tools.
2. Put [Docker Desktop](https://docs.docker.com/desktop/setup/install/mac-install/) in Applications. Open it and wait for the local engine to start.
3. Install [Plex Media Server](https://www.plex.tv/media-server-downloads/) on this Mac. Check that [local Plex Web](http://127.0.0.1:32400/web/) opens.
4. For the built-in VPN, have a subscription and [manual setup service credentials](https://support.nordvpn.com/hc/en-us/articles/19685514639633-How-to-find-your-service-credentials-for-manual-NordVPN-setup). Keep them out of chat and Terminal.

The build checks use fictional data. Local builds use ad hoc signing and have no Apple notarization. Keep macOS security protections enabled.

### Upgrading an existing installation

Stop the media services in the previous app and quit its menu before upgrading. Back up the app, settings and media. Keep just one installed copy.

If the previous version used different folder names, move its settings folder to `~/Library/Application Support/Beer Volcano` and its media folder to `~/Movies/Beer Volcano` while stopped. If either destination already exists, stop and check both copies. Never merge or overwrite folders. Update your Plex library paths before scanning. Open **Connection settings** again to refresh the service paths. Check **Download and library folders** before starting transfers.

## Windows

Use a trusted Windows 11 x64 PC. Each Windows user has separate settings. Run one media session per PC because the ports are shared.

1. Install [Docker Desktop](https://docs.docker.com/desktop/setup/install/windows-install/) in its default all-users location. Enable the WSL 2 backend and switch to Linux containers. Start Docker Desktop.
2. Install [Plex Media Server](https://www.plex.tv/media-server-downloads/) on this PC. Open [local Plex Web](http://127.0.0.1:32400/web/) to check it.
3. Install Git, the [.NET 10 x64 SDK](https://dotnet.microsoft.com/download/dotnet/10.0), [Rust with MSVC](https://rustup.rs/), Visual Studio Build Tools with Desktop development with C++ and the [WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Use a standard x64 PowerShell window. Keep script and system security policies enabled. If Windows blocks `.\setup.ps1`, see [Troubleshooting](#troubleshooting).

Use the [agent prompt](#tell-your-agent), or open PowerShell in the trusted source folder and run `.\setup.ps1`. The script checks Docker, builds and tests the app, adds **Beer Volcano** to Start and opens setup. The build can briefly show test windows. A local build has no publisher signature. Use only trusted, verified source.

Choose a connection and both languages. Leave the services off until you are ready. Open **Settings** on the toolbar or use the tray icon. Open **Download and library folders** and add **Movies** and **TV Shows** to Plex. The default location is the **Beer Volcano** folder in Videos. Use **Downloads** in the toolbar to hide or reopen the panel. Closing the window keeps the tray and checks running. Stop the apps before choosing **Quit menu**.

For [updates](#updates), stop the services, quit the tray app and rerun setup from the new [verified source](#verify-your-first-download). The installed program lives in `%LOCALAPPDATA%\Beer Volcano\App`. Keep the sibling **Data** folder and Videos folder. Removing them can erase settings, the queue and media.

CI tests Windows startup and the controls without credentials. A separate Linux x64 runner exercises isolated Docker setup. Verify Docker Desktop on your PC before relying on transfers. In built-in mode, Beer Volcano checks the download connection separately from your PC’s VPN.

## First session

Read the [authorized-use rules](README.md#before-you-request-anything) and [local storage details](SECURITY.md#local-data). Starting can resume old transfers. Leave the services stopped if you cannot verify the queue, sources or existing monitors. Keep automatic watchlist imports off.

### Choose a connection

Choose this first. There are two ways to connect:

| Connection | What Beer Volcano does | What you do |
| --- | --- | --- |
| **Built-in VPN** (default) | Checks the connection. A failed check blocks startup or stops the media apps. | Use a NordVPN subscription. It is the only built-in provider today. |
| **Your own VPN or network** | No provider checks or kill switch. | Protect your connection yourself. |

**Set up on Mac.** Select **Choose VPN**. For the built-in VPN, enter your service username and password and choose **Use built-in VPN**. For your own network, leave the fields empty, choose **Use VPN outside Beer Volcano…** and confirm the warning.

**Set up on Windows.** Select **Choose VPN**. For the built-in VPN, enter your service username and password and choose **Save connection**. For your own network, leave the fields empty, select **VPN outside Beer Volcano**, choose **Save connection** and confirm the warning.

With your own network, check that your VPN or network covers [Docker Desktop traffic](https://docs.docker.com/desktop/features/networking/) before you start.

**Switch later.** Choose **Stop media apps** and wait for **Stopped**. Open **Connection settings**, choose the other connection and confirm. Saving never starts transfers. Your queue and media stay. Saved VPN credentials stay in their private files, but your own network mode does not use them.

**Recover the built-in VPN.** If you see **Blocked**, leave the apps stopped. Check Docker Desktop and your internet. Open **Connection settings** and enter your service credentials again. Then choose **Start media apps**. Beer Volcano never changes modes for you.

**Recover your own network.** Beer Volcano cannot tell when your VPN drops. Choose **Stop media apps** right away. Reconnect your VPN and check that it covers Docker Desktop. Then start again.

### Connect once

1. Save your connection choice. Leave transfers off until you have checked your library and sources.
2. Open [**Download and library folders**](#download-and-library-folders). In Plex Media Server, add the **Movies** and **TV Shows** folders as separate libraries.
3. Choose **Open Plex** to sign in. You can play your library with transfers stopped.

### Download and library folders

Stop the media apps first. Then open **Download and library folders** and choose each folder separately.

- The download folder holds transfers.
- The library folder holds **Movies** and **TV Shows** for Plex.
- By default, both are in the **Beer Volcano** folder in Movies on Mac or Videos on Windows.

Beer Volcano leaves existing files in place. Keep both current folders connected. Finish or remove pending downloads before changing the download folder. To change a library that already contains media, first copy **Movies** and **TV Shows** into the new folder. Keep the originals until you have checked both copies. Update the folder paths in Plex and scan your libraries.

**If a drive is missing**, leave the media apps stopped. Reconnect the drive or restore both folders from a backup to their original locations. On Mac, check the volume name. On Windows, check the drive letter. Verify that **complete** and **incomplete** are in Downloads and that **Movies** and **TV Shows** are in your library. Then try again. Beer Volcano blocks a switch while it cannot check the old folders. An empty replacement could cause a second download.

### Start and check the connection

Choose **Start media apps**. The first run can take several minutes while Docker fetches software. Wait for **Running**. With the built-in VPN, check for **Download apps · Protected**. For your own network, **Not checked** means Beer Volcano cannot confirm VPN protection.

On Mac, **This Mac · Disconnected** can be normal. It describes the separate Mac VPN. Windows shows only the download connection. See the [example menu](docs/screenshots/session.png).

On first use, set local logins in the media managers when prompted. Open **Advanced tools → Search sources** and configure only sources that permit automated access and sharing. There are no bundled sources.

### Request a movie or season

1. [Open the title in Plex](#follow-a-title) and choose **↓ Download**. If the title is new, choose **Find download** to search outside your library.
2. Check the year. For **Complete**, open the season in Plex and press **Play**. For a partial season, select **Review missing**. For a new request, choose **Review movie** or **Review season**. To choose individual episodes or the whole show, use the options below.
3. Read the [permission prompt](docs/screenshots/review.png). Choose **Cancel** if unsure. Otherwise choose **I have permission · Request**.
4. Choose **View downloads** and check [Activity](docs/screenshots/activity.png). It shows total speeds and each matched transfer’s speed. Time left covers only the download. Import and the Plex scan take longer.

| What you want | What to choose |
| --- | --- |
| One movie | **Review movie** |
| One season | **Review season**. This searches for missing episodes that have aired. |
| The rest of a season | **Review missing**. Active downloads are skipped. |
| A few episodes | Select the season name. Tick the episodes you want. When the episode list is unavailable, tap the number shortcuts or enter numbers separated by commas. Check the list before confirming. |
| Every regular season | **Review entire show**. Skip specials and future episodes. |

Missing, selected and whole-show requests are one-time searches. They skip files you have, queued episodes and episodes without a past air date. A search targets the selected episodes. A source can bundle other episodes in a pack. Only confirm if you have permission for the files. If a new show is still loading its episode list, check the title again before retrying.

To end the session, choose **Stop media apps**. Wait for **Stopped**, then choose **Quit** on Mac or **Quit menu** on Windows. Closing the Plex window leaves transfers running.

### Follow a title

Choose **Open Plex**. With Downloads closed, the toolbar shows the current title’s local status when the media apps are running. The **↓ Download** button appears near Play or the title. It opens a picker over the page. Your TV and other browsers stay unchanged.

Open **Downloads** in the toolbar for **Activity**, **My library** and **Settings**. Filter the library by title. Open a show and select a season to check individual episodes. VPN verification and the seeding preference appear together. On Mac, **Shift–Command–R** also works. If the button is missing or the title is wrong, type the title in **Downloads** and choose **Find**. This searches outside your computer.

### Manage a download

Check the title picker in Plex or **Downloads → Activity**. Each transfer shows its progress, remaining bytes, speed and estimated time when available. These controls appear for transfers that Beer Volcano can match to one movie or season. If multiple episodes share one download, the controls affect the whole pack.

- **Pause** stops the transfer and keeps its files.
- **Resume** continues a paused download when Transmission confirms there are bytes left. A finished transfer cannot be resumed because it could start seeding.
- Choose **High**, **Normal** or **Low** priority to change how Transmission shares bandwidth. High priority cannot guarantee a speed.
- **Delete download** asks you to confirm. It deletes only the transfer files and leaves your library alone. The media manager can still search for the title again.

### Seeding

**Seeding** is off by default. Stop the media apps before changing it in **Settings → Seeding**. Turning it on removes the upload ratio limit. Active downloads can still upload when seeding is off. A custom Transmission ratio stays in effect until you change this setting. Individual transfer overrides can differ.

### Watch in Plex

After import and a library scan, choose **Watch in Plex**. It opens Plex results for the title. Choose your library copy, then **Play**.

**Open Plex** and **Watch in Plex** always use the built-in window. Older browser preferences are ignored. Use **Downloads → Settings** to change the connection, folders, languages or seeding.

For full screen, use Plex’s control or the toolbar’s **Full screen** button. You can also press **Control–Command–F** on Mac or **F11** on Windows.

### If downloads are unavailable

If startup fails, open **Guide** from the Mac menu bar or Windows **Settings**. Follow **Privacy and troubleshooting**. Check **Download apps** on both platforms. On Mac, **This Mac** tracks a separate connection. Windows only shows the download connection.

In the Plex window, **Downloads → Start apps** starts the media services and may resume saved downloads and uploads. If you see **Blocked**, review **Connection settings** before restarting. A failed connection check disables search. Check the selected mode and wait for **Running** before refreshing Downloads.

## Languages

Choose **Preferred audio** and **Preferred subtitles**, then **Save languages**. Both start in English. **Cancel** keeps your previous choices. Each Mac or Windows user has separate preferences.

Change either choice from the volcano icon under **Languages** or in **Downloads → Change** beside Plex. You can save while stopped. The app applies subtitle changes when the services next run. Saving never starts a transfer.

- **Audio** helps rank releases for new movies and new shows within the quality settings. Your choice ranks ahead of English. Other audio can still appear if the release lacks accurate language information or neither language is available. Existing shows keep their original profile.
- **Subtitles** asks for English and your chosen language, including for titles using the managed profile. Add authorized providers in **Advanced tools → Subtitles**. Setup enables embedded subtitles. Availability varies. If the app cannot apply a change, check Bazarr and save again. Custom profiles need manual configuration.
- **Playback** stays under your control in Plex. Choose tracks in the player for the current video. For account defaults, open **Settings → Account** in the built-in Plex window. See [Audio & Subtitle Settings](https://support.plex.tv/articles/204985278-account-audio-subtitle-language-settings/). Saving in Beer Volcano leaves your Plex account unchanged.

## Troubleshooting

| What you see | What to do |
| --- | --- |
| Build stops before the app opens | On Mac, run `bash scripts/doctor.sh`. On Windows, rerun `.\setup.ps1` and read the message. Check the named tool and Docker Desktop. |
| Windows will not run `.\setup.ps1` because scripts are disabled | Windows blocks scripts by default. [Microsoft explains the script policies](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_execution_policies). You may allow scripts for your own account: in a PowerShell window you opened yourself, run `Set-ExecutionPolicy -Scope CurrentUser RemoteSigned`, then `.\setup.ps1` again. `RemoteSigned` still blocks the scripts from a downloaded ZIP; clone the source with Git instead. A company policy can still block scripts; then ask your administrator. An agent may not change the policy or get around it. |
| **Blocked** | Follow the [recovery steps](#choose-a-connection) for your connection. Retry only after you fix the issue. |
| **Settings changed. Repeat setup.** | Stop the services. Review the new settings or image pins, then save **Connection settings** again. |
| No Downloads panel in the browser | Choose **Open Plex** from Beer Volcano. The panel is only in the Mac and Windows apps. |
| No results or no transfer | Check the year, source permissions, configured indexers and release limits. Avoid duplicate requests. |
| Transfer finished but Plex shows nothing | Check the import in Radarr or Sonarr. Confirm the library folder, then scan the matching Plex library. |

If the issue persists, [report it without private data](CONTRIBUTING.md).

## Service reference

With the media apps running, choose the volcano icon in the Mac menu bar or Windows tray and open **Advanced tools**. Use these services for configuration. Review new requests in the Plex window.

| Menu item | Service | Purpose |
| --- | --- | --- |
| Add a movie | Radarr | Movie profiles and imports |
| Add a show | Sonarr | TV seasons and episode imports |
| Search sources | Prowlarr | Authorized indexers |
| Transfer queue | Transmission | Transfer queue and upload settings |
| Subtitles | Bazarr | Subtitle providers |

In built-in mode, all five services use the VPN. The **Downloads** button in the Plex window opens the companion panel. Direct changes in the service interfaces can bypass its confirmation step.

## Updates

Beer Volcano is built from source. Check [Releases](https://github.com/fyodoriv/beer-volcano/releases) before using the verification commands below. They require a published, immutable release with a named source ZIP. A branch checkout and GitHub’s generic source archives do not carry that release verification.

For an update, stop the media apps and quit Beer Volcano. Back up your private settings and media. Build the reviewed source in a separate folder. On Mac, keep your current bundle and replace it only after the new build passes its checks. On Windows, run `.\setup.ps1` from the new folder. It tests the new build before replacing the app. Repeat setup while stopped if the pinned images changed.

### Verify your first download

Download the named source ZIP from the [latest release](https://github.com/fyodoriv/beer-volcano/releases). Use the current [GitHub CLI](https://cli.github.com/) signed in to GitHub. In the download folder, run the commands for your computer together. They verify the exact release asset and the workflow that built it.

On Mac:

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

On Windows, in PowerShell:

~~~powershell
& {
  $ErrorActionPreference = 'Stop'
  $repo = 'fyodoriv/beer-volcano'
  $tag = gh api "repos/$repo/releases/latest" --jq 'select(.immutable) | .tag_name'
  if (-not $tag) { throw 'No immutable release.' }
  $asset = "Beer-Volcano-$tag-source.zip"
  gh release verify-asset $tag $asset -R $repo
  if ($LASTEXITCODE) { throw 'Release check failed.' }
  $commit = gh api "repos/$repo/commits/$tag" --jq .sha
  if ($LASTEXITCODE) { throw 'Commit lookup failed.' }
  gh attestation verify $asset --repo $repo --deny-self-hosted-runners --signer-workflow "$repo/.github/workflows/ci.yml" --source-ref refs/heads/main --source-digest $commit
  if ($LASTEXITCODE) { throw 'Attestation check failed.' }
}
~~~

Extract the archive only if both checks pass. Continue with [Build from source](#build-from-source) or the [Windows steps](#windows), using the extracted folder instead of cloning.

### Verify an update

Use **Watch → Custom → Releases** on GitHub for notifications. On Mac, from a trusted copy of this repository, use Rust, Cargo and a current [GitHub CLI](https://cli.github.com/) signed in to GitHub.

~~~sh
bash scripts/update.sh
~~~

The command checks the latest immutable release, the archive's GitHub provenance, its commit on the main workflow and its SHA-256 checksum. It extracts verified source into a new folder in Downloads. It never executes the download or changes your installed app. If verification fails, keep your current copy and check [security guidance](SECURITY.md).

On Windows, repeat [the download check](#verify-your-first-download). Review the changes and follow the [Mac](#upgrading-an-existing-installation) or [Windows](#windows) upgrade steps. The attached source ZIP is the verified asset. GitHub also generates separate, generic source archives.

## Agent troubleshooting

Both installers keep existing shortcuts. Keep the source folder in place and start a new agent session if the shortcut is missing. Review the [skill](skills/beer-volcano/SKILL.md) alongside that copy before deciding which to use. On Mac, run `scripts/bv check` for status. To open Plex without starting transfers, use `scripts/bv open`. These steps also work without agentbrew. On Windows, run `& "$env:LOCALAPPDATA\Beer Volcano\App\BeerVolcano.exe" --action status` for recent tray status.

The helper and skill files have automated checks. The interactive agent hosts still need a manual check after installation. See [Contributing](CONTRIBUTING.md) to report a problem.
