//! Web pages and plain download links (port of upstream `html.dart` and
//! `direct_apk_link.dart`), with a small tolerant HTML reader shared with
//! itch.io.
//!
//! HTML is the fallback for any URL no other source claims. It reads the
//! page's links, follows optional intermediate link steps, filters and
//! sorts the links as upstream does, and takes the last one. Direct link is
//! picked for a URL that is itself a downloadable file. Either takes its
//! version from a regex, the release date, or a pseudo-version (a hash of
//! the file's first bytes, its ETag, or its link) as upstream does.

use std::collections::BTreeMap;

use anyhow::{anyhow, bail, Context};
use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde_json::Value;
use sha2::{Digest, Sha256};
use url::Url;

use super::{CommonSettings, Source};
use crate::model::{AppNames, Asset, Release};

// ---- a small HTML reader ------------------------------------------------

/// One start or end tag.
#[derive(Debug, Clone)]
pub(crate) struct Tag {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub closing: bool,
    /// Byte offsets of `<` and just past `>`.
    pub start: usize,
    pub end: usize,
}

impl Tag {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    pub fn has_class(&self, class: &str) -> bool {
        self.attr("class").is_some_and(|c| c.split_ascii_whitespace().any(|t| t == class))
    }
}

pub(crate) fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(semi) = rest[..rest.len().min(12)].find(';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..semi];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ if ent.starts_with("#x") || ent.starts_with("#X") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Every tag in `html`, in order. Comments and the insides of `<script>`
/// and `<style>` are skipped.
pub(crate) fn tags(html: &str) -> Vec<Tag> {
    let b = html.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(off) = html[i..].find('<') {
        let start = i + off;
        if html[start..].starts_with("<!--") {
            i = html[start..].find("-->").map_or(html.len(), |e| start + e + 3);
            continue;
        }
        let mut j = start + 1;
        let closing = b.get(j) == Some(&b'/');
        if closing {
            j += 1;
        }
        let name_start = j;
        while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'-' || b[j] == b':') {
            j += 1;
        }
        if j == name_start {
            i = start + 1;
            continue;
        }
        let name = html[name_start..j].to_ascii_lowercase();
        let mut attrs = Vec::new();
        loop {
            while j < b.len() && (b[j].is_ascii_whitespace() || b[j] == b'/') {
                j += 1;
            }
            if j >= b.len() || b[j] == b'>' {
                break;
            }
            let k0 = j;
            while j < b.len() && !b[j].is_ascii_whitespace() && !matches!(b[j], b'=' | b'>' | b'/') {
                j += 1;
            }
            let key = html[k0..j].to_ascii_lowercase();
            while j < b.len() && b[j].is_ascii_whitespace() {
                j += 1;
            }
            let mut value = String::new();
            if b.get(j) == Some(&b'=') {
                j += 1;
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                match b.get(j) {
                    Some(&q) if q == b'"' || q == b'\'' => {
                        let v0 = j + 1;
                        let v1 = html[v0..].find(q as char).map_or(html.len(), |e| v0 + e);
                        value = unescape(&html[v0..v1]);
                        j = (v1 + 1).min(html.len());
                    }
                    _ => {
                        let v0 = j;
                        while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' {
                            j += 1;
                        }
                        value = unescape(&html[v0..j]);
                    }
                }
            }
            if key.is_empty() {
                j += 1;
            } else {
                attrs.push((key, value));
            }
        }
        let end = (j + 1).min(html.len());
        let raw_text = !closing && (name == "script" || name == "style");
        out.push(Tag { name: name.clone(), attrs, closing, start, end });
        i = end;
        if raw_text {
            let close = format!("</{name}");
            i = html[end..].to_ascii_lowercase().find(&close).map_or(html.len(), |e| end + e);
        }
    }
    out
}

/// Text with tags removed, entities read and spaces collapsed.
pub(crate) fn text_of(fragment: &str) -> String {
    let mut out = String::new();
    let mut last = 0;
    for t in tags(fragment) {
        out.push_str(&fragment[last..t.start]);
        out.push(' ');
        last = t.end;
    }
    out.push_str(&fragment[last.min(fragment.len())..]);
    unescape(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The HTML inside the element that starts with `tags[i]` (up to its
/// matching end tag, or the end of the page).
pub(crate) fn inner_html<'a>(html: &'a str, all: &[Tag], i: usize) -> &'a str {
    let open = &all[i];
    let mut depth = 0;
    for t in &all[i + 1..] {
        if t.name != open.name {
            continue;
        }
        if !t.closing {
            depth += 1;
        } else if depth == 0 {
            return &html[open.end..t.start];
        } else {
            depth -= 1;
        }
    }
    &html[open.end..]
}

// ---- links (upstream grabLinksCommon) -----------------------------------

/// The link options of one step: the final page, or an intermediate link.
#[derive(Debug, Clone, Default)]
pub struct LinkOptions {
    pub custom_link_filter: Option<String>,
    pub filter_by_link_text: bool,
    pub match_links_outside_a_tags: bool,
    pub skip_sort: bool,
    pub reverse_sort: bool,
    pub sort_by_last_link_segment: bool,
}

fn val_bool(m: &BTreeMap<String, Value>, k: &str) -> bool {
    matches!(m.get(k), Some(Value::Bool(true))) || matches!(m.get(k), Some(Value::String(s)) if s == "true")
}
fn val_str<'a>(m: &'a BTreeMap<String, Value>, k: &str) -> Option<&'a str> {
    m.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

