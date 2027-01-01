---
id: ci-security-pipeline/12
type: story
title: "Dependabot opens grouped version updates every Saturday"
status: done
blocked_by: []
covers: [R18]
areas: [dependabot]
size: XS
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: "https://github.com/alfin-efendy/ryuzi/pull/230"
---

# 12: Dependabot opens grouped version updates every Saturday

## Outcome

Every Saturday Dependabot opens at most one pull request with the minor and patch updates of the Cargo packages, and one with those of the GitHub Actions. A major update gets a pull request of its own. Demo path, once the file is on `main`: the Dependabot page of the repository lists both ecosystems and shows no error in the file.

## Why

Pinned actions and lock files grow old unless something moves them. Spec: ci-security-pipeline R18, Policies in the repository.

## Interfaces

Consumes: nothing from this set.
Produces: `.github/dependabot.yml`, whose first run 15 looks at.

## Acceptance criteria

- [ ] AC1 `.github/dependabot.yml` names the ecosystem `cargo` for the root and for the six packages under `tools/`, and the ecosystem `github-actions` for the root. Both have the interval `weekly` and the day `saturday`. Verify: a check of the file against Dependabot's published schema, and a review of these values.
- [ ] AC2 Each ecosystem has one group with the update types `minor` and `patch`, and a cooldown of 3 days. Verify: the same.
- [ ] AC3 The titles of its pull requests start with `chore(deps): `. Verify: the prefix in the file; the first such pull request shows it, in 15.

## Test seam

No test: a configuration file that only GitHub reads. The schema check stands in for one.

## Edge cases to pin

- One group covers all seven Cargo packages, so that a crate they share moves in one pull request.
- Folders under `tools/` without a `Cargo.toml` are not named.
- The cooldown holds for version updates only. Security updates do not wait.

## Scope

Owns: dependabot.
Touches shared: none.
Out of scope: updates of the Rust version, which the owner makes by hand (R8), and of cargo-deny, Gitleaks, zizmor and actionlint.

## Open questions

None.
