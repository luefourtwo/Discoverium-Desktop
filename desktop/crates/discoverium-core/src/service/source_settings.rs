//! Settings › Source-specific: tokens (kept in the OS credential store) and
//! the GitHub request proxy (kept in apps.json, under upstream's key).

use std::collections::BTreeMap;

use anyhow::{anyhow, bail};

use super::Backend;
use crate::sources::config::{self, RateLimit, Secrets, SourceConfig, GITHUB_PROXY, TOKEN_KEYS};

/// The non-secret part of the config, from the saved settings.
pub(super) fn proxy_config(saved: &BTreeMap<String, serde_json::Value>) -> SourceConfig {
    SourceConfig {
        gh_req_prefix: saved
            .get(GITHUB_PROXY)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from),
        ..Default::default()
    }
}

impl Backend {
    /// Sets where tokens are kept and loads them.
    pub fn set_secret_store(&self, secrets: Secrets) {
        let mut cfg = config::current();
        let mut error = None;
        for key in TOKEN_KEYS {
            match secrets.get(key) {
                Ok(v) => *cfg.token_mut(key).unwrap() = v.filter(|t| !t.trim().is_empty()),
                Err(e) => error = Some(format!("Couldn't read saved tokens: {e}")),
            }
        }
        *self.secrets.lock().unwrap() = Some(secrets);
        self.apply_config(cfg, error);
    }

    fn apply_config(&self, cfg: SourceConfig, error: Option<String>) {
        let mut view = cfg.view();
        view.secrets_error = error;
        config::set(cfg);
        self.state.lock().unwrap().sources = view;
        self.notify();
    }

    /// Saves a token (`github-creds`, `gitlab-creds` or `forgejo-creds`) in
    /// the credential store, or removes it when `value` is empty.
    pub fn set_source_token(&self, key: &str, value: Option<&str>) -> anyhow::Result<()> {
        if !TOKEN_KEYS.contains(&key) {
            bail!("unknown token {key}");
        }
        let secrets = self.secrets.lock().unwrap().clone().ok_or_else(|| anyhow!("Tokens can't be saved on this system"))?;
        let value = value.map(str::trim).filter(|v| !v.is_empty());
        if value.is_some_and(|v| v.chars().any(|c| c.is_whitespace() || c.is_control())) {
            bail!("A token has no spaces in it; check what was pasted");
        }
        match value {
            Some(v) => secrets.set(key, v)?,
            None => secrets.delete(key)?,
        }
        let mut cfg = config::current();
        *cfg.token_mut(key).unwrap() = value.map(String::from);
        self.apply_config(cfg, None);
        Ok(())
    }

    /// Sets the GitHub request proxy (`GHReqPrefix`); empty turns it off.
    /// While it is set, the GitHub token isn't sent (the proxy would see it).
    pub fn set_github_proxy(&self, value: &str) -> anyhow::Result<()> {
        let v = config::validate_proxy(value)?;
        {
            let mut s = self.state.lock().unwrap();
            if v.is_empty() {
                s.source_settings.remove(GITHUB_PROXY);
            } else {
                s.source_settings.insert(GITHUB_PROXY.into(), v.clone().into());
            }
        }
        self.persist();
        let mut cfg = config::current();
        cfg.gh_req_prefix = (!v.is_empty()).then_some(v);
        let error = self.state.lock().unwrap().sources.secrets_error.clone();
        self.apply_config(cfg, error);
        Ok(())
    }

    /// GitHub's remaining allowance with `token`, or with the saved token
    /// when `token` is `None`; straight to api.github.com. Runs on the
    /// backend's runtime, so it can be awaited from any other.
    pub fn test_github_token(&self, token: Option<String>) -> impl std::future::Future<Output = anyhow::Result<RateLimit>> {
        let token = token
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .or_else(|| config::current().github_token);
        let client = self.client.clone();
        let job = self.rt.spawn(async move { config::github_rate_limit(&client, token.as_deref()).await });
        async move { job.await? }
    }

    /// [`Self::test_github_token`] for front ends without an async runtime:
    /// `done` runs on the backend's runtime with the answer.
    pub fn test_github_token_then(&self, token: Option<String>, done: impl FnOnce(anyhow::Result<RateLimit>) + Send + 'static) {
        let job = self.test_github_token(token);
        self.rt.spawn(async move { done(job.await) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::config::{SecretStore, GITHUB_TOKEN};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Memory(Mutex<BTreeMap<String, String>>);
    impl SecretStore for Memory {
        fn get(&self, key: &str) -> anyhow::Result<Option<String>> {
            Ok(self.0.lock().unwrap().get(key).cloned())
        }
        fn set(&self, key: &str, value: &str) -> anyhow::Result<()> {
            self.0.lock().unwrap().insert(key.into(), value.into());
            Ok(())
        }
        fn delete(&self, key: &str) -> anyhow::Result<()> {
            self.0.lock().unwrap().remove(key);
            Ok(())
        }
    }

    #[test]
    fn tokens_stay_out_of_the_file_and_the_snapshot() {
        let dir = std::env::temp_dir().join(format!("discoverium-tokens-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("apps.json");
        let b = Backend::new(path.clone());
        b.set_auto_check(false);
        let mem = Arc::new(Memory::default());
        b.set_secret_store(mem.clone());
        b.set_source_token(GITHUB_TOKEN, Some(" ghp_secretvalue ")).unwrap();
        assert_eq!(mem.get(GITHUB_TOKEN).unwrap().as_deref(), Some("ghp_secretvalue"));
        let snap = b.snapshot();
        assert!(snap.sources.github_token_set && !snap.sources.gitlab_token_set);
        b.set_github_proxy("gh-proxy.com").unwrap();
        assert!(b.set_github_proxy("https://bad").is_err());
        let file = std::fs::read_to_string(&path).unwrap();
        assert!(file.contains("\"GHReqPrefix\": \"gh-proxy.com\""));
        assert!(!file.contains("ghp_secretvalue"), "token written to apps.json");
        assert!(!format!("{:?}", b.snapshot()).contains("ghp_secretvalue"), "token in the snapshot");
        assert!(b.set_source_token(GITHUB_TOKEN, Some("two words")).is_err());
        b.set_source_token(GITHUB_TOKEN, None).unwrap();
        assert!(mem.get(GITHUB_TOKEN).unwrap().is_none() && !b.snapshot().sources.github_token_set);
        b.set_github_proxy("").unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("GHReqPrefix"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
