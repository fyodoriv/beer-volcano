# Beer Volcano project plan

## User stories

**1. Find a movie.** I want to search Plex, open the right movie and download it without typing its name a second time.

- Check the title and year. Show whether I have it or it is already downloading. Require my permission before requesting it. Cancel and a changed selection send nothing.

**2. Get a season or show.** I want to choose one season or every regular season from a show page.

- Show counts by season. Let me request the missing aired episodes in the selected scope. Keep existing files, queued episodes, specials and unaired episodes out of a whole-show search. Show the scope before confirmation.

**3. Choose episodes.** I want to pick specific episodes without downloading their entire season.

- Show episode numbers, titles when available, and status. Let me select nonconsecutive episodes and review the exact list. Test episodes 1 and 3 with episode 2 already present. Do not request 2.

**4. Follow and manage downloads.** I want to see what I have, what is downloading and how much remains for each movie, show, season and episode, beside the title in Plex and in one Beer Volcano library and activity view.

- Show progress, bytes left, speed and estimated time. Mark unavailable data honestly. Count a shared pack once. Let me pause, resume, delete or change priority in either view. Show the impact of a shared transfer. Confirm deletion and keep imported files. Reject stale controls.

**5. Change settings in one place.** I want one settings screen for connection, folders, languages and seeding.

- Keep all groups reachable from the same window. Show why a setting needs stopped services. Saving settings must never start transfers.

**6. Check protection at a glance.** I want to see whether seeding is disabled and the VPN covers all download services.

- Display both together. Distinguish verified protection, unchecked connections and stopped or failed checks. Never infer protection from the saved preference. Distinguish seeding after completion from uploads during a download.

**7. Open the same Plex everywhere in Beer Volcano.** I want every Beer Volcano playback entry to open the built-in Plex window so I always have the same controls.

- Ignore old browser preferences. Remove playback choices and browser shortcuts. Keep normal sign-in and help links. Leave other Plex clients alone.

### Acceptance checks

Hypothesis — A single Plex entry, explicit episode choices and one activity view remove duplicate searches and make the scope of each action visible.

Measurement — Run `heavy-run --browser bash scripts/check.sh` on Mac and `./windows/check.ps1` on Windows. Exercise the seven stories with fictional titles and disconnected test services. Inspect request bodies and the queue before and after each action.

Success — All seven stories work on both desktops. Zero unconfirmed adds or deletions, zero unrelated transfers changed and zero external playback routes.

Pivot — Hold release on one scope or consent error, one incorrect protection claim or any failed desktop check.

