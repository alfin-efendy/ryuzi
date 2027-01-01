# 0104. Refuse a Console sign-in, print a long-lived token once, and hold every Provider to the allowed list

- Status: accepted
- Date: 2027-01-01
- Decided by: the owner for the three rules; the wording of the lines and the order of the checks are the agent's call
- Kind: deliberate difference for the Console sign-in and for the Provider IDs of the allowed list; parity for `setup-token` and for a Provider that the list does not name
- Deviates from reference: yes: a Console sign-in is refused, and `allowedProviders` also takes the IDs of Ryuzi's own Providers
- Spec: f04-provider-access-and-models/R3; f04-provider-access-and-models/R5; f04-provider-access-and-models/R16; f11-peer-and-control-protocols/R52
- Amends: 0014
- Amended by: none
- Superseded by: none

## Context

ADR 0014 gives the Anthropic Provider an API key and the sign-in of a Claude subscription. Three things of the reference do not fit into that, and ADR 0014 does not answer them:

- **The Console sign-in.** `auth login --console`, `forceLoginMethod: "console"` and a client's `claude_authenticate` with `loginWithClaudeAi: false` or `consoleProfile: true` sign in to the vendor's Console. That sign-in makes an API key for the vendor's own program. Ryuzi has no such sign-in, and a user gets the same access with an API key from the same Console.
- **`setup-token`.** The reference signs in to a subscription and prints a token that is valid for a long time, which the user then puts into a variable on another machine. Ryuzi's rule is that a credential never appears on a screen.
- **`allowedProviders`.** An administrator lists the API providers that may be used. The values name the vendor's API and the cloud platforms. Ryuzi also has OpenAI, Antigravity, OpenCode Free and OpenCode Go.

## Decision

**A Console sign-in is refused.** Each way to ask for one ends with one line that says Ryuzi has no Console sign-in and names the API key as the way to use a Console account: how to save it, and the variable `ANTHROPIC_API_KEY`. Nothing is saved and no request is sent.

| Where | What happens |
|---|---|
| `auth login --console` | The line on stderr, exit status 1 |
| `forceLoginMethod: "console"` | A subscription sign-in is refused with the line, in the panel and in `auth login`. An API key is accepted, because it is what the setting asks for. |
| `claude_authenticate` with `loginWithClaudeAi: false` or `consoleProfile: true` | The reply is `error` with the line |

`--claudeai` is the sign-in that `auth login` starts when it names neither a Provider nor an option. `auth login anthropic` keeps its question for an API key, because scripts pipe a key to it. `--email` and `--sso` go with it to the sign-in page as the reference sends them (`login_hint` and `login_method`).

**`setup-token` prints the token once.** It is the one exception to the rule that a credential never appears on a screen, because handing over the token is all that the command is for. The token goes to stdout and everything else to stderr. Ryuzi does not save it, does not write it to a log or a Session record, and cannot show it again. The warning of ADR 0014 stands before the sign-in starts.

**`allowedProviders` holds for every Provider.** A Provider that the list does not name is refused at start, at sign-in and before the next request, as the reference refuses one. Besides the reference's values the list takes the IDs of Ryuzi's own Providers: `openai`, `antigravity`, `opencode-free` and `opencode-go`. A Provider that Ryuzi gets later brings its ID as a value. A list that was written for the reference therefore leaves Ryuzi's own Providers out until an administrator adds them.

**The warning on a client's path.** When a client signs a run in with `claude_authenticate`, the warning of ADR 0014 is one line on stderr. The reply keeps the reference's keys (ADR 0037).

## Options not chosen

- **A Console sign-in of Ryuzi's own.** It needs a client registration with the vendor for a second sign-in service, and it gives nothing that an API key does not give.
- **Treat `--console` as the key prompt.** A script that asks for a browser sign-in would stop at a question it cannot answer.
- **Save the token of `setup-token` in a file, or copy it without showing it.** The token is meant for another machine. A file would hold an unprotected credential, and a clipboard does not exist in a container or over SSH.
- **Leave a Provider allowed that the list cannot name.** The list exists so that an administrator decides where requests go. A Provider that passes because its name is unknown to the list would be a hole in it.

## Consequences

- The criteria of f04-provider-access-and-models/04 and 09 and of f11-peer-and-control-protocols/43 follow from this record.
- The spec's rule about credentials on a screen names `setup-token` as its exception.
- `allowedProviders` and `forceLoginOrgUUID` are read from managed settings, so their part waits for Ryuzi's managed settings reader (f09-settings-and-policy/26).
- A user who comes from the reference with a Console sign-in has to make an API key once.

## Evidence

- The reference's options and their words: `chunk-sk23fbq3.js` (`auth login`), `chunk-vakqknqa.js` (`authLogin`), `chunk-48dbct1s.js` (`login_hint`, `login_method`), read in 2.1.337 on 2027-01-01.
- The reference's values of `allowedProviders`: `chunk-w5hzhzjk.js`, the setting's description.
- The reference's `claude_authenticate`: `chunk-jweyq8hm.js`, as f11-peer-and-control-protocols/43 describes it.
- The owner's answers, 2027-01-01.
