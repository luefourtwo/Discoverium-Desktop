//! Source-specific settings (upstream Settings › Source-specific), with
//! upstream's keys: `github-creds`, `GHReqPrefix`, `gitlab-creds` and
//! `forgejo-creds`.
//!
//! Tokens live in the OS credential store (see [`SecretStore`]); this module
//! holds them in memory for requests and never serializes them. What the
//! front end sees is [`SourceConfigView`]: only whether each token is set.

use std::sync::{Arc, RwLock};
use std::time::Duration;

use anyhow::{anyhow, bail, Context};
use serde::{Deserialize, Serialize};

pub const GITHUB_TOKEN: &str = "github-creds";
pub const GITHUB_PROXY: &str = "GHReqPrefix";
pub const GITLAB_TOKEN: &str = "gitlab-creds";
pub const FORGEJO_TOKEN: &str = "forgejo-creds";

/// The secret keys, in the order Settings shows them.
pub const TOKEN_KEYS: [&str; 3] = [GITHUB_TOKEN, GITLAB_TOKEN, FORGEJO_TOKEN];

/// Where tokens are kept (Windows Credential Manager on Windows; from
/// `discoverium-platform`).
pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> anyhow::Result<Option<String>>;
    fn set(&self, key: &str, value: &str) -> anyhow::Result<()>;
    fn delete(&self, key: &str) -> anyhow::Result<()>;
}

pub type Secrets = Arc<dyn SecretStore>;

#[derive(Clone, Default)]
pub struct SourceConfig {
    pub github_token: Option<String>,
    /// GitHub request proxy host (and optional path), e.g. "gh-proxy.com".
    pub gh_req_prefix: Option<String>,
    pub gitlab_token: Option<String>,
    /// Used for codeberg.org only (upstream scopes the saved token to the
    /// default host; other Forgejo hosts never see it).
    pub forgejo_token: Option<String>,
}

impl std::fmt::Debug for SourceConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print a token.
        f.debug_struct("SourceConfig")
            .field("github_token", &self.github_token.is_some())
            .field("gh_req_prefix", &self.gh_req_prefix)
            .field("gitlab_token", &self.gitlab_token.is_some())
            .field("forgejo_token", &self.forgejo_token.is_some())
            .finish()
    }
}

/// What the front end may see.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SourceConfigView {
    pub github_token_set: bool,
    pub gh_req_prefix: String,
    pub gitlab_token_set: bool,
    pub forgejo_token_set: bool,
    /// Why tokens can't be read or saved, if so.
    pub secrets_error: Option<String>,
}

impl SourceConfig {
    pub fn view(&self) -> SourceConfigView {
        SourceConfigView {
            github_token_set: self.github_token.is_some(),
            gh_req_prefix: self.gh_req_prefix.clone().unwrap_or_default(),
            gitlab_token_set: self.gitlab_token.is_some(),
            forgejo_token_set: self.forgejo_token.is_some(),
            secrets_error: None,
        }
    }

    pub fn token_mut(&mut self, key: &str) -> Option<&mut Option<String>> {
        match key {
            GITHUB_TOKEN => Some(&mut self.github_token),
            GITLAB_TOKEN => Some(&mut self.gitlab_token),
            FORGEJO_TOKEN => Some(&mut self.forgejo_token),
            _ => None,
        }
    }

    /// The GitHub token to send, if any. As upstream: none while a request
    /// proxy is set (the proxy would see it), and an old "user:token" input
    /// sends only the token.
    pub fn github_token_for_api(&self) -> Option<&str> {
        if self.gh_req_prefix.as_deref().is_some_and(|p| !p.is_empty()) {
            return None;
        }
        let t = self.github_token.as_deref()?.trim();
        let t = match t.find(':') {
            Some(i) if i > 0 => &t[i + 1..],
            _ => t,
        };
        (!t.is_empty()).then_some(t)
    }
}

static CONFIG: RwLock<Option<SourceConfig>> = RwLock::new(None);

/// The settings requests use now.
pub fn current() -> SourceConfig {
    CONFIG.read().unwrap().clone().unwrap_or_default()
}

pub fn set(config: SourceConfig) {
    *CONFIG.write().unwrap() = Some(config);
}

/// Checks a request proxy as upstream does: a host (and optional path)
/// without a scheme.
pub fn validate_proxy(value: &str) -> anyhow::Result<String> {
    let v = value.trim().trim_end_matches('/');
    if v.is_empty() {
        return Ok(String::new());
    }
    if v.contains("://") || v.chars().any(char::is_whitespace) {
        bail!("Enter only the proxy's host, without https:// (for example gh-proxy.com)");
    }
    let u = url::Url::parse(&format!("https://{v}/api.github.com")).map_err(|_| anyhow!("Not a valid host"))?;
    if u.host_str().is_none_or(|h| !h.contains('.') && h != "localhost") {
        bail!("Not a valid host");
    }
    Ok(v.to_string())
}