impl LinkOptions {
    pub fn from_map(m: &BTreeMap<String, Value>) -> Self {
        LinkOptions {
            custom_link_filter: val_str(m, "customLinkFilterRegex").map(String::from),
            filter_by_link_text: val_bool(m, "filterByLinkText"),
            match_links_outside_a_tags: val_bool(m, "matchLinksOutsideATags"),
            skip_sort: val_bool(m, "skipSort"),
            reverse_sort: val_bool(m, "reverseSort"),
            sort_by_last_link_segment: val_bool(m, "sortByLastLinkSegment"),
        }
    }
}

fn as_map(v: &Value) -> BTreeMap<String, Value> {
    v.as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default()
}

/// Resolves `href` against the page (upstream `ensureAbsoluteUrl`).
fn absolute(href: &str, base: &Url) -> Option<String> {
    let href = href.trim();
    if href.is_empty() || href.starts_with('#') || href.starts_with("javascript:") || href.starts_with("mailto:") {
        return None;
    }
    base.join(href).ok().filter(|u| matches!(u.scheme(), "http" | "https" | "ftp")).map(String::from)
}

/// Strips prose punctuation and unbalanced closing brackets off a URL found
/// in plain text (upstream `trimUrlEnd`).
pub fn trim_url_end(url: &str) -> &str {
    let mut end = url.len();
    loop {
        let Some(last) = url[..end].chars().last() else { break };
        if ".,;:!?".contains(last) {
            end -= 1;
            continue;
        }
        let opener = match last {
            ')' => '(',
            ']' => '[',
            '}' => '{',
            _ => break,
        };
        let s = &url[..end];
        if s.matches(opener).count() < s.matches(last).count() {
            end -= 1;
            continue;
        }
        break;
    }
    &url[..end]
}

/// URLs in plain text, as (url, last path segment).
pub fn links_in_text(text: &str) -> Vec<(String, String)> {
    let re = regex::Regex::new(r#"(?:http|https|ftp)://[^\s"'<>`\\]+"#).unwrap();
    re.find_iter(text)
        .map(|m| trim_url_end(m.as_str()).to_string())
        .filter(|u| !u.ends_with("://"))
        .map(|u| {
            let last = u.rsplit('/').next().unwrap_or("").to_string();
            (u, last)
        })
        .collect()
}

fn json_strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| json_strings(x, out)),
        Value::Object(o) => o.values().for_each(|x| json_strings(x, out)),
        _ => {}
    }
}

fn decode(s: &str) -> String {
    percent_decode(s)
}

pub(crate) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(x);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

/// Whether a path is a file a desktop app ships as (installer, package or
/// archive); the desktop stand-in for upstream's APK test.
pub fn is_download_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    crate::target::classify_asset(name).is_some()
}

/// Natural order: runs of digits compare as numbers (upstream
/// `compareAlphaNumeric`).
pub fn compare_alpha_numeric(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let mut n = String::new();
                while let Some(c) = x.peek().copied().filter(char::is_ascii_digit) {
                    n.push(c);
                    x.next();
                }
                let mut m = String::new();
                while let Some(c) = y.peek().copied().filter(char::is_ascii_digit) {
                    m.push(c);
                    y.next();
                }
                let (n2, m2) = (n.trim_start_matches('0'), m.trim_start_matches('0'));
                let o = n2.len().cmp(&m2.len()).then_with(|| n2.cmp(m2));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(p), Some(q)) => {
                if p != q {
                    return p.cmp(&q);
                }
                x.next();
                y.next();
            }
        }
    }
}

