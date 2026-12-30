# 0069. Revoke a ChatGPT subscription sign-in at logout and always delete locally

- Status: accepted
- Date: 2026-12-17
- Decided by: not recorded
- Kind: deliberate difference (agent's call)
- Deviates from reference: yes: logout revokes a ChatGPT subscription sign-in, a Provider the comparator does not serve
- Spec: f04/R48
- Amends: none
- Amended by: none
- Superseded by: none

## Context

None recorded.

## Decision

Logging out of a ChatGPT subscription account revokes its grant at the sign-in service before the account is deleted locally, as the Claude subscription account's logout already does. One revoke request is sent to `/oauth/revoke`: the saved refresh token, or the access token when no refresh token is saved (then without `client_id`). Any 2xx answer is success; a non-2xx answer, an unreachable service or no answer within `REVOKE_TIMEOUT` (5 seconds) is a failed revoke. The local delete happens whatever the answer; only the selected account is touched, its siblings stay saved, and an `openai` authorization without `plan_provider` is not revoked. Antigravity stays local. The revoke request takes no address or client from the environment.

A failed revoke gives one warning built from fixed text and the status number, never the service's own text: `The sign-in service did not revoke the sign-in (HTTP {status}).`, `Could not reach the subscription sign-in service.` or `The sign-in service did not answer the revoke in time.` Only after the local delete succeeded does the warning add ` The account is removed from this computer.`; when the delete failed, nothing says the account was removed. Warnings are shown before the logout result: on standard error for the command line, before the line in the shell, and in `/connect` before the notice about the account in use. The warnings are one list for the process, which is right while a process holds one Session. The `--revoke` option is gone.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

Evidence: the offline tests in `crates/ryuzi-engine/src/adapters/output/enrollment.rs` (including `claude_logout_revokes_then_deletes_even_when_the_service_refuses`, `chatgpt_logout_revokes_the_refresh_token_then_deletes`, `chatgpt_logout_revokes_the_access_token_when_no_refresh_token_is_saved`, `chatgpt_logout_deletes_and_warns_with_the_status_alone_when_the_service_refuses`, `chatgpt_logout_deletes_and_warns_when_the_service_is_unreachable`, `chatgpt_logout_gives_a_silent_service_the_revoke_time_out_then_deletes`, `revoke_warning_reflects_the_local_delete_result`, `each_logout_path_revokes_each_removed_chatgpt_subscription_once`, `chatgpt_logout_keeps_the_account_saved_until_the_revoke_is_answered`) and the panel test `active_removal_shows_any_revoke_warning_before_the_route_notice` in `apps/cli/src/adapters/input/tui/conversation/sign_in.rs`; static reading of the first-party client, not measured, with no request sent to a real service. Open: the order and timeout against the first-party client, the headers, what the service answers, and the points in the compatibility register.
