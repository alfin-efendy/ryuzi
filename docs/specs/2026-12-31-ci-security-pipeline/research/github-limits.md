# github-limits: what GitHub allows on a private Free personal repo, and what changes when public

All URLs read 2026-12-30. D = https://docs.github.com/en

## Answer
- **Private now:** $12/month of compute, about 2,000 Linux, 1,200 Windows or 193 macOS minutes (shared pool; each job rounds up). 500 MB artifacts (shared with Packages), 10 GB cache per repo. Without a payment method, usage blocks at the quota. [D/billing/concepts/product-billing/github-actions]
- **Public:** standard runners are free, and Linux/Windows runners get bigger. [same]
- **No merge enforcement now:** rulesets and protected branches need public or Pro. [raw.githubusercontent.com/github/docs/main/data/reusables/gated-features/repo-rules.md and protected-branches.md]
- **Code scanning, secret scanning, push protection, dependency review:** not available on private Free. Code Security / Secret Protection require Team or Enterprise. Code scanning, secret scanning and push protection are free when public; dependency review is listed both as public-free and as a Code Security item (see Not found). [D/get-started/learning-about-github/about-github-advanced-security; D/code-security/getting-started/github-security-features]
- **CodeQL CLI is not a private workaround:** its terms bar private code and, in CI, allow only OSI-licensed codebases without a paid license. [github.com/github/codeql-cli-binaries/blob/main/LICENSE.md] This repo has no LICENSE file or `license` field in Cargo.toml (local listing/grep).

## Details for the spec
| | Private Free now | Public |
|---|---|---|
| Linux/Windows x64 and arm64 | 2 CPU/8 GB | 4 CPU/16 GB |
| macOS arm64 | 3 CPU/7 GB | same |
| Price/min x64 Linux, Windows, macOS | $0.006, $0.010, $0.062 | free |
| Rulesets / protected branches | no | yes |
| CodeQL, secret scanning, push protection | no | yes |
| Dependency review | no | yes (see Not found) |
| Dependabot alerts, updates | yes (all plans) | yes |
| Private vulnerability reporting | no (public only) | yes |
| Environments | no | yes |
| Artifact attestations | no | yes |
| Log/artifact retention | 90 d, max 400 | 90 d, max 90 |

Sources: D/actions/reference/runners/github-hosted-runners; D/billing/reference/actions-runner-pricing; .../configuring-private-vulnerability-reporting-for-a-repository; D/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments.
- Arm: Linux $0.005, Windows $0.010. Hosted prices fell up to 39% on 2026-01-01; the self-hosted charge was postponed. [blog.github.com/changelog/2025-12-16-coming-soon-simpler-pricing-and-a-better-experience-for-github-actions/]
- Pro: $4/month (2020 figure, D/get-started/learning-about-github/faq-about-changes-to-githubs-plans). Adds protected branches, rulesets, code owners, required reviewers, $18 compute, 1 GB artifacts. Not CodeQL or secret scanning.
- Going public: Actions history and logs become visible; push rulesets are disabled. Anyone with read access can download artifacts. [D/repositories/.../setting-repository-visibility; D/actions/how-tos/manage-workflow-runs/download-workflow-artifacts]
- Public fork PRs: default approval is for first-time contributors; strictest option is all external contributors. SHA-pinning policy exists; lockfiles (`actions.lock`, GA 2026-10-28) also satisfy it. [D/.../managing-github-actions-settings-for-a-repository]
- `pull_request_target` is blocked by default on public repos since 2026-12-02; private unaffected. [blog.github.com/changelog/2026-11-02-pull_request_target-blocked-by-default-december-2/]
- CodeQL supports Rust (editions 2021, 2024; no beta label) and Actions workflows. [codeql.github.com/docs/codeql-overview/supported-languages-and-frameworks/]

Labels: `ubuntu-latest`=26.04 (also 24.04), `windows-latest`=`windows-2025` (VS 2026), `macos-latest`=`macos-26`; `macos-15` exists. No windows-2028 listed. [github.com/actions/runner-images]

| Listed x64/arm64 readme | u26.04 | u24.04 | win2025 | mac26 arm |
|---|---|---|---|---|
| Rust | 1.100.1 | 1.100.1 | 1.100.1 | 1.100.1 |
| CMake / Ninja | 4.5.1/1.13.2 | 3.31.6/1.13.2 | 4.5.0/1.13.2 | 4.5.1/1.13.2 |
| Go (cached max) | 1.27.5 | 1.27.4 | 1.27.5 | 1.27.5 |
| Perl | 5.40.1 | 5.38.2 | 5.42.0 | 5.44.0 |
| LLVM/Clang max | 22.1.2 | 18.1.3 | 20.1.8 | 21.0.0 |
| NASM; libclang-dev | unlisted | unlisted | NASM unlisted | NASM unlisted |
| OpenSSL | libssl-dev 3.5.5 | libssl-dev 3.0.13 | 3.6.5 | 4.1.1, openssl@3 |

Windows has VS 2026 Enterprise with VC++ tools. Readmes under images/.

## Not found
- Whether Dependency review is free on public repos: the GHAS page lists it as paid "even for public repos" (fetch summary), the features page as public "by default". Not tried.
- Whether unlisted NASM/libclang are present: not tried (needs a run).
- Current Pro price: not on github.com/pricing.
- Plan limits for SHA-pinning policy and lockfiles on private Free: pages state none.

## Questions for the user
- Which license will the repo carry when public?
- Pay for Pro (merge enforcement while private), or wait?
- Is a payment method or Actions budget set on the account?
