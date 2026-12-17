# docs-check

Dev-only package behind `make docs-check` and `make docs-index`. It reads only the repository, builds nothing and runs none of Ryuzi's tests.

```text
docs-check check [--root DIR]   checks 2, 3 and 7 of the product-parity spec; one failure per line
docs-check index [--root DIR]   writes index.md in the product-parity folder
```

A failure line is `<repository path>:<line>: <check number>: <message>`. The command exits 0 when every check passes, 1 on failures (an unreadable spec is a check 2 failure) and 2 on a usage error or a failed write of `index.md`.

- Check 2, ledger: each `in` or `own` requirement has one ledger row, test and fixture proofs exist, an open row's ticket exists and covers it, and cited ADRs exist.
- Check 3, surface: each item names a requirement of its own spec.
- Check 7, index: the committed `index.md` equals what `docs-check index` writes.

Checks 4, 5 and 6 are added by the paths, ADR and old-id ticket.
