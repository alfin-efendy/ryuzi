# Whole-product ticket index

The [acceptance seams](../../.scratch/full-product/spec.md#testing-decisions-acceptance-seams) and ticket breakdown are approved. Each link opens the canonical ticket. The [delivery map](README.md) states when a ticket may be cleared ([ADR 0029](../adr/0029-clear-a-ticket-on-its-own-prerequisites.md)): publication authorizes neither implementation nor live access.

C tickets characterize contracts; P tickets deliver or certify behavior. Numbering is not a global execution order. Publish a narrower entry ticket when a candidate becomes reachable, retaining its parent contract, dependencies and acceptance seam. See the [tracker rules](../agents/issue-tracker.md) for clearance and integration.

## M0: characterize the public contracts

| Ticket | Families | Ticket predecessors |
| --- | --- | --- |
| [C01: Characterize CLI arguments and pipes](../../.scratch/full-product/issues/01-characterize-cli-arguments-and-pipes.md) | F01 | — |
| [C02: Characterize Terminal input and restoration](../../.scratch/full-product/issues/02-characterize-terminal-input-and-restoration.md) | F02 | — |
| [C03: Characterize Command and mention discovery](../../.scratch/full-product/issues/03-characterize-command-and-mention-discovery.md) | F03 | — |
| [C04: Characterize Provider access and selection](../../.scratch/full-product/issues/04-characterize-provider-access-and-selection.md) | F04 | — |
| [C05: Characterize Turn streaming and interruption](../../.scratch/full-product/issues/05-characterize-turn-streaming-and-interruption.md) | F05 | — |
| [C06: Characterize Session lifecycle](../../.scratch/full-product/issues/06-characterize-session-lifecycle.md) | F06 | — |
| [C07: Characterize Workspace context](../../.scratch/full-product/issues/07-characterize-workspace-context.md) | F07 | — |
| [C08: Characterize Action authorization](../../.scratch/full-product/issues/08-characterize-action-authorization.md) | F08 | — |
| [C09: Characterize Settings and policy](../../.scratch/full-product/issues/09-characterize-settings-and-policy.md) | F09 | — |
| [C10: Characterize Extension lifecycle](../../.scratch/full-product/issues/10-characterize-extension-lifecycle.md) | F10 | — |
| [C11: Characterize Peer and control protocols](../../.scratch/full-product/issues/11-characterize-peer-and-control-protocols.md) | F11 | — |
| [C12: Characterize Background task ownership](../../.scratch/full-product/issues/12-characterize-background-task-ownership.md) | F12 | — |
| [C13: Characterize Host handoff](../../.scratch/full-product/issues/13-characterize-host-handoff.md) | F13 | — |
| [C14: Characterize Hosted capabilities](../../.scratch/full-product/issues/14-characterize-hosted-capabilities.md) | F14 | — |
| [C15: Characterize Distribution and support](../../.scratch/full-product/issues/15-characterize-distribution-and-support.md) | F15 | — |

## M1: enter, interact, or use a pipe

| Ticket | Families | Ticket predecessors |
| --- | --- | --- |
| [P01: Query the native CLI](../../.scratch/full-product/issues/16-query-the-native-cli.md) | F01 | — |
| [P02: Open a trusted or restricted workspace](../../.scratch/full-product/issues/17-open-a-trusted-or-restricted-workspace.md) | F02, F09 | P01 |
| [P03: Edit a draft and leave the terminal clean](../../.scratch/full-product/issues/18-edit-a-draft-and-leave-the-terminal-clean.md) | F02 | P02 |
| [P04: Discover and dismiss a command or mention](../../.scratch/full-product/issues/19-discover-and-dismiss-a-command-or-mention.md) | F02, F03 | P03 |
| [P05: Read and emit a single print result](../../.scratch/full-product/issues/20-read-and-emit-a-single-print-result.md) | F01 | P01 |

## M2: connect, route and stream

| Ticket | Families | Ticket predecessors |
| --- | --- | --- |
| [P06: Prove provider routing and consent offline](../../.scratch/multi-provider-chat/issues/01-offline-provider-routing.md) | F04, F05 | — |
| [P07: Save, reload and disconnect one Provider](../../.scratch/full-product/issues/21-save-reload-and-disconnect-one-provider.md) | F04 | P06 |
| [P08: Stream an Anthropic reply](../../.scratch/full-product/issues/22-stream-an-anthropic-reply.md) | F04, F05 | P06 |
| [P09: Stream an OpenAI reply](../../.scratch/full-product/issues/23-stream-an-openai-reply.md) | F04, F05 | P06 |
| [P10: Bound and interrupt a Turn](../../.scratch/full-product/issues/24-bound-and-interrupt-a-turn.md) | F05 | P06 |
| [P11: Prove the live three-prompt route](../../.scratch/full-product/issues/25-prove-the-live-three-prompt-route.md) | F04, F05 | P07, P08, P09 |
| [P12: Connect using an eligible account method](../../.scratch/full-product/issues/26-connect-using-an-eligible-account-method.md) | F04 | P07 |

## M3: keep a Session and its context across invocations

| Ticket | Families | Ticket predecessors |
| --- | --- | --- |
| [P13: Recover a Session without repeating an Action](../../.scratch/full-product/issues/27-recover-a-session-without-repeating-an-action.md) | F06 | — |
| [P14: Continue a named Session, or keep it transient](../../.scratch/full-product/issues/28-continue-a-named-session-or-keep-it-transient.md) | F06 | P13 |
| [P15: Fork, clear or export the intended history](../../.scratch/full-product/issues/29-fork-clear-or-export-the-intended-history.md) | F06 | P14 |
| [P16: Build context from the permitted workspace](../../.scratch/full-product/issues/30-build-context-from-the-permitted-workspace.md) | F07, F09 | — |
| [P17: Inspect memory and compact future context](../../.scratch/full-product/issues/31-inspect-memory-and-compact-future-context.md) | F06, F07 | P14, P16 |
| [P18: Read and write ordered stream records](../../.scratch/full-product/issues/32-read-and-write-ordered-stream-records.md) | F01, F11 | P14, P05 |
| [P19: Authorize a history transfer without a TUI](../../.scratch/full-product/issues/33-authorize-a-history-transfer-without-a-tui.md) | F01, F04, F11 | P18 |

## M4: authorize and observe workspace effects

| Ticket | Families | Ticket predecessors |
| --- | --- | --- |
| [P20: Approve or deny a particular Action](../../.scratch/full-product/issues/34-approve-or-deny-a-particular-action.md) | F05, F08, F09 | — |
| [P21: Read or search permitted files](../../.scratch/full-product/issues/35-read-or-search-permitted-files.md) | F07, F08 | P20 |
| [P22: Preview and apply a file change](../../.scratch/full-product/issues/36-preview-and-apply-a-file-change.md) | F06, F08 | P21, P13 |
| [P23: Edit a selected notebook cell](../../.scratch/full-product/issues/37-edit-a-selected-notebook-cell.md) | F08 | P22 |
| [P24: Run and interrupt an owned process](../../.scratch/full-product/issues/38-run-and-interrupt-an-owned-process.md) | F08, F09 | P20, P13 |
| [P25: Allow a scoped network tool operation](../../.scratch/full-product/issues/39-allow-a-scoped-network-tool-operation.md) | F08, F09 | P20 |
| [P26: Restore history, files or both](../../.scratch/full-product/issues/40-restore-history-files-or-both.md) | F06, F08 | P22 |
| [P27: Inspect and change the effective Action policy](../../.scratch/full-product/issues/41-inspect-and-change-the-effective-action-policy.md) | F08, F09 | P20 |
| [P51: Track a Session task list with TodoWrite](../../.scratch/full-product/issues/65-track-a-session-task-list-with-todowrite.md) | F02, F06, F08 | P20 |
| [P52: Collect answers with AskUserQuestion](../../.scratch/full-product/issues/66-collect-answers-with-ask-user-question.md) | F02, F05, F08 | P20 |
| [P53: Discover deferred tools with ToolSearch](../../.scratch/full-product/issues/67-discover-deferred-tools-with-tool-search.md) | F05, F08, F09 | P20 |

## M5: contribute commands and communicate with peers

| Ticket | Families | Ticket predecessors |
| --- | --- | --- |
| [P28: Install and remove a project-owned plugin](../../.scratch/full-product/issues/42-install-and-remove-a-project-owned-plugin.md) | F10 | — |
| [P29: Discover a skill or prompt command after reload](../../.scratch/full-product/issues/43-discover-a-skill-or-prompt-command-after-reload.md) | F03, F10 | P28 |
| [P30: Bound a hook invocation](../../.scratch/full-product/issues/44-bound-a-hook-invocation.md) | F08, F10 | P28 |
| [P31: Configure and call a peer as a client](../../.scratch/full-product/issues/45-configure-and-call-a-peer-as-a-client.md) | F09, F11 | — |
| [P32: Isolate peer authentication](../../.scratch/full-product/issues/46-isolate-peer-authentication.md) | F11 | P31 |
| [P33: Serve a supported peer request](../../.scratch/full-product/issues/47-serve-a-supported-peer-request.md) | F11 | — |
| [P34: Drive a Turn from a programmatic client](../../.scratch/full-product/issues/48-drive-a-turn-from-a-programmatic-client.md) | F01, F08, F11 | P18, P20 |

## M6: leave work running or hand it off

| Ticket | Families | Ticket predecessors |
| --- | --- | --- |
| [P35: Delegate a bounded subtask](../../.scratch/full-product/issues/49-delegate-a-bounded-subtask.md) | F05, F08, F12 | P20 |
| [P36: Detach and reattach to one owner](../../.scratch/full-product/issues/50-detach-and-reattach-to-one-owner.md) | F06, F12 | P20 |
| [P37: Observe, stop and remove owned background work](../../.scratch/full-product/issues/51-observe-stop-and-remove-owned-background-work.md) | F12 | P36 |
| [P38: Hand a Session to an editor or desktop host](../../.scratch/full-product/issues/52-hand-a-session-to-an-editor-or-desktop-host.md) | F13 | — |
| [P39: Use a local terminal or clipboard integration](../../.scratch/full-product/issues/53-use-a-local-terminal-or-clipboard-integration.md) | F02, F13 | P03 |
| [P40: Use an optional browser, mobile or voice capability](../../.scratch/full-product/issues/54-use-an-optional-browser-mobile-or-voice-capability.md) | F13 | — |
| [P41: Continue a remotely owned Session](../../.scratch/full-product/issues/55-continue-a-remotely-owned-session.md) | F12, F14 | P36 |
| [P42: Inspect account, quota and organizational policy](../../.scratch/full-product/issues/56-inspect-account-quota-and-organizational-policy.md) | F09, F14 | — |
| [P43: Request a hosted review, gateway or sharing operation](../../.scratch/full-product/issues/57-request-a-hosted-review-gateway-or-sharing-operation.md) | F14 | — |
| [P54: Run and stop a bounded Workflow](../../.scratch/full-product/issues/68-run-and-stop-a-bounded-workflow.md) | F05, F08, F12 | P35 |
| [P55: Coordinate Tasks across agent teams](../../.scratch/full-product/issues/69-coordinate-tasks-across-agent-teams.md) | F06, F08, F12 | P35, P36 |

## M7: deliver and certify what actually works

| Ticket | Families | Ticket predecessors |
| --- | --- | --- |
| [P44: Install the independently named executable](../../.scratch/full-product/issues/58-install-the-independently-named-executable.md) | F01, F15 | — |
| [P45: Update or keep the last runnable version](../../.scratch/full-product/issues/59-update-or-keep-the-last-runnable-version.md) | F15 | P44 |
| [P46: Import, purge or uninstall with explicit scope](../../.scratch/full-product/issues/60-import-purge-or-uninstall-with-explicit-scope.md) | F06, F15 | P14, P44 |
| [P47: Diagnose a failure without disclosing data](../../.scratch/full-product/issues/61-diagnose-a-failure-without-disclosing-data.md) | F09, F15 | P44 |
| [P48: Certify Windows terminal access and presentation](../../.scratch/full-product/issues/62-certify-windows-terminal-access-and-presentation.md) | F02, F03 | P03, P04 |
| [P49: Certify an additional claimed platform](../../.scratch/full-product/issues/63-certify-an-additional-claimed-platform.md) | F02, F04, F12, F15 | P44, P45, P46 |
| [P50: Close the release scope against evidence](../../.scratch/full-product/issues/64-close-the-release-scope-against-evidence.md) | F01–F15 | P48 |

## Terminal customization

These tickets belong to no milestone gate. Their [spec](../../.scratch/terminal-customization/spec.md) states how each entry is verified.

| Ticket | Families | Ticket predecessors |
| --- | --- | --- |
| [P56: Show a custom status line below the composer](../../.scratch/terminal-customization/issues/01-status-line.md) | F02, F03, F05, F08, F09, F12 | P03, P04 |
| [P57: Select the output style for the next Turn](../../.scratch/terminal-customization/issues/02-output-style.md) | F03, F05, F07, F09, F10 | P04, P16, P18 |
| [P58: Preview, save or cancel a terminal theme](../../.scratch/terminal-customization/issues/03-theme.md) | F02, F03, F09, F10 | P02, P03, P04 |
| [P59: Customize keyboard shortcuts by focus context](../../.scratch/terminal-customization/issues/04-keybindings.md) | F02, F03, F09, F13 | P03, P04 |
| [P60: Edit a multiline draft in Vim mode](../../.scratch/terminal-customization/issues/05-vim.md) | F02, F03, F05, F09 | P03, P04 |

Ticket predecessors are in addition to D0, per-entry evidence, conditional dependencies and any required human decisions in the linked ticket. Milestone gates mark completion only and do not hold back a ticket ([ADR 0029](../adr/0029-clear-a-ticket-on-its-own-prerequisites.md)). P06 is the original multi-provider routing ticket.
