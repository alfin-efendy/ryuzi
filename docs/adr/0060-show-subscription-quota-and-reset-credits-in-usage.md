# Show subscription quota and reset credits in /usage and in one usage command

Ryuzi signs in to subscriptions of several Providers and may hold more than one account for each. The comparator has one vendor and no recorded panel for a signed-in subscription, so nothing here is copied from it: the section, the command and their texts are Ryuzi's own.

Until now the quota of an account was read with `/quota PROVIDER LABEL` and `ryuzi auth quota`, and a Codex reset credit was redeemed with `/reset-credit` and `ryuzi auth reset-credit`. The owner decided on 2026-12-16 to put all of it in one place for each surface.

In the shell, the `/usage` panel gains a section "Plan usage": one heading for each signed-in subscription account, a mark on the account in use, and its windows. Saved figures are shown at once; a fresh read runs off the drawing thread and may renew an expired grant, as the removed command did. A read that fails keeps the saved rows under "Last usage (stale)". The panel with no subscription account is unchanged.

A Codex account's reset credits are listed under its windows. Redeeming one cannot be undone, so it takes three steps in the panel: `r` opens the choices, Enter shows a question that names the account, and only a second Enter sends the request. Keys are ignored until the question has been drawn. Esc goes back one step and spends nothing. No second redeem starts while one is running, and the choices close when a redeem ends. Esc cannot recall a request already sent.

`/quota` and `/reset-credit` are no longer slash commands; typed, they get the answer of any unknown command.

On the command line, `ryuzi usage` prints every signed-in subscription account, `ryuzi usage PROVIDER --account LABEL` one account, and `--json` gives an array of objects with `provider`, `label`, `active` and `windows`, and nothing else about an account. `ryuzi usage reset-credit PROVIDER --account LABEL` lists the choices and spends nothing; `--confirm CHOICE` redeems one; `--open` opens the vendor's own page. `ryuzi auth quota` and `ryuzi auth reset-credit` are removed.

The root help does not list `usage`. The root help is the comparator's recorded list, compared row by row on the pseudo console down to the screen's last rows, and a row of Ryuzi's own shifts that screen; `combo`, also Ryuzi's own, is not listed for the same reason. Where Ryuzi's own commands are shown in help is left open.

Not done: a live redeem in a test. Every test of the redeem path runs against a scripted Provider.