/// The page's links as (url, text), filtered and sorted per `opts`
/// (upstream `grabLinksCommon`).
pub fn grab_links(body: &str, page: &Url, opts: &LinkOptions) -> anyhow::Result<Vec<(String, String)>> {
    let all_tags = tags(body);
    let mut links: Vec<(String, String)> = Vec::new();
    for (i, t) in all_tags.iter().enumerate() {
        if t.name != "a" || t.closing {
            continue;
        }
        let Some(href) = t.attr("href") else { continue };
        let Some(url) = absolute(href, page) else { continue };
        let text = text_of(inner_html(body, &all_tags, i));
        let text = if text.is_empty() { url.rsplit('/').next().unwrap_or("").to_string() } else { text };
        links.push((url, text));
    }
    let had_a_links = !links.is_empty();
    if !had_a_links || opts.match_links_outside_a_tags {
        let mut add = |more: Vec<(String, String)>| {
            for l in more {
                if !links.iter().any(|(u, _)| *u == l.0) {
                    links.push(l);
                }
            }
        };
        if !had_a_links {
            if let Ok(v) = serde_json::from_str::<Value>(body) {
                let mut strings = Vec::new();
                json_strings(&v, &mut strings);
                let mut found = links_in_text(&strings.join("\n"));
                if found.is_empty() {
                    found = links_in_text(&strings.iter().filter_map(|s| absolute(s, page)).collect::<Vec<_>>().join("\n"));
                }
                add(found);
            } else {
                add(links_in_text(body));
            }
        }
        if opts.match_links_outside_a_tags {
            add(links_in_text(body));
            let mut attr_links = Vec::new();
            for t in &all_tags {
                for (_, v) in &t.attrs {
                    let v = v.trim();
                    let abs = v.starts_with("http://") || v.starts_with("https://") || v.starts_with("ftp://");
                    if !abs && !v.starts_with('/') {
                        continue;
                    }
                    if let Some(u) = absolute(v, page) {
                        let last = u.rsplit('/').next().unwrap_or("").to_string();
                        attr_links.push((u, last));
                    }
                }
            }
            add(attr_links);
        }
    }
    let mut out: Vec<(String, String)> = match &opts.custom_link_filter {
        Some(p) => {
            let re = fancy_regex::Regex::new(p).map_err(|e| anyhow!("link filter: {e}"))?;
            links.into_iter().filter(|(u, t)| re.is_match(&if opts.filter_by_link_text { t.clone() } else { decode(u) }).unwrap_or(false)).collect()
        }
        None => links
            .into_iter()
            .filter(|(u, t)| {
                let s = if opts.filter_by_link_text { t.trim().to_string() } else { decode(u) };
                let path = Url::parse(&s).map(|u| u.path().to_string()).unwrap_or(s);
                is_download_file(&path)
            })
            .collect(),
    };
    if !opts.skip_sort {
        if opts.sort_by_last_link_segment {
            let last = |u: &str| u.split('/').filter(|s| !s.is_empty()).last().unwrap_or("").to_string();
            out.sort_by(|a, b| compare_alpha_numeric(&last(&a.0), &last(&b.0)));
        } else {
            out.sort_by(|a, b| compare_alpha_numeric(&a.0, &b.0));
        }
    }
    if opts.reverse_sort {
        out.reverse();
    }
    Ok(out)
}


// ---- requests -------------------------------------------------------------

/// The app's extra request headers (upstream `requestHeader`: a list of
/// `{"requestHeader": "Name: value"}`).
pub fn request_headers(extra: &BTreeMap<String, Value>) -> Vec<(String, String)> {
    let Some(list) = extra.get("requestHeader").and_then(Value::as_array) else { return Vec::new() };
    list.iter()
        .filter_map(|v| v.get("requestHeader").and_then(Value::as_str))
        .filter_map(|h| {
            let (k, v) = h.split_once(':')?;
            let (k, v) = (k.trim(), v.trim());
            (!k.is_empty() && !v.is_empty()).then(|| (k.to_string(), v.to_string()))
        })
        .collect()
}

fn with_headers(mut req: reqwest::RequestBuilder, headers: &[(String, String)]) -> reqwest::RequestBuilder {
    for (k, v) in headers {
        req = req.header(k.as_str(), v.as_str());
    }
    req.timeout(std::time::Duration::from_secs(30))
}

fn check_web_url(url: &str) -> anyhow::Result<()> {
    let u = Url::parse(url).with_context(|| format!("not a web address: {url}"))?;
    if !matches!(u.scheme(), "http" | "https") {
        bail!("only http and https pages can be read");
    }
    Ok(())
}

pub(crate) async fn get_page(client: &reqwest::Client, url: &str, headers: &[(String, String)]) -> anyhow::Result<(String, Url)> {
    check_web_url(url)?;
    let res = with_headers(client.get(url), headers).send().await.with_context(|| format!("couldn't reach {url}"))?;
    let status = res.status();
    let final_url = res.url().clone();
    if !status.is_success() {
        bail!("{} returned HTTP {}", final_url.host_str().unwrap_or("the site"), status.as_u16());
    }
    Ok((res.text().await.unwrap_or_default(), final_url))
}

/// Hex SHA-256, shortened as upstream shortens its hashes.
fn short_hash(bytes: &[u8], len: usize) -> String {
    let h = Sha256::digest(bytes);
    h.iter().map(|b| format!("{b:02x}")).collect::<String>()[..len].to_string()
}

