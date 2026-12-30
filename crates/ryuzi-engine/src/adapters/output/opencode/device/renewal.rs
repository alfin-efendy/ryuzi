//! Renew the pinned Go grant before authenticated work (F04 R65).
use super::*;
use crate::adapters::output::{enrollment::GrantError, plan};

#[derive(Debug, PartialEq, Eq)]
pub(in crate::adapters::output) enum RenewalError {
    InvalidGrant,
    Reconnect,
    NoMembership,
    Unavailable,
    Interrupted,
}

impl RenewalError {
    pub(in crate::adapters::output) fn message(&self) -> &'static str {
        match self {
            Self::InvalidGrant | Self::Reconnect => RECONNECT,
            Self::NoMembership => NO_ORG,
            Self::Unavailable => "Could not renew OpenCode Go access. Try again.",
            Self::Interrupted => "Interrupted.",
        }
    }
}

pub fn reconnect(key: &Credential) -> bool {
    key.authorization
        .as_deref()
        .is_some_and(|grant| grant["reconnect_required"] == true)
}

pub(in crate::adapters::output) fn current<P: Protect>(
    store: &Protected<P>,
    effort: &catalog::Effort,
    key: &Credential,
    stop: &Interrupt,
) -> Result<Credential, RenewalError> {
    current_at(
        store,
        effort,
        key,
        stop,
        || {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(u64::MAX, |t| t.as_secs())
        },
        Duration::from_secs(30),
    )
}

pub(super) fn current_at<P: Protect>(
    store: &Protected<P>,
    effort: &catalog::Effort,
    key: &Credential,
    stop: &Interrupt,
    now: impl Fn() -> u64,
    timeout: Duration,
) -> Result<Credential, RenewalError> {
    let console = Console::new(effort, stop);
    let mut rotated = false;
    let mut rejected = false;
    let result = store.oauth_key_if(
        OpenCodeGo::ID,
        key,
        stop,
        |grant| {
            binding(grant)?;
            opaque(grant, "refresh_token")?;
            Ok(grant["reconnect_required"] != true
                && seconds(grant, "expires_at")? <= now().saturating_add(300))
        },
        |grant| match console.rotate(grant, &now, timeout) {
            // Commit the refusal under the same lock and revision check as a rotation.
            Err(GrantError::Refused(400, _)) => {
                rejected = true;
                let mut blocked = grant.clone();
                blocked["reconnect_required"] = json!(true);
                Ok(blocked)
            }
            result => {
                rotated = true;
                result
            }
        },
    );
    let mut fresh = result.map_err(|error| {
        effort.forget_go(key);
        match error {
            GrantError::Interrupted => RenewalError::Interrupted,
            _ => RenewalError::Unavailable,
        }
    })?;
    fresh.combo = key.combo;
    key.note_rotation(OpenCodeGo::ID, &fresh);
    if reconnect(&fresh) {
        // The new pair and the block are durable before any membership request.
        // Even a confirmed membership cannot transfer the old Session to a new org.
        effort.forget_go(key);
        plan::forget_go(key);
        if rejected {
            return Err(RenewalError::InvalidGrant);
        }
        if rotated {
            let orgs = console
                .get(identity::ORGS, fresh.secret())
                .map_err(|_| RenewalError::Unavailable)?;
            let org = fresh
                .authorization
                .as_deref()
                .and_then(|g| g["org_id"].as_str());
            // Only a valid list without the organization means a missing membership.
            organization(&orgs, org).map_err(|error| match error {
                NO_ORG => RenewalError::NoMembership,
                _ => RenewalError::Unavailable,
            })?;
        }
        return Err(RenewalError::Reconnect);
    }
    Ok(fresh)
}

impl Console<'_> {
    fn rotate(
        &self,
        grant: &Value,
        now: impl FnOnce() -> u64,
        timeout: Duration,
    ) -> Result<Value, GrantError> {
        let body = json!({
            "client_id": identity::CLIENT_ID,
            "grant_type": "refresh_token",
            "refresh_token": grant["refresh_token"],
        });
        let response = http::post_with_timeout(
            &self.endpoint,
            identity::DEVICE_TOKEN,
            &identity::console_headers(None, None),
            body.to_string().as_bytes(),
            timeout,
            Some(self.stop),
        )
        .map_err(|_| UNAVAILABLE)?;
        let status = response.status;
        let pair = catalog::read_json(response)?;
        if status == 400 && pair["error"] == "invalid_grant" {
            return Err(GrantError::Refused(status, "invalid_grant".into()));
        }
        if !(200..300).contains(&status) || pair.get("error").is_some() {
            return Err(INVALID.into());
        }
        let mut updated = grant.clone();
        updated["expires_at"] = json!(now()
            .checked_add(seconds(&pair, "expires_in")?)
            .ok_or(INVALID)?);
        updated["access_token"] = json!(opaque(&pair, "access_token")?);
        updated["refresh_token"] = json!(opaque(&pair, "refresh_token")?);
        if !pair["org_id"].is_null() && pair["org_id"] != grant["org_id"] {
            updated["org_id"] = json!(opaque(&pair, "org_id")?);
            updated.as_object_mut().ok_or(INVALID)?.remove("org_name");
            updated["reconnect_required"] = json!(true);
        }
        Ok(updated)
    }
}