Anchor — [Request and watch with little effort](VISION.md) and [the permission check](INSTALL.md#request-a-movie-or-season).

### Offline proof for each story

Compare the season picker at `ee47a00` with the current desktop checks. The [Mac picker tests](app/PlexWindow.swift) and [Windows title tests](windows/Program.cs) use fictional titles. Both record messages from the local panel. The [request tests](tests/requests.rs) check what reaches each service.

| Story | Earlier behavior | Check on this revision |
| --- | --- | --- |
| Movie | Review a title | Cancel or click with a script. No request leaves the picker. Check duplicates with `movie_duplicate_and_profile`. |
| Season or show | Season 5 needed Find, expand and review. No entire show action. | Find and review Season 5 directly. Cancel the entire show, then confirm it twice. Both hosts must receive exactly one confirmed series request. |
| Episodes | Season only | Select 1 and 3. In `episode_requests_search_only_the_confirmed_scope`, expect IDs 21 and 23. The whole show adds only 11 from the other season. |
| Manage | No library list or priority | Check episode status and remaining bytes. Change priority and test stale controls with `wrong_stale_or_unconfirmed_controls_write_nothing`. |
| Settings | Separate dialogs | Open settings from Downloads. Check the settings window on Mac and `CheckSettingsSurfaces` on Windows. No start on save. |
| Protection | VPN alone in Downloads | Check the VPN and seeding lines together. Changing the saved mode must invalidate the previous check. |
| Playback | Optional external player | Check the built-in toolbar and full screen. Languages describes playback defaults in Plex without opening a browser. |

## Current status · December 30, 2026

**Beer Volcano 0.9.0 is available as a [source beta](https://github.com/fyodoriv/beer-volcano/releases/latest).** Build the app on an Apple silicon Mac or Windows 11 x64. The code and documentation use the [Apache License 2.0](LICENSE).

### What works today

- **Mac.** A monochrome volcano marks the menu bar. The native Plex toolbar keeps navigation and Downloads in one row. In built-in mode, Settings show download protection and the Mac connection separately.
- **Windows.** The [Windows setup](INSTALL.md#windows) installs a tray app with the same Downloads panel and request checks.
- **VPN choice.** Use the built-in VPN (NordVPN only, for now) or your own network. The [setup guide](INSTALL.md#choose-a-connection) explains setup, switching and recovery.

- **Setup.** One [agent prompt](INSTALL.md#tell-your-agent) covers Mac and Windows. [One command](INSTALL.md#or-run-this-in-terminal) on each checks the computer and installs the app. Starting the media services is a separate step.
- **Languages.** Choose audio and subtitles on first use. Change them anytime in **Languages** or beside Plex in **Downloads**. [See how language preferences work](INSTALL.md#languages).
- **Requests.** Choose the volcano icon in the Mac menu bar or Windows tray, then **Open Plex**. Choose **↓ Download** on a title. Open **Downloads** in the toolbar for activity and settings. Review the exact movie, series, season or episode list and confirm permission before sending the request. The button appears only in the built-in Plex window. Playback starts after import and a library scan.
- **Transfers.** **Activity** shows total download and upload speeds. Each matched transfer shows its own rates. The estimate covers downloading. Import and the Plex scan take extra time.
- **Seeding** is off by default. Stop the media apps before changing it in **Settings → Seeding**. Turning it on removes the upload ratio limit. Active downloads can still upload when seeding is off.
- **Playback controls.** Use Plex’s full-screen control or the toolbar’s **Full screen** button. Toggle the window with **Control–Command–F** on Mac or **F11** on Windows. All playback opens in the built-in window.
- **Releases.** Each push to `main` runs source and history checks, Apple silicon and Windows builds, the x64 service test and service image checks. When all pass, GitHub publishes a source ZIP with a checksum and build attestation. [Verifying an update](INSTALL.md#verify-an-update) leaves the installed app alone.

### In this update

These ship when both desktops pass the checks in the latest experiment, **Follow a title in Plex**.

- [Separate download and library folders](INSTALL.md#download-and-library-folders).
- [Built-in Plex playback](INSTALL.md#watch-in-plex) and **Watch in Plex** for imported titles.
- [A Downloads panel that follows the open Plex title](INSTALL.md#follow-a-title).
- [Pause, Resume and Delete download](INSTALL.md#manage-a-download).
- A subtle eruption behind the Mac menu icon and ten Windows icon sizes.

## Vision and design

People can go from a title to playback on Mac and Windows. Both apps offer the same features with controls that feel familiar on each platform.

- **Mac** follows the [Apple Human Interface Guidelines](https://developer.apple.com/design/human-interface-guidelines/).
- **Windows** follows [native Windows conventions](https://learn.microsoft.com/windows/apps/design/).
- **VPN first.** People choose their connection before anything downloads.
- **Plain words.** Name a provider only where people must act on it.
- **No surprises.** Nothing starts, searches outside or deletes without a clear choice.

### Release checks and next steps

The source ZIP and locally built apps must each include the same license and [notice](NOTICE.md). Verify the released archive against the published commit. The artwork and third-party software have separate terms.

**Later.** Downloadable apps depend on signing: Developer ID and notarization for Mac, a publisher signature for Windows. Automatic installation remains a separate decision.

## Experiment history

The entries below preserve the original goals and results. Earlier prototypes include ideas that the public beta replaced.

## 2026-12-26 · Public source beta

**Hypothesis** — A separate source tree with one recognizable name makes it possible to build the player on a clean Mac without any developer account data.

**Measurement** — Run `bash scripts/check.sh` on Apple silicon with the pinned images. Check the application bundle, its icons, the extracted ZIP and the published Git tree.

**Success** — One app name and identifier across the bundle, setup and menu. All ten icon sizes present. No automatic downloads, personal files, machine paths or credentials. Public Git head matches the tested commit.

**Pivot** — Stop publication on any privacy, identity or build failure. Keep distribution at source beta until Developer ID signing and notarization are available.

**Anchor** — [Apple app icons](https://developer.apple.com/design/human-interface-guidelines/app-icons) and [GitHub repository visibility](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/managing-repository-settings/setting-repository-visibility).

1. Isolate the application source and artwork.
2. Apply the new identity and test the packaged player.
3. Scan the release tree and verify public access.

The source tree includes only the app, its own artwork, documentation, packaging scripts and checks. The build creates a standalone Beer Volcano bundle with a separate per-user storage directory.

The Apple silicon build passed offline initialization with empty libraries, ten icon sizes, both menu states, request controls and the extracted ZIP test. Source and package privacy checks passed. The published branch can be checked with `git ls-remote https://github.com/fyodoriv/beer-volcano.git refs/heads/main`.

## 2026-12-27 • Download on a Mac Plex title page

**Superseded in 0.5.0.** The public app uses the [request panel](INSTALL.md#request-a-movie-or-season) instead of adding a button to Plex pages.

Hypothesis — One deliberate click on an unambiguous movie can submit it in the Mac Plex window and keep its progress visible. The previous selector missed some primary title layouts and the old UI required a second search confirmation for every title.

Measurement — Run request tests and WebKit fixtures covering the current primary title layout, page changes, a stopped session, duplicate titles, partial search results, seasons and progress. Compare a read-only queue check before and after installation. Use isolated data for adds.

Success — One click for a unique movie title with a matching year during a verified session. No automatic writes on navigation, ambiguous dates, partial lookups or a stopped session. Status updates on an eight-second interval. Keep all five live apps and the gateway intact. Pivot to a manual picker on uncertain matches.

Anchor — Installed Plex Web 4.162.1 primary title layout and https://support.plex.tv/articles/downloads-overview/

Result — Version 0.4.0 passed all ten request tests and the packaged WebKit and offline startup checks. In an isolated browser test, one trusted click submitted one exact movie request and showed progress. Navigation cancelled a pending match. Season selection, synthetic click rejection and the stopped-session guard passed. Live submission from a signed-in Plex account remains untested.

## 2026-12-27 • Release integrity and updates

Hypothesis — A protected default branch, versioned release workflow, explicit reuse terms and reviewed update proposals can prevent unchecked publication and make upgrades reproducible.

Measurement — Run the local offline gate, the full-history privacy check and the repository CI workflow. Compare the release archive and attestation with the tested Git commit. Check branch and dependency settings through the GitHub API.

Success — All known public refs pass history checks. Zero broad credentials in build jobs. Every main push runs privacy, app and package checks before publication. No release from pull requests. One verified release for the first passing main change. Updates preserve explicit start and VPN controls.

Pivot — Stop publication on a failed gate, identity mismatch or missing provenance. Preserve existing history. Keep distribution source-only unless a different release format is approved.

Anchor — GitHub Actions secure use reference, https://docs.github.com/en/actions/reference/security/secure-use

Local result — Full-history and staged-file scans, the six image pins, offline Docker setup, WebKit checks and extracted app signature passed. The update test rejected five invalid fixtures and accepted one verified fixture. Hosted checks and release provenance are recorded in GitHub Actions for each main change.

## 2026-12-27 • Authorized use in the public app

Hypothesis — People can browse an unmodified Plex page and review permission for one movie or season before the companion sends a request. This removes the implicit link between seeing a title and having permission to copy it.

Measurement — Run `cargo test --locked --test requests` and `heavy-run --browser bash scripts/check.sh`. Use local fixtures to count writes on search, cancellation, missing permission, automatic submissions, whole-series requests and approved selections. Check the packaged browser for injected scripts.

Success — Zero changes to Plex pages, zero writes without deliberate authorization, one request per approved selection and no monitoring of future seasons. Show the permission and upload warning before confirmation.

Pivot — Keep publication on hold if one unconfirmed write or one injected script remains. Permission is a user declaration. The app cannot independently determine legal rights.

Anchor — Canada Copyright Act section 27(2.3)–(2.4), https://laws-lois.justice.gc.ca/eng/acts/C-42/section-27.html and Plex Terms of Service, https://www.plex.tv/about/privacy-legal/plex-terms-of-service/

Local result — The original handler failed the new permission tests. The revised app and extracted ZIP passed with zero injected scripts, zero requests on cancellation, an expired review or a synthetic confirmation, and one request on approval. Ten request tests, four delivery tests and the offline Docker and WebKit checks passed. These tests use fixtures. They do not establish rights to third-party media.

## 2026-12-27 • Preview documentation and screenshots

Hypothesis — A visible source preview, three illustrated tasks and a tested installation path will help readers try the public app without looking for an unpublished release or opening a live transfer.

Measurement — Run the README checker, validate local links and PNGs, build a clean checkout with `bash scripts/setup.sh`, then check the published branch and repository description through GitHub.

Success — Three real WebKit views with fixture data, zero private records, zero broken local links and one successful clean build. The first-run path must work with zero published releases.

Pivot — Remove an unverified image or claim. Hold the About link until the documented preview and screenshots are reachable. Keep the protected branch and the release draft unchanged.

Anchor — The installation script, the packaged menu and request panel, and https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-readmes

Local result — A clean checkout built successfully and passed the doctor and signature checks. The README checker went from six findings to zero. The offline gate passed, including the three fixture screenshots and the saved request counts. Negative checks rejected missing pages, missing headings, changed counts and EXIF metadata. The running app and the installation scripts were unchanged.

## 2026-12-27 • Independent groups and product naming

Hypothesis — A name inspired by the Flying Spaghetti Monster and a local invitation in the existing guide can help independent groups organize without a membership service or a new daily workflow.

Measurement — Run `heavy-run --browser bash scripts/check.sh`, replay the offline guide in a clean browser context, compare a downloaded invitation to synthetic input, and verify the public branch and screenshot. Check fresh and legacy data roots with temporary folders.

Success — One consistent public name in app, command, docs and release asset. Zero changes to existing media or credentials. Zero new daily menu actions. One usable invitation with no network requests, central directory, account or automatic sharing.

Pivot — Do not publish if the original library is lost, the guide contacts an external service by itself or the app requires community participation. Keep the repository address and bundle identifier stable by default.

Anchor — https://www.spaghettimonster.org/about/ and the app’s existing Guide action.

Local result — Beer Volcano passed the fresh and legacy folder checks, WebKit controls, isolated service setup and extracted ZIP verification. The local invitation editor rejected blank input and exported the expected text with zero external requests in four browser checks. The menu action list stayed unchanged.

## 2026-12-27 • One agent setup command

Hypothesis — One request to an agent can guide a fresh user to the native setup dialog, then return a short status on repeat use.
Measurement — Run cargo test --locked --test onboarding and heavy-run --browser bash scripts/check.sh. Exercise missing tools, a fresh build, an installed copy, an earlier installation, conflicts and repeated setup using isolated fixtures.
Success — One agent entry point. Zero rebuilds on repeat setup. Zero automatic transfer starts, credential requests in chat, replaced installs or automatic permission confirmations. The source archive includes the skill.
Pivot — Withhold the change on a failed offline or privacy gate, a duplicate install or an unverified app launch.
Anchor — INSTALL.md, app/Session.swift and the existing menu registry.

Result — Five onboarding scenarios, the skill validator and the full Mac gate passed. A temporary home received the real signed build and both skill links. Its action registry passed twice. The launch and account state in that test were simulated. No credentials were entered. Interactive agent clients and a live first connection still need user testing.

## 2026-12-27 • Beer Volcano

Hypothesis — Naming the app, menu, setup command and update artifacts Beer Volcano lets a user find the same product at each step without losing an existing installation.
Measurement — Run `heavy-run --browser bash scripts/check.sh`. Check the app name, command, previous installation paths, package and agent setup. Render ten labelled icon concepts and verify that every full-size icon has the name and signature.
Success — One app per Mac, 10 distinct concepts, zero duplicate installs, zero lost settings and zero failed required checks.
Pivot — Hold rollout on any duplicate, changed data path for an existing setup, or failed verification. Keep stable installation identifiers and allow rollback.
Anchor — The [Church of the Flying Spaghetti Monster](https://www.spaghettimonster.org/) describes a Beer Volcano in the afterlife. The app is independent of the Church.

Result — The Beer Volcano build passed fresh setup, both legacy data locations, isolation, WebKit, menu states and signed ZIP checks. Six onboarding tests passed. The selected Foam Peak artwork uses a film frame. The menu screenshot uses simulated status. The name does not imply Church affiliation.

## 2026-12-27 • Cinema icon review

The owner replaced the initial signed concept with a request for 20 unsigned alternatives. Final artwork is pending review.
Hypothesis — Removing the handwritten signature and testing the film mark at small sizes will give the title and symbol more room.
Measurement — Render each SVG at 1024 pixels, inspect the contact sheet and the 16, 32 and 48 pixel samples, then run `heavy-run --browser bash scripts/check.sh`.
Success — 20 distinct designs, 20 matching vector and raster pairs, zero handwritten signatures. Keep the app code signature intact.
Pivot — Hold final selection if any signature remains or any icon fails to render.
Anchor — The requested Foam Peak design uses cinema imagery and the Beer Volcano name.

Result — Rendered and inspected the 20 cinema concepts and 10 Close-up variations. All 30 PNG and SVG pairs passed the size, title and distinctness checks. Removed the handwritten signature from the draft artwork and regenerated the menu screenshot. The Mac build and extracted app passed signature verification. Final icon selection stays open.

## 2026-12-27 · One application name

**Hypothesis** — A single Beer Volcano identity lets users recognize the same download, app and setup command. Earlier builds used different labels across these surfaces.

**Measurement** — Run `cargo test --locked --test privacy` and `heavy-run --browser bash scripts/check.sh`. Check tracked names and text, the bundle, the extracted archive and the setup command.

**Success** — One app name, one matching bundle ID, zero retired labels in the current tree and zero failed offline checks.

**Pivot** — Hold the affected build on one inconsistent name, one overwritten settings folder or one failed check.

**Anchor** — [Apple bundle identifiers](https://developer.apple.com/documentation/bundleresources/information-property-list/cfbundleidentifier).

## 2026-12-27 · One-step setup

**Hypothesis** — One command in the source folder and a four-word request to an agent can use the same installer. A second invocation should reuse the first installation.

**Measurement** — Run `cargo test --locked --test onboarding` and `heavy-run --browser bash scripts/check.sh`. Exercise a fresh test home, an existing session, duplicate installs and missing prerequisites.

**Success** — One executable command, one sentence, one build for two fresh setup runs, zero replaced shortcuts and zero transfer actions.

**Pivot** — Hold delivery if setup starts a transfer, replaces an installation, exposes a credential or requires another build command.

**Anchor** — The owner asked for a short Terminal command and one short sentence for agents. The existing setup guide keeps service credentials in the native Mac dialog.

## 2026-12-28 · Setup from an empty folder

**Hypothesis** — Including the repository in the agent prompt removes the manual download step. A Terminal user can reach the same installer with one command.

**Measurement** — Run `cargo test --locked --test onboarding` and `heavy-run --browser bash scripts/check.sh`. Check the documented command in an empty folder with a disposable clone and a test installer.

**Success** — Both guides give one self-contained agent sentence followed by one clone-and-run command. Both select the intended source version. Setup changes zero transfers.

**Pivot** — Revise the instructions if either route needs a separate download step, targets the wrong branch or fails an onboarding check.

**Anchor** — The owner requested a single agent prompt, a manual alternative and an explanation of what the [installer](scripts/bv) changes.

## 2026-12-28 · First install and one logo

**Hypothesis** — A new user can build from a fresh clone without an extra SVG tool. Generating every app mark from one source prevents the README, menu, guide and Finder from showing different artwork.

**Measurement** — Run `cargo test --locked --test privacy`, `cargo test --locked --test onboarding` and `heavy-run --browser bash scripts/check.sh`. Exercise setup twice in an isolated home. Inspect the running app, packaged pages and source guide.

**Success** — One selected PNG, ten Finder sizes, zero old marks, one installed app after two runs, two working skill links, zero changes to live transfers. Setup can reach the credential prompt without Homebrew.

**Pivot** — Stop if one mark differs, a second build runs on repeat setup, the credential step cannot open or any test touches live transfers.

**Anchor** — The owner chose I01C and requested a fresh-user test of the [published setup](README.md#tell-your-agent). The [installer](scripts/bv) must preserve existing sessions.

## 2026-12-28 · Screen-by-screen design and usability

**Hypothesis** — Stable controls, a clear primary action and specific recovery guidance will help people start a protected session, find a title and follow its progress without guessing what the app will do.

**Measurement** — Run `heavy-run --browser bash scripts/check.sh`. Capture the native UI and rendered web screens with offline examples. Have three independent reviewers score hierarchy, clarity and finish for UI, then discovery, feedback and recovery for UX. Repeat with fresh reviewers after changes.

**Success** — Each of three reviewers reaches 8.3/10 for UI and 8.0/10 for UX with zero major issues. Every menu state fits at 332 px, controls remain at least 44 px high and repeated renders keep the same order.

**Pivot** — After two mean changes of 0.3 or less, test a structural alternative. Stop after eight rounds. Hold any change that breaks permission checks or transfer controls.

**Anchor** — The owner requested screenshots and three independent reviews. Three reviewers scored a Mac VPN menu at 8.57 UI and 8.27 UX. Apply a 0.3 tolerance and round to one decimal.

## 2026-12-28 · Rust migration

**Hypothesis** — One locked Rust package can replace the first-party interpreter across setup, protected requests, packaging and checks without changing the Mac controls or permission decisions.

**Measurement** — Run `heavy-run --browser bash scripts/check.sh` on both editions. Inspect `git ls-files '*.py'`, the extracted archive, the offline service queue and the first-run and repeat setup fixtures.

**Success** — Zero first-party Python files or invocations, both Mac packages verified, zero unapproved writes in preview fixtures, zero real transfers, one build across two setup attempts. Preserve pinned services, private pipes and checks for the firewall and isolated setup.

**Pivot** — Hold publication on any failed gate, extra transfer, scope mismatch, missing privacy check or executable leak. Keep the existing signed app unchanged.

**Anchor** — The owner requested Rust. The previous setup, package and request contracts are recorded in the [Mac checks](scripts/check.sh) and [installation guide](INSTALL.md).

### First-run subtitle readiness

**Hypothesis** — An empty database file can pass the readiness check before Bazarr creates its language tables and English row. Waiting for these records should prevent the subtitle transaction from failing on a fast first run.

**Measurement** — Run the readiness fixture with `heavy-run cargo test --locked subtitle_readiness`. Run `heavy-run bash -c 'bash scripts/offline.sh && build/test/offline && build/test/offline'` and the full Mac checks on both editions.

**Success** — Reject incomplete databases, accept a complete fixture and pass three consecutive fresh offline setups without increasing the startup deadline.

**Pivot** — Hold publication on one incorrect readiness result or one failed setup. Inspect the failing stage without printing private values.

**Anchor** — The offline test failed during the subtitle transaction after the queue and configuration checks. The setup code checked file existence alone before stopping services.

## 2026-12-28 · README for new Plex users

**Hypothesis** — Showing the request flow, transfer controls and limits before setup will help readers decide whether the app fits their library.

**Measurement** — Have three independent readers score both editions for readability and practical guidance. Check the setup commands against INSTALL.md and run `heavy-run --browser bash scripts/check.sh` on each edition.

**Success** — Each reviewer gives both editions at least 9/10 on each measure. All links and setup examples work, and the name story appears once at the end.

**Pivot** — Revise on any lower score, broken link or mismatch with the app. Hold publication if a required check fails.

**Anchor** — The owner requested features before installation, the naming story last and three independent reviews. The [first session](INSTALL.md#first-session) defines the behavior to explain.

**Result** — Three independent AI reviewers scored the published guide at least 9/10 for both readability and practical guidance. The revision explains which Downloads control opens the request panel and when a request is sent.

## 2026-12-28 · Publish the reviewed source

**Hypothesis** — Using the default branch for setup and keeping the new digest format compatible with release checks will let readers build the reviewed edition after branch cleanup.

**Measurement** — Run `heavy-run --browser bash scripts/check.sh` on the combined revision. Compare the icon and archive checksums against the expected bytes. Run `bash scripts/update.sh` with a fresh destination after publication.

**Success** — The three README reviewers pass the published instructions. Both setup routes match the default branch. Zero writes on cancellation, one per approval, zero injected scripts. All required checks pass and the verified source archive matches the published commit.

**Pivot** — Stop on one changed checksum, one unapproved request, one stale setup link or one missing release check. Never replace the installed app during release verification.

**Anchor** — [Dependency update](https://github.com/fyodoriv/beer-volcano/pull/9) and [release workflow](.github/workflows/ci.yml). The updated digest type lacks direct hexadecimal formatting.

**Result** — All 19 Rust tests and the isolated Mac checks passed. We verified the checksum and build attestation for [build 35](https://github.com/fyodoriv/beer-volcano/releases/tag/v0.5.0-build.35) and [build 37](https://github.com/fyodoriv/beer-volcano/releases/tag/v0.5.0-build.37). All 51 files in each ZIP matched its release commit. Only the Radarr image reference changed between these builds.

## 2026-12-28 · Make reuse terms available offline

**Hypothesis** — People who receive the source ZIP or build the Mac app can find the same license and notice without visiting GitHub.

**Measurement** — Run `heavy-run --browser bash scripts/check.sh`. Compare `LICENSE` and `NOTICE.md` in the source archive and in the extracted app against the tracked files with `cmp`. Check the Cargo metadata and the README against the chosen terms.

**Success** — Both files match in both artifacts, with zero conflicting license statements in the guide or package metadata.

**Pivot** — Stop on one missing or changed file, one inconsistent declaration or one failed packaging check.

**Anchor** — The [existing notice](NOTICE.md) explains third-party terms. The [package check](src/bin/tools/package.rs) controls the files the app includes.

**Initial packaging test** — An isolated build used a placeholder license that granted no rights. Both files matched in the source ZIP and the extracted app. The package check rejected a changed license. The project now uses Apache 2.0 for its code and documentation. Verify each published copy against the release commit.

## 2026-12-28 · Plex for daily use, menu bar for settings

**Hypothesis** — Keeping request and activity controls in Plex and the status bar icon free of text will make the next action easier to find.

**Measurement** — Run `heavy-run --browser bash scripts/check.sh`. Compare isolated screenshots before and after. Exercise the running and stopped states, review and cancellation, narrow layouts, and the keyboard.

**Success** — One icon and zero visible title characters in the status bar. Reach Downloads in one click from Plex. No clipped primary controls at the minimum panel width, no new transfers before confirmation and no changes to the running session.

**Pivot** — Hold the build for a missing control, a permission or isolation failure, or one regression in the packaged UI tests.

**Anchor** — The existing [Plex window](app/PlexWindow.swift) and [offline checks](scripts/check.sh) define the baseline.

## 2026-12-28 · Optional NordVPN validation

**Hypothesis** — Users who manage their own network can complete setup without a NordVPN account. Users who require NordVPN retain a blocking safety check.

**Measurement** — Run `heavy-run --browser bash scripts/check.sh`. Exercise both connection modes, missing or damaged settings, guard failure, setup while running, the status command and Downloads. Use isolated sample data.

**Success** — Zero NordVPN credentials or provider checks in self-managed mode. Zero claims of verified protection in that mode. All five workers share the selected network. Failed required checks allow zero requests and stop the workers. Existing configurations still require NordVPN.

**Pivot** — Hold the release for one silent downgrade, misleading status, automatic start or failed isolation test.

**Anchor** — The [session controller](app/Session.swift) owns the start and guard checks. Docker documents [shared container networking](https://docs.docker.com/engine/network/#container-networks).

## 2026-12-29 · Audio and subtitle languages

**Hypothesis** — Asking during setup and offering one language picker from Settings and the Plex window lets people choose different audio and subtitle languages without restarting transfers.

**Measurement** — Run `heavy-run --browser bash scripts/check.sh`. Exercise the two pickers, persistence, cancellation, conflicting service settings and a simulated request. Verify language handling with an isolated Docker project.

**Success** — Both settings survive reopening. English remains in every managed subtitle profile and is the fallback audio preference. Zero live requests from changing settings, zero automatic transfer starts, zero changes to custom profiles. Existing shows retain their profile.

**Pivot** — Hold for one lost preference, unsafe profile change, privacy failure or failed packaged control.

**Anchor** — The [request handler](src/requests.rs), [service setup](src/setup.rs) and [Plex playback selection rules](https://support.plex.tv/articles/204985278-account-audio-subtitle-language-settings/) define the separate roles.

### Windows desktop · December 29, 2026

**Hypothesis** — Windows 11 x64 users can set up the same app, choose languages and use Downloads beside Plex. The same request rules and service image pins keep the two platforms consistent.

**Measurement** — Run `windows/check.ps1` on the Windows runner, exercise offline x64 service startup on Linux and run `heavy-run --browser bash scripts/check.sh` on macOS. Check an isolated settings folder, permission review and failure paths.

**Success** — All three checks pass. Setup starts zero transfers. Every simulated failed required network check blocks startup or requests a stop. The app saves both language choices and reuses the reviewed request handler.

**Pivot** — Hold release for one failed build, leaked setting, bypassed permission or required network check. Do not claim live Windows Docker Desktop or provider verification based on separate runner tests.

**Anchor** — [Session lifecycle](app/Session.swift), [request rules](src/requests.rs) and [Docker Desktop for Windows](https://docs.docker.com/desktop/setup/install/windows-install/).

### macOS design · December 29, 2026

**Hypothesis** — A template glyph can match the menu bar at 18 points. Grouping native toolbar actions and showing the two network states together keeps settings and Downloads easy to reach.

**Measurement** — Run `heavy-run --browser bash scripts/check.sh`. Compare isolated light and dark captures before and after. Have three independent judges review clarity, visual quality and usability.

**Success** — Three passes. No clipped controls or false protection indicators. All existing actions available, 44-point minimum HTML controls, one click from the menu to Plex. The menu image uses template rendering while the Finder artwork stays unchanged.

**Pivot** — Hold the release for any failed control or judge. Keep Plex content and Windows layout separate from Mac presentation.

**Anchor** — [Apple’s toolbar guidance](https://developer.apple.com/documentation/technologyoverviews/adopting-liquid-glass), [the menu bar](https://developer.apple.com/design/human-interface-guidelines/the-menu-bar) and the [packaged tests](scripts/check.sh).

**Review** — Three judges passed the revised light and dark captures. After the first review, we strengthened the search field outline, aligned the service shortcuts and assigned the system accent to the default Save button. The review used local examples with no live accounts.

**Keyboard check** — With WebKit focused, the window accepted Shift–Command–R but left Downloads open. Routing that shortcut through the Plex window restored both hide and show in the same test. Other key combinations follow the standard responder chain.

## 2026-12-29 · Transfer and playback controls on Mac and Windows

**Hypothesis** — One setup prompt and matching controls let people see transfer rates and wait times, choose whether to seed and use Plex full screen or in their default browser.

**Measurement** — Run `heavy-run --browser bash scripts/check.sh` on Mac and `./windows/check.ps1` on Windows. Review setup and both desktops with offline fixtures.

**Success** — All seven requests pass. No wrong estimates, seeding by default, lost settings or missing playback controls.

**Pivot** — On one wrong estimate, show an unknown state. If either player blocks full screen, use native presentation. Hold delivery on any regression.

**Anchor** — At 99edff0, [Activity](resources/Requests.html) shows percentages, the [Mac toolbar](app/PlexWindow.swift) assumes Safari and [setup](INSTALL.md) uses separate prompts.

## 2026-12-29 · Follow a title in Plex

**Hypothesis** — When people open a movie or show in Beer Volcano, they can see what is on this computer and choose what to do without typing the title again. Clear settings, native icons and feedback help people use either VPN mode, choose both folders and open Plex here or in a browser. Removing duplicate Docker work should make starting and stopping faster.

**Measurement** — Run `heavy-run --browser bash scripts/check.sh` on Mac and `./windows/check.ps1` on Windows. Compare Docker calls and median warm start and stop times across at least five offline trials per version. Review the menu and tray, settings, Plex title changes, local status, playback, transfer controls, loading and recovery.

**Success** — Both desktops pass the same scenarios. Zero automatic requests, wrong transfers or lost files. Save each folder independently. Reduce each warm path by at least one Docker call and lower its median time.

**Pivot** — Keep all connection checks. Stop on a failed safety check, a lost setting or no performance gain. Ask people to choose when a title is uncertain.

**Anchor** — At 4edc542 the [panel](resources/Requests.html) requires a second search. The [Mac](app/Session.swift) and [Windows](windows/Session.cs) sessions use fixed folders. Follow the [Apple Human Interface Guidelines](https://developer.apple.com/design/human-interface-guidelines/) and [Windows design guidance](https://learn.microsoft.com/windows/apps/design/).

### Follow-up · Request feedback and recovery

**Hypothesis** — Keeping the submitted title until its reply arrives prevents lost confirmations and errors when people switch titles. Clear stale dialogs when Downloads closes. Explain how to restore disconnected folders without changing them.

**Measurement** — Run `heavy-run --browser bash scripts/check.sh` on Mac and `./windows/check.ps1` on Windows. Change titles before both success and failure replies, hide a pending confirmation and try to start with a missing folder.

**Success** — Both replies name the submitted title. Zero old confirmations after closing the panel, lost files or starts with missing folders.

**Pivot** — Hold delivery for any missing reply, stale confirmation or unsafe start. Keep the old folders required.

**Anchor** — At daa3f00 the [panel](resources/Requests.html) returns early for a new title, and folder checks can suggest an unavailable action.

## Finish one season from Downloads

Hypothesis — Showing imported and total episodes by season will let a viewer tell a complete season from a partial one without a second title search. The old picker hides monitored seasons, even with missing files.

Measurement — Run `heavy-run --browser bash scripts/check.sh`. In the WebKit test, count taps from a matched show to review. In the request tests, inspect writes for a complete season, a partial season, a changed library and missing permission.

Success — At most two taps to review a partial season. Zero writes before permission. Zero searches for present episodes or a different season. All checks pass.

Pivot — If one unsafe request is possible, stop submission and require a fresh library check. If review takes three taps, put the action directly on the season row.

Anchor — [Request and watch with little effort](VISION.md).

## Request inside the Plex window

Hypothesis — A button beside a local Plex title and a picker over Plex remove the need to find and type the title in Downloads. Keep settings and activity in the separate panel.

Measurement — Run `heavy-run --browser bash scripts/check.sh` and the Windows desktop checks. Exercise the local title fixture, navigation, panel switch, synthetic clicks and permission review.

Success — One click opens the picker. At most two more reach a season review. Zero service writes on open or navigation. Zero Plex message handlers. Zero transfer controls for a different season.

Pivot — On any unintended write or exposure of app controls to Plex, keep the trigger in the native toolbar.

Anchor — [Request and watch with little effort](VISION.md). This replaces the earlier display-only rule for Plex headings. Only the local app view can review and confirm requests.