/// Spacing between GitHub searches: 30 a minute with a token, 10 without.
pub fn github_search_spacing() -> Duration {
    if cfg!(test) {
        return Duration::from_millis(30);
    }
    if current().github_token_for_api().is_some() {
        Duration::from_millis(2100)
    } else {
        Duration::from_millis(6500)
    }
}

const GITHUB_API: &str = "https://api.github.com";

/// Only set by tests (see [`set_test_api`]).
static TEST_API: RwLock<Option<String>> = RwLock::new(None);

/// Held by tests that depend on [`TEST_API`] (set or unset).
#[cfg(test)]
pub(crate) static TEST_API_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Sends GitHub API calls to `base` (e.g. `http://127.0.0.1:1234`) instead;
/// for tests only.
#[cfg(test)]
pub(crate) fn set_test_api(base: Option<String>) {
    *TEST_API.write().unwrap() = base;
}

/// Whether a 401/403 says the token is the problem (upstream's
/// `_isAuthRejection`): then the request is retried without it, so a token
/// not authorized for a repo doesn't block updates of public repos.
fn is_auth_rejection(status: u16, body: &str) -> bool {
    if status != 401 && status != 403 {
        return false;
    }
    let message = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(str::to_lowercase))
        .unwrap_or_default();
    message.contains("access token") || message.contains("bad credentials")
}

/// The URL actually requested: through the proxy when one is set
/// (`https://{prefix}/api.github.com/...`, as upstream).
pub fn github_request_url(api_url: &str, cfg: &SourceConfig) -> String {
    if let Some(base) = TEST_API.read().unwrap().as_deref() {
        // Tests point GitHub calls at a local server.
        return api_url.replacen(GITHUB_API, base, 1);
    }
    match cfg.gh_req_prefix.as_deref().filter(|p| !p.is_empty()) {
        Some(p) => format!("https://{p}/{}", api_url.strip_prefix("https://").unwrap_or(api_url)),
        None => api_url.to_string(),
    }
}

/// A finished API response.
pub struct GhResponse {
    pub status: u16,
    pub body: String,
    /// `x-ratelimit-remaining`, when the host sent it.
    pub remaining: Option<u64>,
    /// "GitHub", "GitLab", "Codeberg" (for messages).
    pub source: &'static str,
    /// How long the host asks us to wait (`Retry-After`, or until
    /// `X-RateLimit-Reset`), when it said.
    pub retry_after: Option<Duration>,
    /// Whether a token was configured for this host (for messages).
    pub had_token: bool,
}

impl GhResponse {
    /// The body as JSON, or a readable error (rate limit, missing repo).
    pub fn json<T: serde::de::DeserializeOwned>(&self, what: &str) -> anyhow::Result<T> {
        self.check(what)?;
        serde_json::from_str(&self.body).with_context(|| format!("{what}: unexpected reply from {}", self.source))
    }

    pub fn check(&self, what: &str) -> anyhow::Result<()> {
        let src = self.source;
        match self.status {
            200..=299 => Ok(()),
            403 | 429 if self.remaining == Some(0) || self.status == 429 || self.body.contains("rate limit") => {
                if self.had_token || src != "GitHub" {
                    bail!("{what}: {src} rate limit reached; try again later")
                } else {
                    bail!("{what}: GitHub rate limit reached (60 requests an hour without a token; add one in Settings › Source-specific)")
                }
            }
            401 | 403 if !self.had_token => bail!("{what}: {src} wants a token for this (add one in Settings › Source-specific)"),
            404 => bail!("{what}: not found on {src}"),
            s => bail!("{what}: {src} returned HTTP {s}"),
        }
    }
}

/// The wait a host asked for: `Retry-After` seconds, else until the
/// `X-RateLimit-Reset` time (unix seconds), capped at an hour.
pub fn retry_after(retry_after_secs: Option<i64>, reset_unix: Option<i64>) -> Option<Duration> {
    let secs = retry_after_secs.or_else(|| reset_unix.map(|r| r - chrono::Utc::now().timestamp() + 1))?;
    Some(Duration::from_secs(secs.clamp(1, 3600) as u64))
}

/// How a token is sent to a host.
#[derive(Clone, Copy)]
pub enum Auth {
    /// `Authorization: token …` (Forgejo, Gitea).
    TokenHeader,
    /// `Authorization: Bearer …` (GitLab accepts a personal access token
    /// this way). Upstream puts it in the query, which would leave it in
    /// URLs and logs; a custom PRIVATE-TOKEN header would follow a redirect
    /// to another host, while reqwest drops Authorization there.
    Bearer,
}

