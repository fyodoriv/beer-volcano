# Beer Volcano · 2026-12-26

## Public source beta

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

Hypothesis — One deliberate click on an unambiguous movie can submit it in the Mac Plex window and keep its progress visible. The previous selector missed some primary title layouts and the old UI required a second search confirmation for every title.

Measurement — Run request tests and WebKit fixtures covering the current primary title layout, page changes, a stopped session, duplicate titles, partial search results, seasons and progress. Compare a read-only queue check before and after installation. Use isolated data for adds.

Success — One click for a unique movie title with a matching year during a verified session. No automatic writes on navigation, ambiguous dates, partial lookups or a stopped session. Status updates on an eight-second interval. Keep all five live apps and the gateway intact. Pivot to a manual picker on uncertain matches.

Anchor — Installed Plex Web 4.162.1 primary title layout and https://support.plex.tv/articles/downloads-overview/

Result — Version 0.4.0 passed all ten request tests and the packaged WebKit and offline startup checks. In an isolated browser test, one trusted click submitted one exact movie request and showed progress. Navigation cancelled a pending match. Season selection, synthetic click rejection and the stopped-session guard passed. Live submission from a signed-in Plex account remains untested.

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
