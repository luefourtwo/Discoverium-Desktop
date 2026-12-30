//! Jenkins jobs (port of upstream `jenkins.dart`): the last successful
//! build's artifacts. Never chosen by itself; pick it under Override source
//! with a `https://<server>/job/<name>` URL.

use anyhow::{anyhow, bail, Context};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use url::Url;

use super::{web, CommonSettings, Source};
use crate::model::{AppNames, Asset, Release};

#[derive(Debug, Clone, Default)]
pub struct Jenkins;

#[derive(Debug, Deserialize)]
struct Build {
    number: Option<u64>,
    timestamp: Option<i64>,
    #[serde(default)]
    artifacts: Vec<Artifact>,
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Artifact {
    file_name: Option<String>,
    relative_path: Option<String>,
}

impl Jenkins {
    /// `<scheme>://<host>/job/<name>`.
    fn job(url: &Url) -> anyhow::Result<String> {
        let re = regex::Regex::new(r"(?i)^https?://[^/]+/job/[^/]+").unwrap();
        re.find(url.as_str()).map(|m| m.as_str().to_string()).ok_or_else(|| anyhow!("not a Jenkins job URL (…/job/<name>): {url}"))
    }

    /// The release in a `lastSuccessfulBuild/api/json` reply.
    pub(crate) fn release_from(job: &str, body: &str) -> anyhow::Result<Release> {
        let b: Build = serde_json::from_str(body).context("Jenkins: unexpected reply")?;
        let version = b.number.ok_or_else(|| anyhow!("Jenkins reports no build number"))?.to_string();
        let assets = b
            .artifacts
            .into_iter()
            .filter_map(|a| {
                let path = a.relative_path.filter(|p| !p.is_empty())?;
                let name = a.file_name.unwrap_or_else(|| path.rsplit('/').next().unwrap_or(&path).to_string());
                web::is_download_file(&name).then(|| Asset { url: format!("{job}/lastSuccessfulBuild/artifact/{path}"), name, size: None, digest: None })
            })
            .collect();
        Ok(Release {
            title: Some(format!("Build {version}")),
            version,
            assets,
            date: b.timestamp.and_then(DateTime::<Utc>::from_timestamp_millis),
            changelog: None,
            url: b.url.or_else(|| Some(job.to_string())),
            prerelease: false,
            newer_filtered_out: 0,
        })
    }
}

#[async_trait]
impl Source for Jenkins {
    fn name(&self) -> &'static str {
        "Jenkins"
    }
    fn hosts(&self) -> &'static [&'static str] {
        &[]
    }
    fn never_auto_select(&self) -> bool {
        true
    }
    fn standardize_url(&self, url: &Url) -> anyhow::Result<Url> {
        Ok(Url::parse(&Self::job(url)?)?)
    }
    fn names(&self, standard_url: &Url) -> AppNames {
        AppNames {
            author: standard_url.host_str().unwrap_or("").to_string(),
            name: standard_url.path_segments().and_then(|mut s| s.next_back()).map(web::percent_decode).unwrap_or_default(),
        }
    }
    async fn latest_release(&self, client: &reqwest::Client, standard_url: &Url, settings: &CommonSettings) -> anyhow::Result<Release> {
        let job = Self::job(standard_url)?;
        let (body, _) = web::get_page(client, &format!("{job}/lastSuccessfulBuild/api/json"), &web::request_headers(&settings.extra)).await?;
        let r = Self::release_from(&job, &body)?;
        if let (Some(min), Some(d)) = (settings.min_age, r.date) {
            if Utc::now() - d < min {
                bail!("the last build is younger than the minimum update age");
            }
        }
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_last_build() {
        let u = Url::parse("https://ci.example.org/job/tool/lastSuccessfulBuild/").unwrap();
        let job = Jenkins.standardize_url(&u).unwrap();
        assert_eq!(job.as_str(), "https://ci.example.org/job/tool");
        assert!(Jenkins.standardize_url(&Url::parse("https://ci.example.org/view/all").unwrap()).is_err());
        assert_eq!(Jenkins.names(&job).name, "tool");
        let body = r#"{"number":412,"timestamp":1766700000000,"url":"https://ci.example.org/job/tool/412/","artifacts":[
            {"fileName":"tool-win64.zip","relativePath":"dist/tool-win64.zip"},
            {"fileName":"tool.AppImage","relativePath":"dist/tool.AppImage"},
            {"fileName":"build.log","relativePath":"build.log"}]}"#;
        let r = Jenkins::release_from(job.as_str(), body).unwrap();
        assert_eq!(r.version, "412");
        assert_eq!(r.assets.len(), 2, "only files an app ships as");
        assert_eq!(r.assets[0].url, "https://ci.example.org/job/tool/lastSuccessfulBuild/artifact/dist/tool-win64.zip");
        assert_eq!(r.date.unwrap().timestamp(), 1766700000);
    }
}
