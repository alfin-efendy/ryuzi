# 0111. Let a mod act with the user's rights without asking

- Status: accepted
- Date: 2027-01-02
- Decided by: the owner
- Kind: parity for the calls of a mod; deliberate difference for the line of warning
- Deviates from reference: yes: one line names the mod of a plugin, where the reference has a general warning about plugins in its `/plugin` screen
- Spec: [mods](../specs/2027-01-01-mods/spec.md), D4, D5 and D6
- Amends: none
- Amended by: none
- Superseded by: none

## Context

When the Model calls a tool, Ryuzi checks the permission rules and may ask the user. A mod is a plugin's own code inside the program. It reads and writes files through `$`, the object that Ryuzi hands to it. In the reference these calls open no dialog, and deny rules do not bind them. The published mods are written for that: they read files many times while they draw.

## Decision

A mod's own calls on `$` ask the user nothing, and the permission rules do not bind them. The user decides once, by installing the plugin. One line then says that the plugin brings code that runs inside Ryuzi with the user's rights and does not ask. The same line comes at an update that brings a mod to a plugin that had none.

The tool calls of the Model stay under the rules. A mod that changes such a call acts before the check, so the rules judge the changed call.

## Options not chosen

- **Ask for each call.** A mod that draws a live map would ask many times a minute, and no published mod expects a refusal there.
- **A question at the install.** The owner chose a line. A plugin's command hooks and tool servers run programs too, and no question of this kind is asked about them.
- **Only a general warning about plugins**, as the reference shows in its `/plugin` screen. It stands there for every plugin, and does not say that this one brings code that runs inside the program.

## Consequences

- A mod is no security boundary. Whoever installs a plugin with a mod trusts it as a program on the computer.
- A mod may refuse tool calls, but it is no safe guard: when its hook fails and it has no `.catch`, the call goes on.
- Mods of a folder that is not trusted do not load when that folder itself enables the plugin. `--safe-mode`, `disableAllHooks` and switching the plugin off turn mods off.
- Settings by which an administrator limits mods wait for f09-settings-and-policy/26.

## Evidence

- [The calls of a mod in the reference](../specs/2027-01-01-mods/research/nouns.md), section on permission.
- `chunk-z1mp3hbr.js` in 2.1.337: the general warning, read on 2027-01-02.
- The owner's answers, 2027-01-01 and 2027-01-02.
