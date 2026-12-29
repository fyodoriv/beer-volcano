---
name: beer-volcano
description: Set up Beer Volcano, check its VPN status, open Plex or guide a movie or TV request on Mac or Windows. Use for setup and upgrades.
---

Handle the computer steps. Give the user a short status and one next action. Keep credentials in the native dialog. Never request them in chat, shell arguments, files or logs. Never change a Mac or PC VPN. An install, check or open request does not authorize starting or stopping transfers.

Check the operating system first. On a Mac, use the Mac sections. On Windows 11 x64, use [Windows](#windows). On any other system, say it is unsupported and stop.

## First use on Mac

Use the trusted project folder. Resolve this file and go up three directories to find it. Confirm that the folder contains `setup`, `scripts/bv` and INSTALL.md. If the skill was copied alone, use an existing trusted checkout. Follow [INSTALL.md](../../INSTALL.md) for prerequisites.

- For “Set up Beer Volcano”, run `./setup` from the project folder. Resolve any missing prerequisite using INSTALL.md. If Docker Desktop is installed but stopped, open it and retry after it is ready. Keep the folder for subsequent agent use.
- Leave the choice of connection to the user in the Mac dialog. **Require NordVPN** is the default and requires service credentials. **Use my own network…** requires explicit confirmation, skips all VPN checks and can allow unprotected transfers. Never opt out for the user or change modes after a failed check. If the dialog is closed, open **Connection settings** while stopped. Use `scripts/bv check` after setup.
- After the connection dialog, ask the user to choose audio and subtitle languages on the Mac. To change them later, open **Languages** in the menu or **Change** in Downloads. For the agent command, use the app verified by `scripts/bv check`. A new install goes in `~/Applications`. Setup can also reuse a copy in `/Applications`. With the menu running, use that app’s `Contents/MacOS/BeerVolcano` with `--action languages` to show the picker. Check `audio` and `subtitles` in status for the saved codes. Leave Plex account settings unchanged.
- For a status request or bare invocation, only run `scripts/bv check`. For development, see CONTRIBUTING.md. On a new library, help the user add the folders shown by **Media folders** in Plex. Preserve settings and shortcuts. A failed safety check can stop a running session. Report it and leave the session stopped.

## Windows

On Windows 11 x64 follow [Windows setup](../../INSTALL.md#windows). Run `.\setup.ps1` in the trusted checkout. Leave connection consent, credentials and language choices in the desktop dialogs. In the connection dialog, the user chooses **Save connection** for NordVPN. To manage their own network, they check **Use my own network instead**, save and confirm. Never opt out for them. Open Beer Volcano from Start. Use the installed app under `$env:LOCALAPPDATA\Beer Volcano\App\BeerVolcano.exe` with `--action actions` to list controls, `--action status` for recent tray status or `--action languages` for the picker. If status is unavailable, check the tray. Never infer protection from the connection preference. Leave transfers off unless requested. Skip the Mac sections.

## Both desktops

- **Seeding** is off by default. Stop the media apps before changing it in **Settings → Seeding**. Turning it on removes the upload ratio limit. Active downloads can still upload when seeding is off. On request, use `--action seeding` while stopped to open the confirmation. Check `seeding` in `--action status` afterward.
- **Activity** shows total download and upload speeds. Each matched transfer shows its own rates. Time left estimates the download only, before import and the Plex scan. Never guess a missing estimate.
- Use Plex’s full-screen control or the toolbar’s **Full screen** button. Toggle the window with **Control–Command–F** on Mac or **F11** on Windows. The browser icon opens Plex Web in your default browser.

## Everyday use

- To open Plex, run `scripts/bv open` on Mac or use the Windows executable with `--action plex`. Existing media plays with transfers off. The window contains **Downloads** and **Activity**.
- For a direct session request, use the verified Mac app’s `Contents/MacOS/BeerVolcano` or the Windows executable above. Both list controls with `--action actions`. Read `--action status` first. Only on explicit request, use `--action start` or `--action stop` once and verify status again. Keep the menu running. Starting may resume the queue and uploads. If rights are unclear, leave transfers off.
- Read the `connection` and `state` fields. For `nordvpn`, report download protection separately from the Mac VPN on Mac. On Windows, report download protection only. Stop the workflow if verification fails. For `self-managed`, explicitly report that VPN protection is unchecked and traffic may use the normal connection. Never infer protection from running apps.
- For a movie or season, open Downloads, find the title and check the year. Leave the rights confirmation to the person for each request. Never automate it. Do not add unverified sources. Check Activity before retrying.
- Use **Guide** for the optional local invitation editor. Saving and sharing stay with the organizer.
