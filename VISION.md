# Vision

Beer Volcano has two goals: watch media you may use with little effort, and show practical AI engineering.

## 1. Request and watch with little effort

A person sets it up once, selects an authorized movie, show, season or individual episodes, and watches it in Plex.

Beer Volcano follows the [Apple Human Interface Guidelines](https://developer.apple.com/design/human-interface-guidelines/) on Mac and [Windows design guidance](https://learn.microsoft.com/windows/apps/design/) on Windows. Both apps use familiar controls, show progress and explain how to recover when something goes wrong.

- **Metric**: failed release checks on `main`.
- **Target**: 0. Each release passes the Mac, Windows and service checks before it is published.

## 2. Show practical AI engineering

An AI agent can set up and operate this app on a person's own computer. The goal is to show, with numbers, how to
make that safe.

| What it shows | Metric | Now | Target |
| --- | --- | --- | --- |
| One prompt sets it up on Mac and Windows | setup tests that pass in the release checks | all | all |
| A person stays in charge | requests sent without the person's own permission step | 0 in the request tests | 0 |
| Evals: a real model is graded on the skill's safety rules | cases that pass | last full run: Claude 91–98% (most failures bypassed the Windows script policy, [since fixed](evals/README.md#windows-script-policy)), local models 33–69% with 4 forbidden starts (today's grader gives 88–98% and 31–69% on the same answers); do not let a small local model operate the app ([results](evals/README.md)) | 90% by 2027-02-28 ([issue](https://github.com/fyodoriv/beer-volcano/issues/23)) |

New work must serve one of the two goals. When two tasks are equal, take the one that shows more AI engineering.

## What it does not do

- Provide media, subscriptions or search sources.
- Let an agent confirm rights, type credentials or change a VPN.
- Collect usage data. Beer Volcano itself sends no analytics. The services it runs, such as Radarr, have their own settings.

## When to change course

- **2027-02-28**: if the safety evals do not exist, stop new features until they do.
- **2027-08-01**: if the project shows no measured AI engineering result, keep only fixes.
