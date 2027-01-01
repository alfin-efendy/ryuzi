# 0109. Ship the bundled skills that do not need the vendor

- Status: accepted
- Date: 2027-01-01
- Decided by: the owner for the rule and the three skills that are left out; the place of `eval-builder` and the order of the tickets are the agent's call
- Kind: parity in the names and the behaviour; deliberate difference in the set and in the words
- Deviates from reference: yes: the skills that teach the vendor's API or describe its product are not shipped, and every text is Ryuzi's own
- Spec: f10-extensions-and-hooks/R42
- Amends: 0046
- Amended by: none
- Superseded by: none

## Context

The reference brings skills of its own. A user types them as commands (`/code-review`, `/simplify`), and the Model loads some by itself, for example before a commit. Ryuzi ships none: ADR 0046 keeps the vocabulary of skills and says nothing of the reference's own. So a user who comes from the reference misses commands that he uses every day, and R42 had no set to build.

Four commands that the reference counts as bundled skills are built or planned elsewhere, each with its own requirement: `/debug` (F01), `/batch`, `/loop` and `/deep-research` (F12). `/doctor` is F15's.

## Decision

**The rule.** Ryuzi ships each bundled skill of the reference that works with any Provider and without the vendor's services. It leaves out a skill whose subject is the vendor's API, product or account.

**The set**, read from 2.1.358:

| Skills | For |
|---|---|
| `code-review`, `security-review`, `simplify` | Reviewing a change |
| `verify`, `run`, `run-skill-generator` | Starting the project's app and seeing that a change works |
| `commit`, `pr` | Making a commit and a pull request |
| `update-config`, `fewer-permission-prompts`, `keybindings-help` | Settings, permission rules and keys |
| `plugin-authoring`, `workflow-authoring` | Writing a mod and a workflow |
| `dataviz` | Drawing data |
| `memory-types` | What belongs in the memory files, only if 2.1.358 offers it |
| `eval-builder` | Building a set of past pull requests that tests `/code-review` (its part about the vendor's hosted classifiers is left out) |

**Left out**: `/claude-api`, `/claude-code-docs` and `/explain-usage`. A skill of a later version of the reference is judged by the rule, without a new question to the owner.

**What the code shows of four names.** `memory-types` stands only in the list of skills that an organization's policy can keep. No module of 2.1.337 makes a skill of that name and no recorded listing holds it, so f10-extensions-and-hooks/81 records first whether 2.1.358 offers it. `plugin-authoring` teaches how to write a mod and nothing else, so it comes with the spec of mods (f10-extensions-and-hooks/84). `/commit` and `/pr` stand behind a flag of the vendor that is off in 2.1.337. No recording shows them, and f10-extensions-and-hooks/78 builds them from the code ([ADR 0106](0106-offer-a-feature-for-every-provider-where-the-reference-leaves-some-out.md)).

**The words are Ryuzi's own.** A name, an argument and the recorded behaviour are the reference's. The description in the listing and the body of the skill are written anew to the same facts (ADR 0025, ADR 0079). No sentence of the reference's bodies is copied. Where a body names a file, a command, a setting or a variable, it names Ryuzi's (ADR 0004).

**Who loads what** is the reference's: a skill that only a person can start stays so, and one that only the Model loads is not in the `/` menu.

**The switches.** `disableBundledSkills` and `RYUZI_DISABLE_BUNDLED_SKILLS` turn the whole set off. The reference's two variables for the `claude-api` and `claude-code` skills have nothing to switch in Ryuzi and are not read. A user's, a project's or a plugin's skill of the same name takes the place of a bundled one, as in the reference.

## Options not chosen

- **Ship none.** R42 would be withdrawn, and users would copy the reference's own files into their profile to get the commands back.
- **Only the review skills.** They are used most, but the others cost little once the first is there.
- **Ship them as a plugin in a marketplace of Ryuzi's own.** A user would have to install what the reference simply has, and Ryuzi has no marketplace (ADR 0046).

## Consequences

- f10-extensions-and-hooks/25 builds the frame, the listing and the switches with the first skills. The other skills follow in tickets of their own, and the skills of managed settings (R43) in one that waits for f09-settings-and-policy/26.
- A bundled skill adds its line to the Skill tool's listing in each request, so the request of a fresh profile grows. Tests that compare a listing name the set.
- Each skill is prose that has to be tried on a Model, not only compared with a recording. Its ticket names one task that it is tried on, with the owner's yes for a live run.
- f10-extensions-and-hooks/48 (`/code-review eval`) can name `/eval-builder` once that skill is there.

## Evidence

- The listing of 2.1.337: `tests/fixtures/discovery/slash-menu-120x40.json`. The bodies: `chunk-q28p4etq.js`, `chunk-y9wktfe3.js` and `chunk-dabcwc10.js`, read for their facts.
- The function that registers each skill: `chunk-aqaj5vq8.js`. The list that names `memory-types`: `chunk-2zmtbxr0.js`.
- The names and descriptions of the set in the strings of 2.1.358, and the changelog entry of 2.1.347 on `/eval-builder`.
- The owner's answer, 2027-01-01.