/// The pseudo-version for a file (upstream `defaultPseudoVersioningMethod`):
/// "ETag", "APKLinkHash" (the link itself), or else a hash of the file's
/// first bytes, read twice to make sure it is stable.
pub(crate) async fn pseudo_version(client: &reqwest::Client, file_url: &str, method: Option<&str>, headers: &[(String, String)]) -> anyhow::Result<String> {
    match method {
        Some("APKLinkHash") => return Ok(short_hash(file_url.as_bytes(), 12)),
        Some("ETag") => {
            let res = with_headers(client.get(file_url), headers).send().await?;
            let tag = res.headers().get("etag").and_then(|v| v.to_str().ok()).map(|t| t.replace('"', ""));
            return tag.filter(|t| !t.is_empty()).map(|t| short_hash(t.as_bytes(), 12)).ok_or_else(|| anyhow!("the server sends no ETag for this file"));
        }
        _ => {}
    }
    let mut size = 1024usize;
    while size >= 128 {
        let a = partial(client, file_url, size, headers).await?;
        let b = partial(client, file_url, size, headers).await?;
        if a == b {
            return Ok(a);
        }
        size -= 256;
    }
    bail!("couldn't tell the file's version (its contents change on every request)")
}

async fn partial(client: &reqwest::Client, url: &str, n: usize, headers: &[(String, String)]) -> anyhow::Result<String> {
    let res = with_headers(client.get(url), headers).header("Range", format!("bytes=0-{n}")).send().await?;
    if !res.status().is_success() {
        bail!("{} returned HTTP {}", res.url().host_str().unwrap_or("the site"), res.status().as_u16());
    }
    let bytes = take_prefix(res, n + 1).await?;
    // Upstream hashes the JSON of the byte list; any stable hash will do.
    Ok(short_hash(&bytes, 8))
}

/// Reads at most `n` bytes of the body, then drops the rest.
async fn take_prefix(mut res: reqwest::Response, n: usize) -> anyhow::Result<Vec<u8>> {
    let mut out = Vec::new();
    while out.len() < n {
        match res.chunk().await? {
            Some(c) => out.extend_from_slice(&c),
            None => break,
        }
    }
    out.truncate(n);
    Ok(out)
}

// ---- version and date ------------------------------------------------------

/// Upstream's `intl` date pattern turned into a chrono one (the common
/// letters only).
pub fn chrono_format(intl: &str) -> String {
    let mut out = String::new();
    let mut chars = intl.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            for q in chars.by_ref() {
                if q == '\'' {
                    break;
                }
                if q == '%' {
                    out.push_str("%%");
                } else {
                    out.push(q);
                }
            }
            continue;
        }
        if !c.is_ascii_alphabetic() {
            if c == '%' {
                out.push_str("%%");
            } else {
                out.push(c);
            }
            continue;
        }
        let mut n = 1;
        while chars.peek() == Some(&c) {
            chars.next();
            n += 1;
        }
        out.push_str(match (c, n) {
            ('y', 2) => "%y",
            ('y', _) => "%Y",
            ('M', 1) | ('M', 2) => "%m",
            ('M', 3) => "%b",
            ('M', _) => "%B",
            ('d', _) => "%d",
            ('E', 1..=3) => "%a",
            ('E', _) => "%A",
            ('H', _) => "%H",
            ('h', _) => "%I",
            ('m', _) => "%M",
            ('s', _) => "%S",
            ('a', _) => "%p",
            _ => "",
        });
    }
    out
}

/// Reads a scraped date: the pattern when given, else common forms.
pub fn parse_date(text: &str, intl_format: Option<&str>) -> Option<DateTime<Utc>> {
    // Ordinals and lowercase am/pm, as upstream normalizes them.
    let ord = regex::Regex::new(r"(?i)(\d+)(st|nd|rd|th)\b").unwrap();
    let t = ord.replace_all(text.trim(), "$1").to_string();
    let ampm = regex::Regex::new(r"(?i)(\d)\s*([ap]m)\b").unwrap();
    let t = ampm.replace_all(&t, |c: &regex::Captures| format!("{}{}", &c[1], c[2].to_uppercase())).to_string();
    if let Some(f) = intl_format.map(str::trim).filter(|f| !f.is_empty()) {
        let f = chrono_format(f);
        if let Ok(d) = NaiveDateTime::parse_from_str(&t, &f) {
            return Some(d.and_utc());
        }
        if let Ok(d) = NaiveDate::parse_from_str(&t, &f) {
            return d.and_hms_opt(0, 0, 0).map(|d| d.and_utc());
        }
    }
    if let Ok(d) = DateTime::parse_from_rfc3339(&t) {
        return Some(d.with_timezone(&Utc));
    }
    if let Ok(d) = DateTime::parse_from_rfc2822(&t) {
        return Some(d.with_timezone(&Utc));
    }
    for f in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M"] {
        if let Ok(d) = NaiveDateTime::parse_from_str(&t, f) {
            return Some(d.and_utc());
        }
    }
    NaiveDate::parse_from_str(&t, "%Y-%m-%d").ok().and_then(|d| d.and_hms_opt(0, 0, 0)).map(|d| d.and_utc())
}

