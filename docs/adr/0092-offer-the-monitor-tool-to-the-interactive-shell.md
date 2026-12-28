# 0092. Offer the Monitor tool to the interactive shell's main conversation, bounded as recorded

- Status: accepted
- Date: 2026-12-21
- Decided by: the implementer of ticket f12-background-and-delegated-work/12, under the owner's delegation: the shell's offer by decision D14 of the [F12 spec](../specs/2026-12-18-f12-background-and-delegated-work/spec.md#decision-log), the bounded schema by the owner's rule that a recording wins over a ticket (2026-12-14)
- Kind: parity (agent's call)
- Deviates from reference: yes: a call with `ws` alone is still refused in Ryuzi's own text
- Spec: f12-background-and-delegated-work/R30
- Amends: 0070
- Amended by: none
- Superseded by: none

## Context

ADR 0070 offers `Monitor` to print mode's main conversation alone and leaves the interactive shell without it. Ticket 12 (R30) adds the shell's offer and, by the ticket's reading of the reference's source, a `persistent` member that keeps a watch running past `timeout_ms` until `TaskStop` or the Session's end.

The recording made for the ticket, `bg-monitor-persistent-120x40.json`, shows the comparator's shell with the bounded schema: it has no `persistent` member, and a call that sends `persistent: true` with `timeout_ms` 1000 starts a watch of 1 s whose start result reports `timeoutMs` 1000 and `persistent` false. The watch expires after 1 s with its one notice, and the line its command prints three seconds after the start is never delivered. The source agrees: the comparator offers its schema with `persistent` (chunk-pttehbb1.js `Re`, a start result with `timeoutMs` 0) only while `Bje()` is false, and `Bje()` is `K() || Gt("tengu_breezy_crescent", true)` (chunk-d822kf2c.js): true in print mode and, in the shell, while the vendor flag keeps its default. Ryuzi has no flag service. Under the owner's rule that a recording wins over a ticket, the shell gets the bounded schema.

## Decision

This record amends ADR 0070; the rest of ADR 0070 stands.

**The interactive offer.** The interactive shell's main conversation is offered `Monitor` as print mode's is: a deferred tool that `ToolSearch` with `select:Monitor` loads and that is then listed in name order, listed with the other built-in tools for a Model without tool search. A sub-agent and a run with no shell are still offered none, and a deny rule for the whole `Monitor` tool or one that covers `Bash` removes it as ADR 0070 says, in the shell as in print mode.

**The schema and the timeout.** The shell's schema has the members of print mode's: `description`, `timeout_ms`, `command` and `ws`, and no `persistent` (`bg-monitor-tty-120x40.json` and `bg-monitor-persistent-120x40.json`, `expected.definitions.Monitor`). Only the description of `timeout_ms` differs: it states the shell's cap. A timeout above 1800000 counts as 1800000 in the shell, where print mode's cap stays 600000 (chunk-d822kf2c.js `Smt`). Print mode's schema is unchanged.

**The lifetime of a command watch.** The shell ignores `persistent: true` because its schema omits that member. A watch ends when its command exits, at its timeout with one notice, by `TaskStop`, or with the Session. Interrupting the Turn that started a watch in the shell stops that watch. Watches from earlier Turns continue. The start result the journal keeps is `{"taskId", "timeoutMs", "persistent": false}` with the timeout in force, in the shell as in print mode.

**Permission checks.** A Monitor call in the shell is checked as ADR 0070 says: the input first, then the decision of its command as Bash's, each allow rule for the whole `Monitor` tool standing in the place of one for the whole `Bash` tool. Where that decision asks, the shell asks with its permission prompt, whose form for Monitor is not measured.

**What the shell shows.** The call's row is `● Monitor(<description>)` and its start row `⎿  Monitor started · task <id> · timeout <time>`, drawn when the call returns. Events and the end are told as background commands' ends are: once no Turn runs, as the prompt of a notification Turn. The notifications of monitors that wait together go into one Turn, one block each, in order; each event draws the row `● Monitor event: <event> · <description>`, cut at the screen's edge with `…`, and the end draws its summary, such as `● Monitor "<description>" stream ended`.

**The WebSocket source.** A call with `ws` alone is still refused in Ryuzi's own text, in the shell as in print mode.

## Options not chosen

The schema with `persistent` and a watch without a timeout: it is what the ticket and decision D14 asked for, but the comparator does not offer it in the measured conditions, and building it would add what the recording lacks.

## Consequences

R30 stays `partial` because the `ws` source is refused and the persistent variant is absent. The recording names `1 monitor` where Ryuzi's footer counts background commands as shells. The recordings do not cover the permission prompt, `TaskStop` on a shell's watch, interrupting the launching Turn, Session exit with an active watch, multiline rows or delivery alongside other background tasks.

**Note 2026-12-29.** The footer now counts a watch as the recording does, `1 monitor`, and not among the shells.

## Evidence

Evidence: the comparator recordings `bg-monitor-tty-120x40.json` and `bg-monitor-persistent-120x40.json` (case `persistent-tty`, smoke pin 22c67de30d21ccd5); static reading of chunk-pttehbb1.js (`Ae`, `Re`, `De`, the start result) and chunk-d822kf2c.js (`Bje`, `kxd`, `Smt`); terminal tests `the_shell_shows_a_monitors_lines_as_event_rows_and_its_end` and `the_shell_drops_persistent_and_stops_the_watch_at_its_timeout` in `apps/cli/tests/terminal_monitor.rs`; offline tests in `crates/ryuzi-engine/src/application/tools.rs` and `crates/ryuzi-engine/src/application/tools/monitor.rs`.
