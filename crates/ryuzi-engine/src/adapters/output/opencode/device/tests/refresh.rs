use super::super::renewal::current_at;
use super::*;
use crate::adapters::output::{
    credentials::{Change, Dpapi, FILE},
    plan::{self, AccountUsage},
    profile::tests::Scratch,
};
use crate::application::chat::Provider;
use std::sync::Barrier;

const GO: &str = OpenCodeGo::ID;
const NOW: u64 = 10_000;
const TIMEOUT: Duration = Duration::from_secs(10);

struct Account {
    dir: Scratch,
    pinned: Credential,
}

impl Account {
    fn new(expires: u64) -> Self {
        let dir = Scratch::new(&format!(
            "go-refresh-{}",
            crate::adapters::output::history::new_session_id()
        ));
        let mut store = Protected::at(Some(dir.0.join(FILE)), Dpapi);
        let key = Credential::oauth(json!({
            "plan_provider":GO,"client_id":"opencode-cli","server":"https://opencode.ai/console",
            "access_token":"test-old-access","refresh_token":"test-old-refresh",
            "expires_at":expires,"user_id":"test-member","org_id":"test-org","org_name":"Work"
        }), None).unwrap();
        store.change(GO, Change::Add("work", &key, false)).unwrap();
        store
            .change(
                GO,
                Change::Add("personal", &Credential::api_key("test-go-key-0001"), false),
            )
            .unwrap();
        Self {
            dir,
            pinned: store.named(GO, "work").unwrap(),
        }
    }

    fn store(&self) -> Protected {
        Protected::at(Some(self.dir.0.join(FILE)), Dpapi)
    }

    fn saved(&self) -> Credential {
        self.store().named(GO, "work").unwrap()
    }

    fn current(&self, effort: &catalog::Effort, now: u64) -> Result<Credential, RenewalError> {
        current_at(
            &self.store(),
            effort,
            &self.pinned,
            &Interrupt::default(),
            || now,
            TIMEOUT,
        )
    }
}

#[test]
fn go_refresh_at_five_minutes_rotates_once_for_two_readers() {
    let account = Account::new(NOW + 301);
    let ((early, readers), requests) = serve_console(
        vec![(200, token())],
        |_| {},
        |effort| {
            let early = account.current(effort, NOW);
            let start = Barrier::new(2);
            let read = || {
                start.wait();
                account.current(effort, NOW + 1)
            };
            let readers = thread::scope(|s| {
                let second = s.spawn(read);
                [read(), second.join().unwrap()]
            });
            (early, readers)
        },
    );
    assert_eq!(early.unwrap().secret(), "test-old-access");
    assert_eq!(requests.len(), 1);
    for reader in readers {
        let key = reader.unwrap();
        assert_eq!(key.secret(), "test-go-access");
        assert_eq!(key.authorization.as_deref().unwrap()["org_id"], "test-org");
        assert_eq!(key.revision, account.pinned.revision);
    }
    let request = &requests[0];
    assert!(request
        .head
        .starts_with("POST /console/auth/device/token HTTP/1.1\r\n"));
    assert!(request.head.contains("Content-Type: application/json\r\n"));
    assert!(request.head.contains("Accept: application/json\r\n"));
    assert!(request
        .head
        .contains(&format!("User-Agent: {}\r\n", crate::identity::USER_AGENT)));
    assert!(!request.head.to_ascii_lowercase().contains("authorization:"));
    assert_eq!(
        request.body,
        json!({
            "grant_type":"refresh_token","refresh_token":"test-old-refresh","client_id":"opencode-cli"
        })
    );
}