/// GETs an API URL on `host`, adding `token` only when the URL's host is
/// exactly `host`. Like [`github_get`], a request the host rejects because
/// of the token is retried without it.
/// The header a token goes in. Always Authorization, which reqwest drops
/// when a redirect leaves the host.
fn auth_header(auth: Auth, token: &str) -> (&'static str, String) {
    match auth {
        Auth::TokenHeader => ("Authorization", format!("token {token}")),
        Auth::Bearer => ("Authorization", format!("Bearer {token}")),
    }
}

pub async fn api_get(
    client: &reqwest::Client,
    url: &str,
    host: &str,
    token: Option<&str>,
    auth: Auth,
    source: &'static str,
) -> anyhow::Result<GhResponse> {
    let parsed = url::Url::parse(url)?;
    if parsed.scheme() != "https" || parsed.host_str() != Some(host) {
        bail!("not a {source} API URL");
    }
    let token = token.map(str::trim).filter(|t| !t.is_empty());
    let send = |with_token: bool| {
        let mut req = client.get(url).header("Accept", "application/json").timeout(Duration::from_secs(20));
        if let (true, Some(t)) = (with_token, token) {
            let (name, value) = auth_header(auth, t);
            req = req.header(name, value);
        }
        async move {
            let res = req.send().await.with_context(|| format!("{source} request failed"))?;
            let status = res.status().as_u16();
            let header = |name: &str| res.headers().get(name).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<i64>().ok());
            let (res_headers_retry, res_headers_reset) = (header("retry-after"), header("x-ratelimit-reset"));
            let remaining = ["x-ratelimit-remaining", "ratelimit-remaining"]
                .iter()
                .find_map(|h| res.headers().get(*h).and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()));
            let body = res.text().await.unwrap_or_default();
            let retry_after = retry_after(res_headers_retry, res_headers_reset);
            anyhow::Ok(GhResponse { status, body, remaining, retry_after, source, had_token: token.is_some() })
        }
    };
    let res = send(true).await?;
    if token.is_some() && matches!(res.status, 401 | 403) && !res.body.to_lowercase().contains("rate limit") {
        let retry = send(false).await?;
        if retry.status < 400 {
            return Ok(retry);
        }
    }
    Ok(res)
}

/// GETs a GitHub API URL (`https://api.github.com/...`). The token is sent
/// only to api.github.com itself, never through a proxy; reqwest drops the
/// Authorization header if a redirect leaves the host.
pub async fn github_get(client: &reqwest::Client, api_url: &str) -> anyhow::Result<GhResponse> {
    if !api_url.starts_with(&format!("{GITHUB_API}/")) {
        bail!("not a GitHub API URL");
    }
    let cfg = current();
    let url = github_request_url(api_url, &cfg);
    let token = cfg.github_token_for_api();
    let send = |with_token: bool| {
        let mut req = client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .timeout(Duration::from_secs(20));
        if let (true, Some(t)) = (with_token, token) {
            req = req.header("Authorization", format!("Token {t}"));
        }
        async move {
            let res = req.send().await.context("GitHub request failed")?;
            let status = res.status().as_u16();
            let header = |name: &str| res.headers().get(name).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<i64>().ok());
            let (res_headers_retry, res_headers_reset) = (header("retry-after"), header("x-ratelimit-reset"));
            let remaining = res
                .headers()
                .get("x-ratelimit-remaining")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok());
            let body = res.text().await.unwrap_or_default();
            let retry_after = retry_after(res_headers_retry, res_headers_reset);
            anyhow::Ok(GhResponse { status, body, remaining, retry_after, source: "GitHub", had_token: with_token && token.is_some() })
        }
    };
    let res = send(true).await?;
    if token.is_some() && is_auth_rejection(res.status, &res.body) {
        return send(false).await;
    }
    Ok(res)
}

/// What "Test" shows for a GitHub token.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimit {
    pub authenticated: bool,
    pub core_remaining: u64,
    pub core_limit: u64,
    pub search_remaining: u64,
    pub search_limit: u64,
    /// When the hourly allowance refills (unix seconds).
    pub core_reset: i64,
}

