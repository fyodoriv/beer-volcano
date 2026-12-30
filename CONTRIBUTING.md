# Contributing

Start with [installation](INSTALL.md) and the [project rules](AGENTS.md). Keep changes small. Say what you checked and how to repeat it.

Mac comes first, and Windows gets the same features. Follow the [design rules](PLAN.md#vision-and-design). Use simple words.

## Verify a build

### Mac

Run `bash scripts/doctor.sh` for a quick check. For the full gate, use a full Git checkout with Gitleaks 8.30.1 or newer. Review [the pinned images](resources/Dockerfile) and ensure Docker has each one locally. The first session fetches missing images. To prepare an offline test without signing in, run `scripts/bv pins` and pull the printed image references with Docker Desktop.

~~~sh
bash scripts/check.sh
~~~

If your development machine uses heavy-run, run `heavy-run --browser bash scripts/check.sh` instead. The gate uses empty test data and an isolated network. Its email rule leaves out every commit that only a ref under `refs/orca/checkpoints/` holds, not only Orca's snapshots, and prints how many refs it skipped; the Git integrity and secret checks still read them. Never push with `--mirror` or a `refs/*` refspec, because those send these refs. It checks the app, permission and cancellation controls, queue UI, icon sizes and ZIP contents. Find the resulting archive in `dist/`.

### Windows

On Windows 11 x64, run `./windows/check.ps1` from PowerShell with the [Windows prerequisites](INSTALL.md#windows). It tests a staged app using fictional settings. The workflow also exercises the service controller on Linux x64 in a sealed project. Run `dotnet run --project windows/tests/Checks.csproj` for the simulated connection tests alone.

## Documentation checks

Run `cargo test --locked --test requests --test delivery` to replay the README examples, compare the saved measurements and verify links and headings. If request rules change, review the fixture results before updating the README and saved measurements together.

For screenshots, use the isolated WebKit test views on Mac. On Windows, run `./windows/check.ps1` and use the WebView2 and native controls in `build/proof/`. Use only fictional records. Capture the rendered panels without a desktop, browser profile or personal account. Review every image and its metadata before staging it. Update the public file list in [the privacy check](tests/privacy.rs) for any new asset.

## Land a change

There is one merge path: a fast-forward push of the reviewed, green branch to `main`. A maintainer runs this from a clean, up-to-date `main` checkout, with `gh` and `jq`:

~~~sh
bash scripts/land.sh --dry-run 123 "$reviewed"
bash scripts/land.sh 123 "$reviewed"
~~~

Set `reviewed` to the full 40-character SHA of the commit that was reviewed, not to whatever the branch head is now.

The script refuses unless all of these are true:

- The pull request is open, is not a draft and targets `main`.
- Its head is the reviewed commit. A later push needs a new review.
- Every check on the exact head commit is green, and each pull request job ran.
- `main` can fast-forward to the head. No merge commit is in between.
- Each new author and committer email is a GitHub noreply alias.

It never forces. If `main` moved, rebase the branch and wait for new checks.

### Why not the merge buttons

The pull request checks see only the branch commits. A button can write a new commit, with a new email, after they pass. GitHub [documents](https://docs.github.com/en/account-and-profile/setting-up-and-managing-your-personal-account-on-github/managing-email-preferences/setting-your-commit-email-address) that a merge in the web interface uses a verified address the person can choose. With **Keep my email addresses private** on, the author is a noreply alias.

| Button | What GitHub documents about the new commit |
| --- | --- |
| Create a merge commit | No identity stated. `main` requires linear history, so it cannot be used. |
| Squash and merge | One new commit. The account email setting above decides the author address. |
| Rebase and merge | [New commits with a new committer](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/about-merge-methods-on-github). The committer address is not stated. |

### Recommended settings

GitHub cannot turn off every button: with linear history, [squash or rebase must stay allowed](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches). The repository owner should set:

- **Settings → General → Pull Requests**: keep only **Allow rebase merging**. Turn off **Allow merge commits**, **Allow squash merging** and **Allow auto-merge**. Rebase keeps each author that the checks saw.
- **Settings → Branches → rule for `main`**: require all five CI jobs. **Windows x64 desktop** and **Windows controller on Linux x64** are not required yet, so GitHub accepts a merge while one of them is red, and the release then stops.
- **Account settings → Emails**: turn on **Keep my email addresses private** and **Block command line pushes that expose my email**. This covers an accidental button press. It is an account setting, so the repository cannot enforce it.

## Report problems and ideas

Report suspected security issues [privately](SECURITY.md). For other issues, use the [issue tracker](https://github.com/fyodoriv/beer-volcano/issues). Include the app version, a short reproducer and what you expected. Leave out credentials, logs and library contents.

An agent can preview a draft with `agentbrew report --title "Short summary" --body-file draft.md`. Check the scrubbed text and safety result before sharing. Never post after a failed check. Get explicit permission for the exact public report before using `--yes`. Ask separately before opening a fix PR. Without a published destination, keep the draft local. Use `agentbrew report --off` to opt out.
