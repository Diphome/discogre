//! Notifications de fin de rip : bureau (notify-send) et webhook (POST JSON).

use discogre_config::NotificationsConfig;
use std::path::Path;

/// Envoie une notification sur le bureau via `notify-send` (Linux/Freedesktop).
/// Ne fait rien si `notify-send` est absent ou si `desktop` est désactivé.
pub fn notify_desktop(config: &NotificationsConfig, summary: &str, output: &Path) {
    if !config.desktop {
        return;
    }
    let Some(notify_send) = discogre_process::which("notify-send") else {
        tracing::debug!("notify-send absent — notification bureau ignorée");
        return;
    };
    let body = format!("{summary}\n{}", output.display());
    let _ = std::process::Command::new(notify_send)
        .args(["discogre", summary, &body])
        .spawn()
        .map(|mut c| c.wait());
}

/// POST un JSON vers `webhook_url`. Ne fait rien si l'URL est vide.
pub fn notify_webhook(config: &NotificationsConfig, summary: &str, output: &Path, success: bool) {
    if config.webhook_url.is_empty() {
        return;
    }
    let payload = serde_json::json!({
        "event": if success { "rip_finished" } else { "rip_failed" },
        "summary": summary,
        "output": output.display().to_string(),
        "success": success,
    });
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build();
    let Ok(client) = client else { return };
    let url = config.webhook_url.clone();
    let resp = client.post(&url).json(&payload).send();
    match resp {
        Ok(r) if r.status().is_success() => {
            tracing::debug!("webhook notifié : {url}");
        }
        Ok(r) => {
            tracing::warn!("webhook {url} a répondu {}", r.status());
        }
        Err(e) => {
            tracing::warn!("webhook {url} injoignable : {e}");
        }
    }
}

/// Envoie les notifications configurées (bureau + webhook) après un rip.
pub fn notify_rip_finished(
    config: &NotificationsConfig,
    summary: &str,
    output: &Path,
    success: bool,
) {
    notify_desktop(config, summary, output);
    notify_webhook(config, summary, output, success);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_disabled_is_noop() {
        let cfg = NotificationsConfig {
            desktop: false,
            webhook_url: String::new(),
        };
        // Ne doit pas paniquer.
        notify_desktop(&cfg, "test", Path::new("/tmp/x"));
    }

    #[test]
    fn webhook_empty_url_is_noop() {
        let cfg = NotificationsConfig {
            desktop: false,
            webhook_url: String::new(),
        };
        notify_webhook(&cfg, "test", Path::new("/tmp/x"), true);
    }
}
