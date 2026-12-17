# 0059. Give other vendors' Models the Task tools by default

- Status: accepted
- Date: 2026-12-16 (date of the first commit)
- Decided by: the owner
- Kind: deliberate difference (agent's call)
- Deviates from reference: yes: a Model of another vendor gets the four Task tools by default
- Spec: f12/R37
- Amends: none
- Amended by: none
- Superseded by: none

## Context

The comparator offers TaskCreate, TaskGet, TaskList and TaskUpdate by a fixed list of fifteen Model families of its own vendor, read in its bundle and measured in ten print cases and fourteen further ones ([offer by Model](../../tests/fixtures/selection/task-tools-offer-by-model.json)). A Model on the list gets the four as deferred tools; every other name gets nothing unless a switch turns them on, and that includes its vendor's newer families and every name of another vendor. TodoWrite goes to no Model while the switches are unset.

## Decision

Ryuzi follows that list for every Model whose name is a Claude name: the same fifteen families, the same switches (`RYUZI_ENABLE_TASKS`, `RYUZI_ENABLE_TODO_TOOLS`), the same deferred announcement, decided for each request by the Model that request goes to.

The owner decided on 2026-12-16 that a Model of another vendor gets the four Task tools by default. This is a deliberate difference from the comparator. Its list says nothing about such Models because it serves none of them; giving them nothing would leave most of Ryuzi's Providers without a task list, and the other vendors' own programs each give their Models a tool of this kind. The switch that turns the tools off works for these Models as for any other.

What stays compared with the comparator:

- the four definitions, their results and errors, and the task files under the profile, one file for each task of a Session;
- the offer for a Claude name, family by family, and the switches;
- the announcement's text and the order of the names in it.

Not measured: what the comparator would offer a name of another vendor through a gateway beyond the two `gpt-4o` cases, which show nothing offered. Tests that run another vendor's Model expect the four names in the announcement and say so.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

None recorded.
