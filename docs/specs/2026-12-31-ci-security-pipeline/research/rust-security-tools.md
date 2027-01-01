# rust-security-tools: which tools cover dependencies, licences/sources, secrets, SAST and workflow lint, private-Free now and public later

## Answer
Release dates are 2026 (api.github.com/repos/<repo>/releases, read 2026-12-30).

| Candidate | Covers | Adopt/run cost | Free-private | Licence | Maturity | Misses / limits | Version, date [source] |
|---|---|---|---|---|---|---|---|
| cargo-deny | RustSec advisories, yanked, unmaintained, bans, licences, sources | `deny.toml`; one run per manifest | yes | Apache-2.0 (API) | stable 0.x | only Cargo | 0.22.3, 12-03 [1] |
| cargo-audit | RustSec advisories | minimal | yes | not confirmed | stable 0.x | licences, sources | 0.23.0, 11-10 [2] |
| OSV-Scanner | lockfile vulnerabilities, incl. Cargo.lock | one `--lockfile` each | yes | Apache-2.0 | stable 2.x | vendored JS detection not documented (C/C++ only); Rust call analysis experimental [3] | 2.8.1, 12-22 |
| Gitleaks | secrets, history | binary + checksum | yes | MIT | "feature complete", security patches only [4] | no live verification | 8.30.1, 03-21 |
| TruffleHog | secrets, live verification | low | yes | AGPL-3.0 | 3.x | verification sends candidates to providers [5] | 3.101.0, 12-22 |
| Semgrep CE | pattern SAST | container | yes | engine LGPL-2.1; rules Semgrep Rules License, internal business use only [6] | Rust "community supported", single-function [7] | very few Rust rules | 1.190.0, 12-17 |
| CodeQL Rust | dataflow SAST | hosted analysis | **no** [8][9] | CLI terms: open-source code unless paid | Rust GA 2025-10-14 [10] | private use needs paid Code Security (Team/Enterprise) | bundle 2.27.7, 12-14 |
| zizmor | workflow security | low | yes, `advanced-security: false` [11] | MIT | 1.x | no SARIF tracking when private | 1.34.0, 12-29 |
| actionlint | workflow syntax/types | binary | yes | MIT | 1.7.x | not a security auditor | 1.7.12, 03-30 |
| cargo-vet | human audit of dependencies | high: audits/exemptions to maintain | yes | Apache-2.0 (API) | 0.10 | not a vulnerability scanner | 0.10.5, 12-11 |
| dependency-review-action | PR diff: vulns, licences | low | **no**; public yes [12] | MIT | v5 | Cargo transitive labels unsupported [13] | 5.0.1, 11-17 |

Sources (gh: = github.com): [1] gh:EmbarkStudios/cargo-deny/releases [2] gh:rustsec/rustsec/releases [3] google.github.io/osv-scanner/usage/scan-source [4] gh:gitleaks/gitleaks [5] gh:trufflesecurity/trufflehog [6] semgrep.dev/legal/rules-license [7] docs.semgrep.dev/semgrep-ce-languages [8] docs.gh:en/get-started/learning-about-github/about-github-advanced-security [9] gh:github/codeql-cli-binaries/blob/main/LICENSE.md [10] blog.gh:changelog/2025-10-14-codeql-scanning-rust-and-c-c-without-builds-is-now-generally-available/ [11] gh:zizmorcore/zizmor-action [12] docs.gh:en/code-security/concepts/supply-chain-security/about-dependency-review [13] GH-docs "dependency-graph-supported-package-ecosystems"

## Details for the spec
Gitleaks author's successor project: Betterleaks 2.0.3 (12-16, MIT), compatibility unchecked.

Pins (linux x86_64 SHA-256, API asset digests):
- cargo-deny musl tar.gz `f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c`
- osv-scanner_linux_amd64 `57f5f728d1d2e5fe74c38e9e900d3ce707316b206360cfc3a798eb997d183b1f`
- gitleaks `551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb`
- zizmor gnu `00033f081cb32597a3b65c1eb127d463fa2ea3a568ff3f0c0a0b7eeb4c0fed50`
- actionlint `8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8`

Action SHAs: cargo-deny-action v2.1.5 `bb119f768ea239e765aeaef5769558d4f21213aa` (bundles cargo-deny 0.22.2); zizmor-action v0.10.0 `1e39f8d373aa54ec2f761ee0c382a90848d21b38`. Image semgrep:1.190.0 `sha256:7addb2e70ff1a67e571b3b5ace219c6148b3cb0ba533008a6e1cf5d6ef164402` (Docker Hub).

Repository facts:
- 7 lockfiles (root, six under `tools/*/`). All 301 `source` lines are crates.io; no git sources.
- No root LICENSE and no `license` field in any Cargo.toml; all crates `publish = false`. cargo-deny needs `[licenses] private = { ignore = true }` and an explicit `allow` list.
- `Cargo.lock:2361` wreq 6.0.0-rc.31; `btls-sys` builds BoringSSL. OSV Rust call analysis runs dependency `build.rs`, needs everything to compile, and does not support proc-macro, dynamic or external non-Rust linked dependencies [3].
- Vendored highlight.js (`THIRD_PARTY_NOTICES.md:9`) is in no lockfile. Semgrep's default ignore skips `vendor/`, `*.min.js`, `test/`, `tests/` (docs.semgrep.dev/ignoring-files-folders-code).
- Semgrep rules fetched anonymously 2026-12-30: `p/rust` has 11 rules (registry page: 60, 49 Pro); `p/default` has 4 rules listing Rust (grep count).
- Free private: protected branches are listed only from Pro up (docs.github.com/en/get-started/learning-about-github/githubs-plans), so a "Security Gate" check may not be enforceable. Included Actions usage: $12/month (same page).
- Public repos get code scanning, secret scanning and push protection free [8]; CodeQL terms also require an OSI-approved licence [9].

Others (default branches, 2026-12-30; likely files only):
- uv: cargo-deny (licenses, sources, bans), cargo-vet, zizmor-action, one aggregate check.
- codex: cargo-deny-action, called from `blocking-ci.yml`.
- nushell: `cargo audit` in `audit.yml`, `continue-on-error: true`.
- ripgrep, helix: none seen.

## Not found
- Not tried (needs running): scans of this repo, current wreq advisories, dependency licences, prerelease matching.
- Rulesets on Free private: not stated on pages read.

## Questions for the user
1. Is the repository owned by a personal Free account that stays Free until public (no Pro)?
2. Which licence will Ryuzi use when public, and which dependency licences are acceptable?
3. Must the Security Gate block merges while private?
4. Is Semgrep's "internal business purposes" rules licence acceptable for this project?