#[test]
fn go_refresh_saves_pair_and_receipt_expiry_before_failed_config() {
    for org in [None, Some(Value::Null), Some(json!("test-org"))] {
        let account = Account::new(1);
        let mut pair = token();
        if let Some(id) = org {
            pair["org_id"] = id;
        }
        let before = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let (result, requests) = serve_console(
            vec![(200, pair), (503, json!({"error":"test-go-access"}))],
            |i| {
                if i == 3 {
                    let saved = account.saved();
                    let grant = saved.authorization.as_deref().unwrap();
                    assert_eq!(grant["refresh_token"], "test-go-refresh");
                    assert_eq!(grant["access_token"], "test-go-access");
                }
            },
            |effort| {
                permitted(
                    &account.store(),
                    effort,
                    &account.pinned,
                    &Interrupt::default(),
                )
            },
        );
        assert_eq!(requests.len(), 3);
        assert!(!result.unwrap_err().contains("test-go-access"));
        let saved = account.saved();
        let grant = saved.authorization.as_deref().unwrap();
        let after = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert!((before + 3600..=after + 3600).contains(&grant["expires_at"].as_u64().unwrap()));
        assert_eq!(saved.revision, account.pinned.revision);
        assert_eq!(grant["org_id"], "test-org");
        assert_eq!(grant["org_name"], "Work");
        let (rows, next) = serve_console(
            vec![
                (200, go_config(json!({"m2":{"disabled":true}}))),
                (200, catalog()),
            ],
            |_| {},
            |effort| permitted(&account.store(), effort, &saved, &Interrupt::default()),
        );
        assert_eq!(
            rows.unwrap()
                .into_iter()
                .map(|row| row.id)
                .collect::<Vec<_>>(),
            ["alias", "m3", "m1"]
        );
        assert_eq!(next.len(), 3);
        for request in [&requests[1], &next[0]] {
            assert!(request.head.starts_with("GET /zen/go/v1/usage "));
            assert!(request
                .head
                .contains("Authorization: Bearer test-go-access\r\n"));
            assert!(request.head.contains("x-opencode-org-id: test-org\r\n"));
        }
        for request in [&requests[2], &next[1]] {
            assert!(request.head.starts_with("GET /console/api/v2/config "));
            assert!(request
                .head
                .contains("Authorization: Bearer test-go-access\r\n"));
            assert!(request.head.contains("x-org-id: test-org\r\n"));
            assert!(!request.head.contains("test-old-access"));
        }
        assert!(!next[2].head.contains("Authorization:"));
    }
}

#[test]
fn go_device_reload_forgets_cached_rows_when_usage_is_denied() {
    let account = Account::new(u64::MAX);
    for (status, expected) in [(403, NO_GO), (401, UNAVAILABLE), (503, UNAVAILABLE)] {
        let (result, requests) = serve_with_usage(
            status,
            vec![(200, catalog()), (200, config()), (200, catalog())],
            |_| {},
            |effort| {
                let stop = Interrupt::default();
                let rows = effort.discover_go(&stop).unwrap();
                effort.refresh_go_for(&account.pinned, rows);
                assert!(!effort.go_ids(&account.pinned).is_empty());
                let result = permitted(&account.store(), effort, &account.pinned, &stop);
                assert!(effort.go_ids(&account.pinned).is_empty());
                result
            },
        );
        assert_eq!(result.unwrap_err(), expected);
        assert_eq!(requests.len(), 2);
        assert!(requests[1].head.starts_with("GET /zen/go/v1/usage "));
        assert_eq!(account.saved(), account.pinned);
    }
}