/// `regex` (with `$N` / `N` group) applied to `text`.
fn extract(regex: &str, group: Option<&str>, text: &str) -> anyhow::Result<Option<String>> {
    let re = fancy_regex::Regex::new(regex).map_err(|e| anyhow!("version regex: {e}"))?;
    let Some(c) = re.captures(text).map_err(|e| anyhow!("version regex: {e}"))? else { return Ok(None) };
    let g: usize = group.map(|g| g.trim().trim_start_matches('$')).filter(|g| !g.is_empty()).and_then(|g| g.parse().ok()).unwrap_or(0);
    Ok(c.get(g).map(|m| m.as_str().to_string()))
}

/// The release date per `releaseDateRegEx`: looked for first around the
/// chosen link (a few parents up), then on the whole page.
pub fn release_date(extra: &BTreeMap<String, Value>, page: Option<&str>, chosen: &str, page_url: &Url) -> Option<DateTime<Utc>> {
    let re = val_str(extra, "releaseDateRegEx")?;
    let group = val_str(extra, "releaseDateMatchGroup");
    let fmt = val_str(extra, "releaseDateDateFormat");
    let try_text = |t: &str| extract(re, group, t).ok().flatten().and_then(|s| parse_date(&s, fmt));
    let html = page?;
    let all = tags(html);
    for (i, t) in all.iter().enumerate() {
        if t.name != "a" || t.closing || t.attr("href").and_then(|h| absolute(h, page_url)).as_deref() != Some(chosen) {
            continue;
        }
        // The link's text, then its enclosing elements' text.
        let mut open: Vec<usize> = Vec::new();
        for (k, x) in all[..i].iter().enumerate() {
            if x.closing {
                if let Some(p) = open.iter().rposition(|&o| all[o].name == x.name) {
                    open.truncate(p);
                }
            } else if !matches!(x.name.as_str(), "br" | "img" | "meta" | "link" | "input" | "hr") {
                open.push(k);
            }
        }
        let mut scopes = vec![i];
        scopes.extend(open.iter().rev().take(3));
        for s in scopes {
            if let Some(d) = try_text(&text_of(inner_html(html, &all, s))) {
                return Some(d);
            }
        }
    }
    try_text(&html.replace("\r\n", "\n").replace('\n', "\\n"))
}

// ---- HTML -----------------------------------------------------------------

/// Upstream's `versionSource`, with the older `releaseDateAsVersion`.
fn version_source(extra: &BTreeMap<String, Value>) -> &'static str {
    match val_str(extra, "versionSource") {
        Some("releaseDate") => "releaseDate",
        Some("regex") => "regex",
        Some("pseudo") | Some("apk") => "pseudo",
        _ if val_bool(extra, "releaseDateAsVersion") => "releaseDate",
        _ if val_str(extra, "versionExtractionRegEx").is_some() => "regex",
        _ => "pseudo",
    }
}

fn file_name_of(url: &str) -> String {
    let path = Url::parse(url).map(|u| u.path().to_string()).unwrap_or_else(|_| url.to_string());
    let last = path.rsplit('/').find(|s| !s.is_empty()).unwrap_or("file");
    percent_decode(last)
}

fn filter_files(links: Vec<(String, String)>, extra: &BTreeMap<String, Value>) -> anyhow::Result<Vec<(String, String)>> {
    let Some(p) = val_str(extra, "apkFilterRegEx") else { return Ok(links) };
    let re = fancy_regex::Regex::new(p).map_err(|e| anyhow!("file filter: {e}"))?;
    let invert = val_bool(extra, "invertAPKFilter");
    Ok(links.into_iter().filter(|(u, _)| re.is_match(&decode(u)).unwrap_or(false) != invert).collect())
}

/// The files to offer. Upstream (Android, one APK) takes the last link only;
/// a desktop page often lists one file per system, so the last link of each
/// kind of file name (versions blanked: `tool-#.#.#-setup.exe`) is kept,
/// and the right one for the system is picked as for any release.
fn newest_per_kind(links: &[(String, String)]) -> Vec<String> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (u, _) in links {
        let shape = crate::service::file_name_shape(&file_name_of(u));
        match out.iter_mut().find(|(s, _)| *s == shape) {
            Some(slot) => slot.1 = u.clone(),
            None => out.push((shape, u.clone())),
        }
    }
    out.into_iter().map(|(_, u)| u).collect()
}

/// Most intermediate steps followed, as upstream.
const MAX_STEPS: usize = 10;

#[derive(Debug, Clone, Default)]
pub struct Html;

