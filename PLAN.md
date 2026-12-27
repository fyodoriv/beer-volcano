# Pastafarian Play · 2026-12-26

## Public source beta

**Hypothesis** — A separate source tree with one recognizable name makes it possible to build the player on a clean Mac without any developer account data.

**Measurement** — Run `bash scripts/check.sh` on Apple silicon with the pinned images. Check the application bundle, its icons, the extracted ZIP and the published Git tree.

**Success** — One app name and identifier across the bundle, setup and menu. All ten icon sizes present. No automatic downloads, personal files, machine paths or credentials. Public Git head matches the tested commit.

**Pivot** — Stop publication on any privacy, identity or build failure. Keep distribution at source beta until Developer ID signing and notarization are available.

**Anchor** — [Apple app icons](https://developer.apple.com/design/human-interface-guidelines/app-icons) and [GitHub repository visibility](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/managing-repository-settings/setting-repository-visibility).

1. Isolate the application source and artwork.
2. Apply the new identity and test the packaged player.
3. Scan the release tree and verify public access.

The source tree includes only the app, its own artwork, documentation, packaging scripts and checks. The build creates a standalone Pastafarian Play bundle with a separate per-user storage directory.

The Apple silicon build passed offline initialization with empty libraries, ten icon sizes, both menu states, request controls and the extracted ZIP test. Source and package privacy checks passed. The published branch can be checked with `git ls-remote https://github.com/fyodoriv/pastafarian-play.git refs/heads/main`.