#[test]
fn go_refresh_new_org_requires_login_even_after_restart() {
    let account = Account::new(1);
    let mut pair = token();
    pair["org_id"] = json!("test-second");
    let usage = || AccountUsage::new(GO, "work", false);
    plan::observe(GO, &account.pinned, true, Some(json!({"used":23})), None);
    assert!(plan::cached(usage(), &account.pinned).is_some());
    let (result, requests) = serve_console(
        vec![
            (200, catalog()),
            (200, pair),
            (200, json!([{"id":"test-second","name":"Second"}])),
        ],
        |_| {},
        |effort| {
            let rows = effort.discover_go(&Interrupt::default()).unwrap();
            effort.refresh_go_for(&account.pinned, rows);
            let go = OpenCodeGo::new(effort.clone());
            assert!(!go
                .connect(&account.pinned)
                .unwrap()
                .models
                .unwrap()
                .is_empty());
            let result = account.current(effort, NOW);
            assert!(go
                .connect(&account.pinned)
                .unwrap()
                .models
                .unwrap()
                .is_empty());
            result
        },
    );
    assert_eq!(result.unwrap_err(), RenewalError::Reconnect);
    assert_eq!(requests.len(), 3);
    assert!(requests[2].head.starts_with("GET /console/api/orgs "));
    assert!(requests[2]
        .head
        .contains("Authorization: Bearer test-go-access\r\n"));
    assert!(!requests[2].head.contains("x-org-id"));
    let saved = account.saved();
    let grant = saved.authorization.as_deref().unwrap();
    assert_eq!(grant["org_id"], "test-second");
    assert!(grant.get("org_name").is_none());
    assert_eq!(grant["refresh_token"], "test-go-refresh");
    assert!(plan::cached(usage(), &saved).is_none());
    assert!(plan::cached(usage(), &account.pinned).is_none());

    let ((), calls) = serve_console(
        vec![],
        |_| {},
        |effort| {
            let stop = Interrupt::default();
            for key in [&saved, &account.pinned] {
                assert_eq!(
                    current_at(&account.store(), effort, key, &stop, || NOW + 5000, TIMEOUT)
                        .unwrap_err(),
                    RenewalError::Reconnect
                );
                assert!(permitted(&account.store(), effort, key, &stop).is_err());
                assert!(account.store().plan_key(GO, key, &stop).is_err());
            }
            let go = OpenCodeGo::new(effort.clone());
            let request = crate::application::chat::Request {
                model: "m1".into(),
                messages: vec![crate::domain::session::Message::User("test-history".into())],
                tools: vec![],
                context: Default::default(),
            };
            let result = go.stream(
                &request,
                &saved,
                &mut |_| panic!(),
                &mut |_| panic!(),
                &stop,
            );
            assert!(
                matches!(result, Err(crate::domain::turn::TurnError::Invalid(message)) if message.contains("Reconnect"))
            );
        },
    );
    assert!(calls.is_empty());
    let mut login = account.pinned.authorization.as_deref().unwrap().clone();
    login["expires_at"] = json!(u64::MAX);
    let login = Credential::oauth(login, None).unwrap();
    account
        .store()
        .change(GO, Change::Add("work", &login, true))
        .unwrap();
    let fresh = account.saved();
    assert_ne!(fresh.revision, saved.revision);
    assert!(account
        .store()
        .plan_key(GO, &fresh, &Interrupt::default())
        .is_ok());
}

#[test]
fn go_refresh_missing_membership_never_falls_back_to_the_old_org() {
    let account = Account::new(1);
    let mut pair = token();
    pair["org_id"] = json!("test-second");
    let (result, calls) = serve_console(
        vec![(200, pair), (200, json!([{"id":"test-org","name":"Work"}]))],
        |_| {},
        |effort| account.current(effort, NOW),
    );
    assert_eq!(calls.len(), 2);
    assert_eq!(result.unwrap_err(), RenewalError::NoMembership);
    let saved = account.saved();
    assert_eq!(
        saved.authorization.as_deref().unwrap()["org_id"],
        "test-second"
    );
    assert!(account
        .store()
        .plan_key(GO, &saved, &Interrupt::default())
        .is_err());
}

#[test]
fn go_refresh_malformed_membership_reply_is_not_a_missing_membership() {
    for orgs in [
        json!({"orgs":[{"id":"test-second","name":"Second"}]}),
        json!([{"id":"test-second"}]),
    ] {
        let account = Account::new(1);
        let mut pair = token();
        pair["org_id"] = json!("test-second");
        let (result, calls) = serve_console(
            vec![(200, pair), (200, orgs)],
            |_| {},
            |effort| account.current(effort, NOW),
        );
        assert_eq!(calls.len(), 2);
        assert_eq!(result.unwrap_err(), RenewalError::Unavailable);
        let saved = account.saved();
        assert_eq!(
            saved.authorization.as_deref().unwrap()["org_id"],
            "test-second"
        );
        assert!(account
            .store()
            .plan_key(GO, &saved, &Interrupt::default())
            .is_err());
    }
}