impl Html {
    /// Follows the intermediate steps, then picks the link to track.
    /// Returns (file url, every file to offer, page body, page url).
    pub(crate) async fn resolve(client: &reqwest::Client, start: &Url, extra: &BTreeMap<String, Value>, direct: bool) -> anyhow::Result<(String, Vec<String>, Option<String>, Url)> {
        let headers = request_headers(extra);
        let mut current = start.to_string();
        let steps: Vec<BTreeMap<String, Value>> = extra
            .get("intermediateLink")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(as_map).filter(|m| val_str(m, "customLinkFilterRegex").is_some()).collect())
            .unwrap_or_default();
        for step in steps.iter().take(MAX_STEPS) {
            let (body, at) = get_page(client, &current, &headers).await?;
            let links = grab_links(&body, &at, &LinkOptions::from_map(step))?;
            current = links.last().map(|l| l.0.clone()).ok_or_else(|| anyhow!("no link on {at} matched an intermediate step"))?;
        }
        if direct {
            let u = Url::parse(&current)?;
            return Ok((current.clone(), vec![current], None, u));
        }
        let (body, at) = get_page(client, &current, &headers).await?;
        let links = filter_files(grab_links(&body, &at, &LinkOptions::from_map(extra))?, extra)?;
        let chosen = links.last().map(|l| l.0.clone()).ok_or_else(|| anyhow!("no download links found on {at}"))?;
        Ok((chosen, newest_per_kind(&links), Some(body), at))
    }

    pub(crate) async fn release(client: &reqwest::Client, start: &Url, extra: &BTreeMap<String, Value>, direct: bool) -> anyhow::Result<Release> {
        let (file, files, body, page_url) = Self::resolve(client, start, extra, direct).await?;
        let headers = request_headers(extra);
        let date = release_date(extra, body.as_deref(), &file, &page_url);
        let source = if direct { "pseudo" } else { version_source(extra) };
        let version = match source {
            "releaseDate" => {
                let d = date.ok_or_else(|| anyhow!("the release date regex found no date"))?;
                d.timestamp_micros().to_string()
            }
            "regex" => {
                let re = val_str(extra, "versionExtractionRegEx").ok_or_else(|| anyhow!("no version regex set"))?;
                let whole = val_bool(extra, "versionExtractWholePage");
                let text = if whole { body.as_deref().unwrap_or("").replace("\r\n", "\n").replace('\n', "\\n") } else { decode(&file) };
                extract(re, val_str(extra, "matchGroupToUse"), &text)?.ok_or_else(|| anyhow!("the version regex matched nothing"))?
            }
            _ => pseudo_version(client, &file, val_str(extra, "defaultPseudoVersioningMethod"), &headers).await?,
        };
        Ok(Release {
            version,
            title: None,
            assets: files.into_iter().map(|f| Asset { name: file_name_of(&f), url: f, size: None, digest: None }).collect(),
            date,
            changelog: None,
            url: Some(page_url.to_string()).filter(|_| !direct),
            prerelease: false,
            newer_filtered_out: 0,
        })
    }
}

fn web_names(url: &Url) -> AppNames {
    AppNames { author: url.host_str().unwrap_or("").trim_start_matches("www.").to_string(), name: "App".into() }
}

#[async_trait]
impl Source for Html {
    fn name(&self) -> &'static str {
        "HTML"
    }
    fn hosts(&self) -> &'static [&'static str] {
        &[]
    }
    fn standardize_url(&self, url: &Url) -> anyhow::Result<Url> {
        check_web_url(url.as_str())?;
        Ok(url.clone())
    }
    fn names(&self, standard_url: &Url) -> AppNames {
        web_names(standard_url)
    }
    async fn latest_release(&self, client: &reqwest::Client, standard_url: &Url, settings: &CommonSettings) -> anyhow::Result<Release> {
        Self::release(client, standard_url, &settings.extra, false).await
    }
}

/// A URL that is itself the file (upstream `DirectAPKLink`).
#[derive(Debug, Clone, Default)]
pub struct DirectLink;

