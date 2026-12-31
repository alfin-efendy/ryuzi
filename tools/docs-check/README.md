# docs-check

Dev-only package behind `make docs-check` and `make docs-index`. It reads only the repository, builds nothing and runs none of Ryuzi's tests.

```text
docs-check check [--root DIR]   checks 2 to 7 of the product-parity spec; one failure per line
docs-check index [--root DIR]   writes index.md in the product-parity folder
docs-check compare-adrs --base COMMIT [--root DIR]   one-time R12 comparison of each ADR with its text at COMMIT (make docs-compare-adrs BASE=COMMIT)
```

A failure line is `<repository path>:<line>: <check number>: <message>`. The command exits 0 when every check passes, 1 on failures (an unreadable spec is a check 2 failure) and 2 on a usage error or a failed write of `index.md`.

- Check 2, ledger: each `in` or `own` requirement has one ledger row, test and fixture proofs exist, an open row's ticket exists and covers it, and cited ADRs exist.
- Check 3, surface: each item names a requirement of its own spec.
- Check 7, index: the committed `index.md` equals what `docs-check index` writes.
- Check 4, paths: each repository path cited in backticks, and each relative link, in a Markdown file under `docs/` exists. A citation in backticks whose first folder is `.github` is not checked. The folder of the docs-restructure-parity-audit spec is skipped.
- Check 5, ADRs: the numbers of `docs/adr/` are consecutive, each ADR has the nine lines and five sections of the ADR form, `Superseded by` names an existing ADR, and ADR 0020 keeps the sentence that `apps/cli/tests/print.rs` reads (when ADR 0020 exists).
- Check 6, old ids: every tracked text file is free of old ticket ids and old documentation paths, except where a row of the root spec's allowlist permits it.

Checks 4 to 6 read the tracked files from `git ls-files`, or walk the folder when `--root` is not a git checkout.
