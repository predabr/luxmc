use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

const EVENTS: [&str; 2] = ["launch_failed", "game_crashed"];
const CATEGORIES: [&str; 12] = [
    "authentication",
    "network_dns",
    "network_refused",
    "network_mod_mismatch",
    "mod_conflict",
    "out_of_memory",
    "jvm_option",
    "java_version",
    "missing_dependency",
    "driver_issue",
    "version_mismatch",
    "unknown",
];
const MAX_EVENTS_PER_SESSION: usize = 20;
const SAME_EVENT_COOLDOWN: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryPayload {
    pub schema_version: u8,
    pub event: &'static str,
    pub category: &'static str,
    pub app_version: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
}

pub fn build_payload(event: &str, category: &str) -> Option<TelemetryPayload> {
    let event = EVENTS.iter().copied().find(|value| *value == event)?;
    let category = CATEGORIES
        .iter()
        .copied()
        .find(|value| *value == category)
        .unwrap_or("unknown");
    Some(TelemetryPayload {
        schema_version: 1,
        event,
        category,
        app_version: env!("CARGO_PKG_VERSION"),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
    })
}

pub fn consent_from_settings(settings: &Value) -> bool {
    settings
        .get("telemetryOptIn")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

#[derive(Default)]
struct RateLimiter {
    sent: usize,
    last_by_kind: HashMap<(&'static str, &'static str), Instant>,
}

impl RateLimiter {
    fn claim(&mut self, event: &'static str, category: &'static str, now: Instant) -> bool {
        if self.sent >= MAX_EVENTS_PER_SESSION {
            return false;
        }
        if let Some(last) = self.last_by_kind.get(&(event, category)) {
            if now.duration_since(*last) < SAME_EVENT_COOLDOWN {
                return false;
            }
        }
        self.sent += 1;
        self.last_by_kind.insert((event, category), now);
        true
    }
}

static RATE_LIMITER: LazyLock<Mutex<RateLimiter>> =
    LazyLock::new(|| Mutex::new(RateLimiter::default()));

pub async fn telemetry_report_core(event: &str, category: &str) -> bool {
    let Some(payload) = build_payload(event, category) else {
        return false;
    };
    let Ok(settings) = super::settings::settings_get().await else {
        return false;
    };
    if !consent_from_settings(&settings) {
        return false;
    }
    let claimed = RATE_LIMITER
        .lock()
        .map(|mut limiter| limiter.claim(payload.event, payload.category, Instant::now()))
        .unwrap_or(false);
    if !claimed {
        return false;
    }
    let url = format!("{}/api/telemetry/events", super::lux_account::portal_base());
    match crate::state::shared_no_redirect_http()
        .post(url)
        .timeout(Duration::from_secs(5))
        .json(&payload)
        .send()
        .await
    {
        Ok(response) => response.status().is_success(),
        Err(_) => false,
    }
}

#[tauri::command]
pub async fn telemetry_report(event: String, category: String) -> bool {
    telemetry_report_core(&event, &category).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_contains_only_allowlisted_fields() {
        let payload = build_payload("game_crashed", "mod_conflict").unwrap();
        let value = serde_json::to_value(&payload).unwrap();
        let object = value.as_object().unwrap();
        assert_eq!(object.len(), 6);
        assert_eq!(value["schemaVersion"], 1);
        assert_eq!(value["event"], "game_crashed");
        assert_eq!(value["category"], "mod_conflict");
        for forbidden in [
            "accountId",
            "username",
            "path",
            "log",
            "token",
            "ip",
            "installId",
            "message",
        ] {
            assert!(!object.contains_key(forbidden), "{forbidden}");
        }
    }

    #[test]
    fn free_text_never_reaches_the_payload() {
        let payload = build_payload("launch_failed", "/home/someone/token=secret").unwrap();
        assert_eq!(payload.category, "unknown");
        assert!(build_payload("arbitrary_event", "unknown").is_none());
    }

    #[test]
    fn consent_defaults_to_off() {
        assert!(!consent_from_settings(&serde_json::json!({})));
        assert!(!consent_from_settings(&Value::Null));
        assert!(!consent_from_settings(
            &serde_json::json!({"telemetryOptIn": "yes"})
        ));
        assert!(!consent_from_settings(
            &serde_json::json!({"telemetryOptIn": false})
        ));
        assert!(consent_from_settings(
            &serde_json::json!({"telemetryOptIn": true})
        ));
    }

    #[test]
    fn rate_limiter_dedupes_and_caps_the_session() {
        let start = Instant::now();
        let mut limiter = RateLimiter::default();
        assert!(limiter.claim("launch_failed", "unknown", start));
        assert!(!limiter.claim("launch_failed", "unknown", start + Duration::from_secs(60)));
        assert!(limiter.claim("launch_failed", "unknown", start + SAME_EVENT_COOLDOWN));
        let mut capped = RateLimiter::default();
        for index in 0..MAX_EVENTS_PER_SESSION {
            let category = CATEGORIES[index % CATEGORIES.len()];
            let at = start + SAME_EVENT_COOLDOWN * (index as u32 + 1);
            assert!(capped.claim("game_crashed", category, at));
        }
        assert!(!capped.claim("game_crashed", "unknown", start + SAME_EVENT_COOLDOWN * 99));
    }
}