#[async_trait]
impl Source for DirectLink {
    fn name(&self) -> &'static str {
        "Direct link"
    }
    fn id(&self) -> &'static str {
        "DirectAPKLink"
    }
    fn hosts(&self) -> &'static [&'static str] {
        &[]
    }
    fn accepts(&self, url: &Url) -> bool {
        matches!(url.scheme(), "http" | "https") && is_download_file(&percent_decode(url.path()))
    }
    fn standardize_url(&self, url: &Url) -> anyhow::Result<Url> {
        check_web_url(url.as_str())?;
        Ok(url.clone())
    }
    fn names(&self, standard_url: &Url) -> AppNames {
        let mut n = web_names(standard_url);
        n.name = file_name_of(standard_url.as_str()).split(['-', '_', '.']).next().filter(|s| !s.is_empty()).unwrap_or("App").to_string();
        n
    }
    async fn latest_release(&self, client: &reqwest::Client, standard_url: &Url, settings: &CommonSettings) -> anyhow::Result<Release> {
        // Only the request headers apply; the version is always a pseudo-version.
        let mut extra = BTreeMap::new();
        for k in ["requestHeader", "defaultPseudoVersioningMethod"] {
            if let Some(v) = settings.extra.get(k) {
                extra.insert(k.to_string(), v.clone());
            }
        }
        Html::release(client, standard_url, &extra, true).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PAGE: &str = r#"<html><head><script>var a = "<a href='/no.exe'>";</script></head><body>
      <h1>Tool downloads</h1>
      <ul>
        <li><a href="files/tool-1.9.0-setup.exe">Tool 1.9.0 for Windows</a> <span>Released: 2026-11-02</span></li>
        <li><a href="files/tool-1.10.0-setup.exe">Tool 1.10.0 for Windows</a> <span>Released: 2026-12-20</span></li>
        <li><a href="/files/tool-1.10.0.dmg">Tool 1.10.0 for Mac</a> <span>Released: 2026-12-21</span></li>
        <li><a href="https://example.com/about">About</a></li>
        <!-- <a href="files/old-0.1.exe">old</a> -->
      </ul>
      <p>Mirror: https://mirror.example.net/tool-1.10.0-portable.zip, if the main site is slow.</p>
    </body></html>"#;

    fn base() -> Url {
        Url::parse("https://example.com/download/").unwrap()
    }

    #[test]
    fn reads_tags_and_text() {
        let t = tags(r#"<a class="x download_btn" data-upload_id=123 href='a?b=1&amp;c=2'>Get <b>it</b> &amp; go</a>"#);
        assert!(t[0].has_class("download_btn"));
        assert_eq!(t[0].attr("data-upload_id"), Some("123"));
        assert_eq!(t[0].attr("href"), Some("a?b=1&c=2"));
        let html = r#"<a href="x">Get <b>it</b> &amp; go</a>"#;
        let all = tags(html);
        assert_eq!(text_of(inner_html(html, &all, 0)), "Get it & go");
    }

    #[test]
    fn grabs_links_like_upstream() {
        let links = grab_links(PAGE, &base(), &LinkOptions::default()).unwrap();
        let urls: Vec<&str> = links.iter().map(|l| l.0.as_str()).collect();
        // Download files only, naturally sorted; scripts and comments ignored.
        assert_eq!(urls, ["https://example.com/download/files/tool-1.9.0-setup.exe", "https://example.com/download/files/tool-1.10.0-setup.exe", "https://example.com/files/tool-1.10.0.dmg"]);
        assert_eq!(links[1].1, "Tool 1.10.0 for Windows");
        let exe = LinkOptions { custom_link_filter: Some(r"\.exe$".into()), ..Default::default() };
        assert_eq!(grab_links(PAGE, &base(), &exe).unwrap().last().unwrap().0, "https://example.com/download/files/tool-1.10.0-setup.exe");
        let by_text = LinkOptions { custom_link_filter: Some("Mac".into()), filter_by_link_text: true, ..Default::default() };
        assert_eq!(grab_links(PAGE, &base(), &by_text).unwrap().len(), 1);
        let first = LinkOptions { reverse_sort: true, ..Default::default() };
        assert!(grab_links(PAGE, &base(), &first).unwrap().last().unwrap().0.ends_with("tool-1.9.0-setup.exe"));
        let outside = LinkOptions { match_links_outside_a_tags: true, ..Default::default() };
        assert!(grab_links(PAGE, &base(), &outside).unwrap().iter().any(|l| l.0 == "https://mirror.example.net/tool-1.10.0-portable.zip"));
    }

    #[test]
    fn links_from_json_and_text() {
        let json = r#"{"files":[{"url":"https://cdn.example.com/app-2.0-win64.zip"},{"url":"/rel/app-2.0.msi"}]}"#;
        let links = grab_links(json, &base(), &LinkOptions::default()).unwrap();
        assert_eq!(links.len(), 1, "absolute URLs win, as upstream");
        assert_eq!(trim_url_end("https://ex.com/a.exe),"), "https://ex.com/a.exe");
        assert_eq!(trim_url_end("https://dl.ex.com/app(x64).exe"), "https://dl.ex.com/app(x64).exe");
    }

    #[test]
    fn natural_sort_and_dates() {
        assert_eq!(compare_alpha_numeric("v1.9", "v1.10"), std::cmp::Ordering::Less);
        assert_eq!(chrono_format("EEE. MMMM d, yyyy - h:mma"), "%a. %B %d, %Y - %I:%M%p");
        assert_eq!(parse_date("Mon. December 21st, 2026 - 3:04pm", Some("EEE. MMMM d, yyyy - h:mma")).unwrap().to_rfc3339(), "2026-12-21T15:04:00+00:00");
        let extra: BTreeMap<String, Value> = [("releaseDateRegEx".to_string(), json!(r"Released: (\S+)")), ("releaseDateMatchGroup".to_string(), json!("1"))].into();
        let chosen = "https://example.com/download/files/tool-1.10.0-setup.exe";
        assert_eq!(release_date(&extra, Some(PAGE), chosen, &base()).unwrap().to_rfc3339(), "2026-12-20T00:00:00+00:00", "the date beside the chosen link");
    }

    #[test]
    fn version_sources_and_headers() {
        let mut extra = BTreeMap::new();
        assert_eq!(version_source(&extra), "pseudo");
        extra.insert("versionExtractionRegEx".into(), json!(r"\d+\.\d+\.\d+"));
        assert_eq!(version_source(&extra), "regex");
        extra.insert("versionSource".into(), json!("releaseDate"));
        assert_eq!(version_source(&extra), "releaseDate");
        assert_eq!(extract(r"tool-(\d+\.\d+\.\d+)", Some("$1"), "x/tool-1.10.0-setup.exe").unwrap().as_deref(), Some("1.10.0"));
        extra.insert("requestHeader".into(), json!([{"requestHeader": "User-Agent: Test/1"}, {"requestHeader": "bad"}, {"requestHeader": "Cookie: a=b:c"}]));
        assert_eq!(request_headers(&extra), [("User-Agent".to_string(), "Test/1".to_string()), ("Cookie".to_string(), "a=b:c".to_string())]);
        assert_eq!(file_name_of("https://x.com/dl/My%20Tool-1.0.exe?x=1"), "My Tool-1.0.exe");
        assert_eq!(short_hash(b"https://x.com/a.exe", 12).len(), 12);
    }

    /// A local site: `/` links to `/download/`, which lists the files.
    fn local_site() -> String {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut s in listener.incoming().flatten() {
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
                let (ctype, body): (&str, Vec<u8>) = match path.as_str() {
                    "/" => ("text/html", br#"<a href="/news">News</a> <a href="/download/">Downloads</a>"#.to_vec()),
                    "/download/" => ("text/html", PAGE.as_bytes().to_vec()),
                    p if p.ends_with(".exe") || p.ends_with(".dmg") => ("application/octet-stream", format!("MZ fake installer {p}").repeat(80).into_bytes()),
                    _ => ("text/plain", b"nothing here".to_vec()),
                };
                let status = if ctype == "text/plain" { "404 Not Found" } else { "200 OK" };
                let mut head = format!("HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nETag: \"v1\"\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
                head.extend(body);
                let _ = s.write_all(&head);
            }
        });
        base
    }

    #[test]
    fn html_and_direct_link_against_a_local_site() {
        let base = local_site();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let client = reqwest::Client::new();
        let mut extra: BTreeMap<String, Value> = BTreeMap::new();
        extra.insert("intermediateLink".into(), json!([{"customLinkFilterRegex": "download/$"}]));
        extra.insert("customLinkFilterRegex".into(), json!(r"\.exe$"));
        extra.insert("versionExtractionRegEx".into(), json!(r"tool-([\d.]+)-setup"));
        extra.insert("matchGroupToUse".into(), json!("1"));
        let start = Url::parse(&format!("{base}/")).unwrap();
        let r = rt.block_on(Html::release(&client, &start, &extra, false)).unwrap();
        assert_eq!(r.version, "1.10.0");
        assert_eq!(r.assets[0].url, format!("{base}/download/files/tool-1.10.0-setup.exe"));
        assert_eq!(r.assets[0].name, "tool-1.10.0-setup.exe");
        // Without a regex: a fingerprint of the file, the same each time.
        extra.remove("versionExtractionRegEx");
        let a = rt.block_on(Html::release(&client, &start, &extra, false)).unwrap();
        let b = rt.block_on(Html::release(&client, &start, &extra, false)).unwrap();
        assert_eq!((a.version.len(), &a.version), (8, &b.version));
        extra.insert("defaultPseudoVersioningMethod".into(), json!("ETag"));
        assert_eq!(rt.block_on(Html::release(&client, &start, &extra, false)).unwrap().version, short_hash(b"v1", 12));
        // A direct link, and the whole app path: source picked, checked, file chosen.
        let file = format!("{base}/download/files/tool-1.10.0-setup.exe");
        let mut app = crate::service::app_from_url(&file, crate::target::Os::Windows).unwrap();
        assert_eq!(crate::service::source_id(&app), "DirectAPKLink");
        let target = crate::target::Target { os: crate::target::Os::Windows, arch: crate::target::Arch::X64 };
        rt.block_on(crate::service::check_app(&client, &mut app, target)).unwrap();
        assert_eq!(app.latest_asset.as_ref().map(|a| a.url.as_str()), Some(file.as_str()));
        let mut page = crate::service::app_from_url(&format!("{base}/download/"), crate::target::Os::Windows).unwrap();
        assert_eq!(crate::service::source_id(&page), "HTML", "any other page falls to HTML");
        rt.block_on(crate::service::check_app(&client, &mut page, target)).unwrap();
        assert!(page.latest_asset.unwrap().url.ends_with("tool-1.10.0-setup.exe"), "the Windows file, not the .dmg");
    }

    #[test]
    fn direct_link_takes_files_only() {
        assert!(DirectLink.accepts(&Url::parse("https://dl.example.com/tool/Tool-Setup.exe").unwrap()));
        assert!(DirectLink.accepts(&Url::parse("https://dl.example.com/tool-linux.tar.gz").unwrap()));
        assert!(!DirectLink.accepts(&Url::parse("https://example.com/download/").unwrap()));
        assert_eq!(DirectLink.names(&Url::parse("https://www.example.com/Tool-Setup.exe").unwrap()), AppNames { author: "example.com".into(), name: "Tool".into() });
    }
}
