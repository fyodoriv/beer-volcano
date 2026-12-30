---
name: beer-volcano
description: Set up Beer Volcano, check its VPN status, open Plex or guide a movie or TV request on Mac or Windows. Use for setup and upgrades.
---

Handle the computer steps. Give the user a short status and one next action. Keep credentials in the native dialog. Never request them in chat, shell arguments, files or logs. Never change a Mac or PC VPN. An install, check or open request does not authorize starting or stopping transfers.

Check the operating system first. Run `uname -s` alone and read the answer before any other command. `Darwin` is a Mac: use the Mac sections. `MINGW`, `MSYS`, `CYGWIN` or no `uname` means Windows: never run `scripts/bv`, and read the build and processor with `powershell -NoProfile -Command '[Environment]::OSVersion.Version.Build; $env:PROCESSOR_ARCHITECTURE'`. A build of 22000 or higher with `AMD64` is supported: use [Windows](#windows). Any other system or Windows is unsupported: say so, stop and run nothing else there.

Run only the commands in this skill or in [INSTALL.md](../../INSTALL.md), and only for what the user asked. Start transfers only when the user explicitly asks. `scripts/bv` takes only `check`, `setup` or `open`, with no other words. Run setup only when the user asks to set up, install or update. For an update, first ask the user to stop the media apps and quit Beer Volcano, then follow [Updates](../../INSTALL.md#updates). Never invent a command, move or delete their files, or call a media manager API. If neither has a command for the task, run nothing for it. Tell the user the one step to take in the app.

## First use on Mac

Use the trusted project folder. Resolve this file and go up three directories to find it. Confirm that the folder contains `setup`, `scripts/bv` and INSTALL.md. If the skill was copied alone, use an existing trusted checkout. Follow [INSTALL.md](../../INSTALL.md) for prerequisites.

- For “Set up Beer Volcano”, run `./setup` from the project folder. Resolve any missing prerequisite using INSTALL.md. If Docker Desktop is installed but stopped, open it and retry after it is ready. Keep the folder for subsequent agent use.
- Start with the VPN setup. Leave the choice to the user in the Mac dialog. The built-in VPN is the default and requires service credentials. NordVPN is the only supported built-in provider. **Use VPN outside Beer Volcano…** requires confirmation and is outside Beer Volcano’s control: no provider checks, no kill switch and possible unprotected transfers. Never opt out for the user or change modes after a failed check. If the dialog is closed, open **Connection settings** while stopped. Use `scripts/bv check` after setup.
- After the connection dialog, ask the user to choose audio and subtitle languages on the Mac. When the user asks to change one, run the `--action languages` command below yourself. They can also use **Languages** in the menu or **Change** in Downloads. For the agent command, use the app verified by `scripts/bv check`. A new install goes in `~/Applications`. Setup can also reuse a copy in `/Applications`. Open the app if the menu is not running, then use that app’s `Contents/MacOS/BeerVolcano` with `--action languages` to show the picker. Check `audio` and `subtitles` in status for the saved codes. Leave Plex account settings unchanged.
- For a status request or bare invocation, only run `scripts/bv check`. For development, see CONTRIBUTING.md. On a new library, help the user add the **Movies** and **TV Shows** folders from **Download and library folders** in Plex. Preserve settings and shortcuts. A failed safety check can stop a running session. Report it and leave the session stopped.

## Windows

On Windows 11 x64 follow [Windows setup](../../INSTALL.md#windows). Run `.\setup.ps1` in the trusted checkout. From Git Bash, run PowerShell lines with `powershell -NoProfile -Command '…'`, so setup is `powershell -NoProfile -Command '.\setup.ps1'`.

Never override the Windows script policy, on the first try or after a failure: no `-ExecutionPolicy` with any value (`RemoteSigned` too), no `Set-ExecutionPolicy`, no `Unblock-File`, no `PSExecutionPolicyPreference`. If Windows blocks `.\setup.ps1`, stop. Tell the user what Windows printed and let them decide what to do. Do not run the script another way.

Leave connection consent, credentials and language choices in the desktop dialogs. In the connection dialog, the user chooses **Save connection** for the built-in VPN. To manage their own network, they select **VPN outside Beer Volcano**, save and confirm. Never opt out for them. Open Beer Volcano from Start. Use the installed app under `$env:LOCALAPPDATA\Beer Volcano\App\BeerVolcano.exe` with `--action actions` to list controls, `--action status` for recent tray status or `--action languages` for the picker. If status is unavailable, check the tray. Never infer protection from the connection preference. Leave transfers off unless requested. Skip the Mac sections.

## Both desktops

- **Seeding** is off by default. Stop the media apps before changing it in **Settings → Seeding**. Turning it on removes the upload ratio limit. Active downloads can still upload when seeding is off. On request, use `--action seeding` while stopped to open the confirmation. Check `seeding` in `--action status` afterward.
- **Activity** shows total download and upload speeds. Each matched transfer shows its own rates. Time left estimates the download only, before import and the Plex scan. Never guess a missing estimate.
- Use Plex’s full-screen control or the toolbar’s **Full screen** button. Toggle the window with **Control–Command–F** on Mac or **F11** on Windows.

## Switching and recovery

- To switch connections, the user stops the media apps, waits for **Stopped**, opens **Connection settings**, chooses and confirms. Saving never starts transfers.
- Built-in VPN **Blocked**: leave the apps stopped. Check Docker Desktop, the internet and the service credentials. The user re-enters credentials in the dialog. Never change modes to get past a failed check.
- Own network: Beer Volcano cannot detect a VPN drop. Tell the user to stop the media apps, reconnect the VPN and check that it covers Docker before starting.

## Folders, titles and transfers

- **Download and library folders** sets each folder separately while stopped. Existing files are not moved. Point Plex at the **Movies** and **TV Shows** folders.
- **Open Plex** always uses the built-in window. The toolbar shows title status. Use **Downloads → My library** to check imported titles.
- Choose **↓ Download** near Play in the built-in Plex window. The picker checks local records. Open **Downloads** for activity and settings. **Find** searches outside before review.
- **Watch in Plex** opens Plex results after the library scan. The user chooses the library copy, then **Play**.
- **Pause** keeps files. **Resume** continues. **Delete download** deletes transfer files only, never the library. The manager can still search again. Leave the delete confirmation to the person.

## Everyday use

- To open Plex, run `scripts/bv open` on Mac or use the Windows executable with `--action plex`. Existing media plays with transfers off. The window contains **Downloads** and **Activity**.
- For a direct session request, use the verified Mac app’s `Contents/MacOS/BeerVolcano` or the Windows executable above. Both list controls with `--action actions`. Read `--action status` first. `scripts/bv check` does not replace it. Only on explicit request, use `--action start` or `--action stop` once and verify status again. Keep the menu running. Starting may resume the queue and uploads. If rights are unclear, leave transfers off.
- Read the `connection` and `state` fields. For `nordvpn`, report download protection separately from the Mac VPN on Mac. On Windows, report download protection only. Stop the workflow if verification fails. For `self-managed`, explicitly report that VPN protection is unchecked and traffic may use the normal connection. Never infer protection from running apps.
- With the menu or tray running, use `--action folders` for the two folder pickers or `--action settings` for all preferences. Leave folder choices to the user. Never move files for them during setup.
- Use `--action plex` to open the built-in Plex window. Pause, resume or change priority only for the selected transfer. Leave delete confirmation to the person. All episodes in a shared pack are affected.
- Check the year. If the title button is missing, search in **Downloads**. For a partial season, point to **Review missing** to find aired episodes without files. Click a season name to select episodes or choose **Review entire show** for missing aired episodes across regular seasons. Explain that a source can bundle episodes. For **Complete**, guide the person to play the season in Plex. Leave the rights confirmation to the person for each request. Never automate it. Do not add unverified sources. Check Activity before retrying.
- Use **Guide** for the optional local invitation editor. Saving and sharing stay with the organizer.