#[test]
fn go_refresh_only_400_invalid_grant_is_definitive() {
    for (status, body, expected) in [
        (
            400,
            json!({"error":"invalid_grant","error_description":"test-old-refresh"}),
            RenewalError::InvalidGrant,
        ),
        (
            403,
            json!({"error":"invalid_grant"}),
            RenewalError::Unavailable,
        ),
        (
            200,
            json!({"error":"invalid_grant"}),
            RenewalError::Unavailable,
        ),
        (
            400,
            json!({"error":"test-old-access"}),
            RenewalError::Unavailable,
        ),
        (307, token(), RenewalError::Unavailable),
    ] {
        let account = Account::new(NOW);
        let (result, requests) = serve_console(
            vec![(status, body)],
            |_| {},
            |effort| account.current(effort, NOW),
        );
        assert_eq!(requests.len(), 1);
        let error = result.unwrap_err();
        assert_eq!(error, expected);
        assert!(!error.message().contains("test-"));
        assert_eq!(account.saved(), account.pinned);
    }
}

#[test]
fn go_refresh_rejects_incomplete_pairs_without_writing() {
    for (field, value) in [
        ("access_token", Value::Null),
        ("refresh_token", json!(" ")),
        ("access_token", json!("bad\r\nvalue")),
        ("expires_in", json!(0)),
        ("expires_in", json!(u64::MAX)),
        ("org_id", json!("")),
    ] {
        let account = Account::new(NOW + 299);
        let mut reply = token();
        reply[field] = value;
        let (result, requests) = serve_console(
            vec![(200, reply)],
            |_| {},
            |effort| account.current(effort, NOW),
        );
        assert_eq!(requests.len(), 1);
        assert_eq!(result.unwrap_err(), RenewalError::Unavailable);
        assert_eq!(account.saved(), account.pinned);
    }
}

#[test]
fn go_refresh_timeout_stops_before_discovery() {
    let account = Account::new(NOW);
    let (result, requests) = serve_console(
        vec![(200, token())],
        |_| thread::sleep(Duration::from_millis(600)),
        |effort| {
            current_at(
                &account.store(),
                effort,
                &account.pinned,
                &Interrupt::default(),
                || NOW,
                Duration::from_millis(300),
            )
        },
    );
    assert_eq!(requests.len(), 1);
    assert_eq!(result.unwrap_err(), RenewalError::Unavailable);
    assert_eq!(account.saved(), account.pinned);
}

#[test]
fn go_refresh_failed_protection_keeps_the_saved_pair() {
    struct ReadOnly;
    impl Protect for ReadOnly {
        fn protect(&self, _: &[u8], _: &str) -> Result<Vec<u8>, String> {
            Err("cannot save test-go-refresh".into())
        }
        fn unprotect(&self, blob: &[u8], scope: &str) -> Result<Vec<u8>, String> {
            Dpapi.unprotect(blob, scope)
        }
    }
    let account = Account::new(NOW);
    let store = Protected::at(Some(account.dir.0.join(FILE)), ReadOnly);
    let (result, requests) = serve_console(
        vec![(200, token())],
        |_| {},
        |effort| {
            current_at(
                &store,
                effort,
                &account.pinned,
                &Interrupt::default(),
                || NOW,
                TIMEOUT,
            )
        },
    );
    assert_eq!(requests.len(), 1);
    assert_eq!(result.unwrap_err(), RenewalError::Unavailable);
    assert_eq!(account.saved(), account.pinned);
}

