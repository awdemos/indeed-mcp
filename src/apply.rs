use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::time::Duration;
use tracing::{info, warn};

const WEBBRIDGE_URL: &str = "http://127.0.0.1:10086/command";

pub struct WebBridgeClient {
    client: reqwest::Client,
    session: String,
}

impl WebBridgeClient {
    pub fn new(session: &str) -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(60))
                .build()
                .expect("Failed to create HTTP client"),
            session: session.to_string(),
        }
    }

    async fn command(&self, action: &str, args: Value) -> Result<Value> {
        let payload = json!({
            "action": action,
            "args": args,
            "session": self.session,
        });

        let resp = self
            .client
            .post(WEBBRIDGE_URL)
            .json(&payload)
            .send()
            .await
            .context("Failed to send WebBridge command")?;

        let status = resp.status();
        let body: Value = resp
            .json()
            .await
            .context("Failed to parse WebBridge response")?;

        if !status.is_success() {
            anyhow::bail!("WebBridge HTTP {}: {:?}", status, body);
        }

        if !body.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            let msg = body
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .unwrap_or("WebBridge command failed");
            anyhow::bail!("{}", msg);
        }

        Ok(body.get("data").cloned().unwrap_or(Value::Null))
    }

    pub async fn ensure_daemon(&self) -> Result<()> {
        match self.command("list_tabs", json!({})).await {
            Ok(_) => return Ok(()),
            Err(e) => warn!("WebBridge not responding: {}, starting daemon...", e),
        }

        let home = dirs::home_dir().context("Could not determine home directory")?;
        let daemon = home.join(".kimi-webbridge").join("bin").join("kimi-webbridge");
        if !daemon.exists() {
            anyhow::bail!("Kimi WebBridge binary not found at {:?}", daemon);
        }

        let pid_file = home.join(".kimi-webbridge").join("daemon.pid");
        let _ = tokio::fs::remove_file(pid_file).await;

        tokio::process::Command::new(&daemon)
            .arg("start")
            .spawn()
            .context("Failed to start WebBridge daemon")?;

        for _ in 0..10 {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if self.command("list_tabs", json!({})).await.is_ok() {
                info!("WebBridge daemon is up");
                return Ok(());
            }
        }

        anyhow::bail!("Failed to start Kimi WebBridge daemon")
    }

    pub async fn navigate(&self, url: &str) -> Result<()> {
        self.command(
            "navigate",
            json!({
                "url": url,
                "newTab": true,
                "group_title": "Indeed MCP Apply"
            }),
        )
        .await?;
        tokio::time::sleep(Duration::from_secs(4)).await;
        Ok(())
    }

    pub async fn evaluate(&self, code: &str) -> Result<Value> {
        let data = self.command("evaluate", json!({"code": code})).await?;
        let raw = data.get("value").and_then(|v| v.as_str()).unwrap_or("null");
        serde_json::from_str(raw).context("Failed to parse evaluate result")
    }

    pub async fn apply_to_job(&self, job_url: &str) -> Result<Value> {
        self.navigate(job_url).await?;

        let state: Value = self
            .evaluate(
                r#"
(() => {
  const text = document.body.innerText || '';
  const hasEasyApply = /Easily apply|Easy Apply|Apply instantly|Apply with Indeed|Apply now/i.test(text);
  const hasCompanySite = /Apply on company site/i.test(text);
  const applyBtn = [...document.querySelectorAll('button, a')].find(el => /Apply now|Apply with Indeed|Easy Apply/i.test(el.innerText));
  const companySiteBtn = [...document.querySelectorAll('button, a')].find(el => /Apply on company site/i.test(el.innerText));
  return {
    hasEasyApply,
    hasCompanySite,
    applyText: applyBtn?.innerText?.trim() || '',
    companySiteText: companySiteBtn?.innerText?.trim() || '',
    url: location.href
  };
})()
"#,
            )
            .await?;

        info!("Job page state: {}", serde_json::to_string(&state)?);

        if state.get("hasEasyApply").and_then(|v| v.as_bool()).unwrap_or(false) {
            self.click_apply_button().await?;
            return Ok(json!({"method": "indeed", "state": state, "submitted": true }));
        }

        if state.get("hasCompanySite").and_then(|v| v.as_bool()).unwrap_or(false) {
            self.click_company_site_button().await?;
            return Ok(json!({"method": "company_site", "state": state, "submitted": false, "note": "Company site opened in a new tab for manual review" }));
        }

        Ok(json!({"method": "none", "state": state, "submitted": false, "note": "No recognized apply button" }))
    }

    async fn click_apply_button(&self) -> Result<()> {
        self.evaluate(
            r#"
(() => {
  const buttons = Array.from(document.querySelectorAll('button, a'));
  const btn = buttons.find(b => /Easy Apply|Apply with Indeed|Apply now/i.test(b.innerText));
  if (btn) { btn.click(); return 'clicked'; }
  return 'not-found';
})()
"#,
        )
        .await?;
        tokio::time::sleep(Duration::from_secs(3)).await;
        Ok(())
    }

    async fn click_company_site_button(&self) -> Result<()> {
        self.evaluate(
            r#"
(() => {
  const buttons = Array.from(document.querySelectorAll('button, a'));
  const btn = buttons.find(b => /Apply on company site/i.test(b.innerText));
  if (btn) { btn.click(); return 'clicked'; }
  return 'not-found';
})()
"#,
        )
        .await?;
        tokio::time::sleep(Duration::from_secs(5)).await;
        Ok(())
    }
}