/// Asks GitHub for the remaining allowance with `token` (or none), straight
/// to api.github.com (no proxy, so the token goes nowhere else).
pub async fn github_rate_limit(client: &reqwest::Client, token: Option<&str>) -> anyhow::Result<RateLimit> {
    #[derive(Deserialize)]
    struct Bucket {
        limit: u64,
        remaining: u64,
        reset: i64,
    }
    #[derive(Deserialize)]
    struct Resources {
        core: Bucket,
        search: Bucket,
    }
    #[derive(Deserialize)]
    struct Reply {
        resources: Resources,
    }
    let mut req = client
        .get(format!("{GITHUB_API}/rate_limit"))
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(15));
    if let Some(t) = token {
        req = req.header("Authorization", format!("Token {}", t.trim()));
    }
    let res = req.send().await.context("Couldn't reach GitHub")?;
    match res.status().as_u16() {
        200 => {}
        401 => bail!("GitHub rejected this token (bad credentials or expired)"),
        s => bail!("GitHub returned HTTP {s}"),
    }
    let r: Reply = res.json().await.context("unexpected reply from GitHub")?;
    Ok(RateLimit {
        authenticated: token.is_some(),
        core_remaining: r.resources.core.remaining,
        core_limit: r.resources.core.limit,
        search_remaining: r.resources.search.remaining,
        search_limit: r.resources.search.limit,
        core_reset: r.resources.core.reset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(token: Option<&str>, prefix: Option<&str>) -> SourceConfig {
        SourceConfig {
            github_token: token.map(String::from),
            gh_req_prefix: prefix.map(String::from),
            ..Default::default()
        }
    }

    #[test]
    fn a_proxy_never_gets_the_token() {
        let _api = TEST_API_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(cfg(Some("ghp_x"), None).github_token_for_api(), Some("ghp_x"));
        assert_eq!(cfg(Some("ghp_x"), Some("gh-proxy.com")).github_token_for_api(), None);
        assert_eq!(cfg(Some("me:ghp_x"), None).github_token_for_api(), Some("ghp_x"), "old user:token input");
        assert_eq!(cfg(Some("  "), None).github_token_for_api(), None);
        let c = cfg(Some("ghp_x"), Some("gh-proxy.com"));
        assert_eq!(
            github_request_url("https://api.github.com/repos/a/b/releases", &c),
            "https://gh-proxy.com/api.github.com/repos/a/b/releases"
        );
        assert_eq!(github_request_url("https://api.github.com/x", &cfg(None, None)), "https://api.github.com/x");
        assert!(!format!("{c:?}").contains("ghp_x"), "Debug never prints a token");
        assert!(!serde_json::to_string(&c.view()).unwrap().contains("ghp_x"));
    }

    #[test]
    fn proxy_values_as_upstream_accepts_them() {
        assert_eq!(validate_proxy("gh-proxy.com").unwrap(), "gh-proxy.com");
        assert_eq!(validate_proxy(" mirror.example.org/gh/ ").unwrap(), "mirror.example.org/gh");
        assert_eq!(validate_proxy("").unwrap(), "");
        assert!(validate_proxy("https://gh-proxy.com").is_err());
        assert!(validate_proxy("not a host").is_err());
    }

    #[test]
    fn auth_rejections_are_retried_without_the_token() {
        assert!(is_auth_rejection(403, r#"{"message":"Resource not accessible by personal access token"}"#));
        assert!(is_auth_rejection(401, r#"{"message":"Bad credentials"}"#));
        assert!(!is_auth_rejection(403, r#"{"message":"API rate limit exceeded"}"#));
        assert!(!is_auth_rejection(404, r#"{"message":"Bad credentials"}"#));
    }

    /// The Authorization header must not follow a redirect to another host
    /// (e.g. an asset host). Guards the reqwest behaviour `github_get` relies on.
    #[tokio::test]
    async fn authorization_is_dropped_on_cross_host_redirects() {
        // GitHub/Codeberg style and GitLab style.
        for auth in [Auth::TokenHeader, Auth::Bearer] {
            token_dropped_on_redirect(auth).await;
        }
    }

    async fn token_dropped_on_redirect(auth: Auth) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let other = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let other_port = other.local_addr().unwrap().port();
        let first = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let first_port = first.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = first.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf).await;
            let reply = format!("HTTP/1.1 302 Found\r\nLocation: http://localhost:{other_port}/asset\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            s.write_all(reply.as_bytes()).await.unwrap();
        });
        let seen = tokio::spawn(async move {
            let (mut s, _) = other.accept().await.unwrap();
            let mut buf = vec![0u8; 8192];
            let n = s.read(&mut buf).await.unwrap();
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok").await.unwrap();
            String::from_utf8_lossy(&buf[..n]).to_lowercase()
        });
        let client = reqwest::Client::new();
        let (name, value) = auth_header(auth, "secret");
        let res = client
            .get(format!("http://127.0.0.1:{first_port}/repo"))
            .header(name, value)
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 200);
        let request = seen.await.unwrap();
        assert!(!request.contains("authorization"), "token followed the redirect: {request}");
        assert!(!request.contains("secret"), "token followed the redirect: {request}");
    }
}