#[test]
fn go_logout_during_refresh_invalidates_the_old_revision_even_after_signing_in_again() {
    use crate::adapters::output::enrollment;

    for sign_in_again in [false, true] {
        let account = Account::new(NOW);
        let personal = account.store().named(GO, "personal").unwrap();
        let replacement = std::cell::OnceCell::new();
        let (result, requests) = serve_console(
            vec![(200, token())],
            |_| {
                // The server has the refresh request but has not replied yet.
                let mut store = account.store();
                assert_eq!(enrollment::logout(&mut store, GO, "work"), Ok(None));
                assert!(store.named(GO, "work").is_err());
                if sign_in_again {
                    let mut grant = account.pinned.authorization.as_deref().unwrap().clone();
                    grant["expires_at"] = json!(NOW + 3600);
                    grant["access_token"] = json!("test-new-sign-in");
                    let next = Credential::oauth(grant, None).unwrap();
                    store.change(GO, Change::Add("work", &next, false)).unwrap();
                    let saved = account.saved();
                    assert_ne!(saved.revision, account.pinned.revision);
                    replacement.set(saved).unwrap();
                }
            },
            |effort| account.current(effort, NOW),
        );
        assert_eq!(requests.len(), 1);
        assert!(requests[0]
            .head
            .starts_with("POST /console/auth/device/token "));
        assert_eq!(result.unwrap_err(), RenewalError::Unavailable);
        let ((), calls) = serve_console(
            vec![],
            |_| {},
            |effort| {
                let store = account.store();
                let stop = Interrupt::default();
                assert!(permitted(&store, effort, &account.pinned, &stop).is_err());
                assert_eq!(store.named(GO, "personal").unwrap(), personal);
                assert_eq!(store.named(GO, "work").ok(), replacement.into_inner());
                if sign_in_again {
                    let next = account.saved();
                    let current =
                        current_at(&store, effort, &next, &stop, || NOW, TIMEOUT).unwrap();
                    assert_eq!(current.secret(), "test-new-sign-in");
                    assert_eq!(current.revision, next.revision);
                    assert_eq!(current.authorization, next.authorization);
                }
            },
        );
        assert!(calls.is_empty());
    }
}

#[test]
fn go_logout_evicts_only_the_removed_revision_from_usage() {
    use crate::adapters::output::enrollment::{self, Revoking};
    use crate::application::chat::CredentialStore;

    for action in ["default", "selected", "label"] {
        let account = Account::new(NOW);
        let mut store = account.store();
        let personal = store.named(GO, "personal").unwrap();
        let cached = |key: &Credential| {
            plan::cached(
                AccountUsage::new(GO, key.account_label.as_deref().unwrap(), false),
                key,
            )
        };
        for key in [&account.pinned, &personal] {
            plan::observe(GO, key, true, Some(json!({"used":23})), None);
            assert!(cached(key).is_some());
        }
        match action {
            "default" => assert!(Revoking::new(store).remove(GO).unwrap()),
            "selected" => {
                store.change(GO, Change::Use("personal")).unwrap();
                Revoking::new(store)
                    .remove_selected(GO, &account.pinned)
                    .unwrap();
            }
            _ => assert_eq!(enrollment::logout(&mut store, GO, "work"), Ok(None)),
        }
        assert!(cached(&personal).is_some(), "{action}");
        assert!(cached(&account.pinned).is_none(), "{action}");
    }
}

#[test]
fn go_refresh_cannot_follow_or_overwrite_a_replacement() {
    let account = Account::new(NOW);
    let replacement = Credential::api_key("test-replacement");
    let (result, requests) = serve_console(
        vec![(200, token())],
        |_| {
            account
                .store()
                .change(GO, Change::Add("work", &replacement, true))
                .unwrap();
        },
        |effort| account.current(effort, NOW),
    );
    assert_eq!(requests.len(), 1);
    assert_eq!(result.unwrap_err(), RenewalError::Unavailable);
    let saved = account.saved();
    assert_ne!(saved.revision, account.pinned.revision);
    assert_eq!(saved.secret(), replacement.secret());
    let (result, calls) = serve_console(vec![], |_| {}, |effort| account.current(effort, NOW));
    assert!(result.is_err());
    assert!(calls.is_empty());
    assert_eq!(account.saved(), saved);
}
