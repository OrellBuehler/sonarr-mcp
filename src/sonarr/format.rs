use crate::error::{Error, Result};
use crate::js::{form_encode, to_js_string, truthy};
use serde_json::{json, Map, Value};

pub const REDACTED: &str = "[redacted]";

#[derive(Default)]
pub struct Qs(Vec<(String, String)>);

impl Qs {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(mut self, key: &str, value: Option<&Value>) -> Self {
        match value {
            None | Some(Value::Null) => {}
            Some(Value::Array(items)) => {
                for item in items {
                    if !item.is_null() {
                        self.0.push((key.to_string(), to_js_string(item)));
                    }
                }
            }
            Some(other) => self.0.push((key.to_string(), to_js_string(other))),
        }
        self
    }

    pub fn set(self, key: &str, value: impl Into<Value>) -> Self {
        let value = value.into();
        self.add(key, Some(&value))
    }

    pub fn build(&self) -> String {
        if self.0.is_empty() {
            return String::new();
        }
        let pairs: Vec<String> = self
            .0
            .iter()
            .map(|(k, v)| format!("{}={}", form_encode(k), form_encode(v)))
            .collect();
        format!("?{}", pairs.join("&"))
    }
}

pub fn spread(value: &Value) -> Map<String, Value> {
    match value {
        Value::Object(m) => m.clone(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v.clone()))
            .collect(),
        Value::String(s) => s
            .chars()
            .enumerate()
            .map(|(i, c)| (i.to_string(), Value::String(c.to_string())))
            .collect(),
        _ => Map::new(),
    }
}

pub fn prune(entries: Vec<(&str, Option<Value>)>) -> Map<String, Value> {
    entries
        .into_iter()
        .filter_map(|(k, v)| v.map(|v| (k.to_string(), v)))
        .collect()
}

pub fn prop<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Object(m) => m.get(key),
        _ => None,
    }
}

pub fn read<'a>(value: &'a Value, key: &str) -> Result<Option<&'a Value>> {
    match value {
        Value::Null => Err(Error::named(
            "TypeError",
            format!("Cannot read properties of null (reading '{key}')"),
        )),
        other => Ok(prop(other, key)),
    }
}

pub fn chain<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    let mut cur = value;
    for (i, key) in keys.iter().enumerate() {
        if i > 0 && cur.is_null() {
            return None;
        }
        cur = prop(cur, key)?;
    }
    Some(cur)
}

pub fn items<'a>(value: &'a Value, expr: &str, method: &str) -> Result<&'a Vec<Value>> {
    match value {
        Value::Array(a) => Ok(a),
        Value::Null => Err(Error::named(
            "TypeError",
            format!("Cannot read properties of null (reading '{method}')"),
        )),
        _ => Err(Error::named(
            "TypeError",
            format!("{expr}.{method} is not a function"),
        )),
    }
}

pub fn length(value: &Value) -> Result<Option<Value>> {
    match value {
        Value::Array(a) => Ok(Some(json!(a.len()))),
        Value::String(s) => Ok(Some(json!(crate::js::utf16_len(s)))),
        Value::Object(m) => Ok(m.get("length").cloned()),
        Value::Null => Err(Error::named(
            "TypeError",
            "Cannot read properties of null (reading 'length')",
        )),
        _ => Ok(None),
    }
}

pub fn with_count(value: &Value, key: &str) -> Result<Value> {
    let mut out = Map::new();
    if let Some(n) = length(value)? {
        out.insert("count".into(), n);
    }
    out.insert(key.into(), value.clone());
    Ok(Value::Object(out))
}

fn cloned(value: Option<&Value>) -> Option<Value> {
    value.cloned()
}

pub fn summarize_series(s: &Value) -> Result<Value> {
    let stats = match read(s, "statistics")? {
        Some(Value::Null) | None => Value::Object(Map::new()),
        Some(other) => other.clone(),
    };
    let g = |k: &str| cloned(prop(s, k));
    let st = |k: &str| cloned(prop(&stats, k));
    Ok(Value::Object(prune(vec![
        ("id", g("id")),
        ("title", g("title")),
        ("year", g("year")),
        ("status", g("status")),
        ("monitored", g("monitored")),
        ("seriesType", g("seriesType")),
        ("network", g("network")),
        ("qualityProfileId", g("qualityProfileId")),
        ("path", g("path")),
        ("tvdbId", g("tvdbId")),
        ("tags", g("tags")),
        ("nextAiring", g("nextAiring")),
        ("seasonCount", st("seasonCount")),
        ("episodeFileCount", st("episodeFileCount")),
        ("episodeCount", st("episodeCount")),
        ("totalEpisodeCount", st("totalEpisodeCount")),
        ("sizeOnDisk", st("sizeOnDisk")),
        ("percentOfEpisodes", st("percentOfEpisodes")),
    ])))
}

pub fn summarize_episode(e: &Value) -> Result<Value> {
    read(e, "id")?;
    let g = |k: &str| cloned(prop(e, k));
    let non_null = |k: &str| prop(e, k).filter(|v| !v.is_null()).cloned();
    let truthy_only = |k: &str| prop(e, k).filter(|v| truthy(v)).cloned();
    Ok(Value::Object(prune(vec![
        ("id", g("id")),
        ("seriesId", g("seriesId")),
        ("seriesTitle", chain(e, &["series", "title"]).cloned()),
        ("seasonNumber", g("seasonNumber")),
        ("episodeNumber", g("episodeNumber")),
        ("absoluteEpisodeNumber", non_null("absoluteEpisodeNumber")),
        ("title", g("title")),
        ("airDateUtc", g("airDateUtc")),
        ("hasFile", g("hasFile")),
        ("monitored", g("monitored")),
        ("episodeFileId", truthy_only("episodeFileId")),
        ("finaleType", non_null("finaleType")),
    ])))
}

pub fn summarize_release(r: &Value) -> Result<Value> {
    read(r, "quality")?;
    let quality = chain(r, &["quality", "quality", "name"]).cloned();
    let languages = match prop(r, "languages") {
        None | Some(Value::Null) => None,
        Some(list) => {
            let rows = items(list, "r.languages?", "map")?;
            let mut out = Vec::new();
            for l in rows {
                out.push(read(l, "name")?.cloned().unwrap_or(Value::Null));
            }
            Some(Value::Array(out))
        }
    };
    let g = |k: &str| cloned(prop(r, k));
    Ok(Value::Object(prune(vec![
        ("guid", g("guid")),
        ("title", g("title")),
        ("indexer", g("indexer")),
        ("indexerId", g("indexerId")),
        ("protocol", g("protocol")),
        ("quality", quality),
        ("languages", languages),
        ("customFormatScore", g("customFormatScore")),
        ("size", g("size")),
        ("ageHours", g("ageHours")),
        ("publishDate", g("publishDate")),
        ("seeders", g("seeders")),
        ("leechers", g("leechers")),
        ("seasonNumber", g("seasonNumber")),
        ("episodeNumbers", g("episodeNumbers")),
        ("fullSeason", g("fullSeason")),
        ("approved", g("approved")),
        ("rejected", g("rejected")),
        ("rejections", g("rejections")),
        ("downloadAllowed", g("downloadAllowed")),
        ("releaseWeight", g("releaseWeight")),
    ])))
}

pub fn map_all(
    data: &Value,
    expr: &str,
    f: impl Fn(&Value) -> Result<Value>,
) -> Result<Vec<Value>> {
    items(data, expr, "map")?.iter().map(f).collect()
}

pub fn summarize_list(
    data: &Value,
    f: impl Fn(&Value) -> Result<Value>,
    detailed: bool,
) -> Result<Value> {
    if detailed {
        return Ok(data.clone());
    }
    match data {
        Value::Array(rows) => Ok(Value::Array(
            rows.iter().map(f).collect::<Result<Vec<_>>>()?,
        )),
        Value::Object(obj) => match obj.get("records") {
            Some(Value::Array(rows)) => {
                let mut out = obj.clone();
                out.insert(
                    "records".into(),
                    Value::Array(rows.iter().map(f).collect::<Result<Vec<_>>>()?),
                );
                Ok(Value::Object(out))
            }
            _ => Ok(data.clone()),
        },
        _ => Ok(data.clone()),
    }
}

const SECRET_WORDS: [&str; 10] = [
    "apikey",
    "api_key",
    "passw",
    "passkey",
    "passphrase",
    "token",
    "secret",
    "cookie",
    "credential",
    "webhook",
];

pub fn is_secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    SECRET_WORDS.iter().any(|w| lower.contains(w))
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn redact_userinfo(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < chars.len() {
        if let Some(end) = userinfo_at(&chars, i) {
            let scheme_end = chars[i..]
                .iter()
                .position(|c| *c == ':')
                .map(|p| i + p + 3)
                .unwrap_or(i);
            out.extend(&chars[i..scheme_end]);
            out.push_str(REDACTED);
            out.push('@');
            i = end;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn userinfo_at(chars: &[char], start: usize) -> Option<usize> {
    let first = *chars.get(start)?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    if start > 0 && is_word(chars[start - 1]) {
        return None;
    }
    let mut i = start + 1;
    while i < chars.len()
        && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '+' | '.' | '-'))
    {
        i += 1;
    }
    if chars.get(i..i + 3)? != [':', '/', '/'] {
        return None;
    }
    i += 3;
    let user_start = i;
    while i < chars.len()
        && !crate::js::is_js_whitespace(chars[i])
        && !matches!(chars[i], '/' | '?' | '#' | '@')
    {
        i += 1;
    }
    if i == user_start || chars.get(i) != Some(&'@') {
        return None;
    }
    Some(i + 1)
}

const PARAM_NAMES: [&str; 10] = [
    "api_key",
    "apikey",
    "password",
    "passwd",
    "passkey",
    "token",
    "secret",
    "auth",
    "signature",
    "sig",
];

fn param_prefix_len(chars: &[char], i: usize) -> Option<usize> {
    let prefix = match chars.get(i)? {
        '?' | '&' => 1,
        '\\' => {
            let rest: String = chars.get(i + 1..i + 6)?.iter().collect();
            if rest.eq_ignore_ascii_case("u0026") {
                6
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let at = i + prefix;
    for name in PARAM_NAMES {
        let n = name.chars().count();
        if let Some(slice) = chars.get(at..at + n) {
            let word: String = slice.iter().collect();
            if word.eq_ignore_ascii_case(name) && chars.get(at + n) == Some(&'=') {
                return Some(prefix + n + 1);
            }
        }
    }
    None
}

fn redact_params(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < chars.len() {
        if let Some(len) = param_prefix_len(&chars, i) {
            let value_start = i + len;
            let mut j = value_start;
            while j < chars.len()
                && !matches!(chars[j], '&' | '#' | '\\' | '"')
                && !crate::js::is_js_whitespace(chars[j])
            {
                j += 1;
            }
            if j > value_start {
                out.extend(&chars[i..value_start]);
                out.push_str(REDACTED);
                i = j;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn redact_urls(value: &str) -> String {
    redact_params(&redact_userinfo(value))
}

fn is_set(value: &Value) -> bool {
    !matches!(value, Value::Null) && value != &Value::String(String::new())
}

pub fn redact_secrets(data: &Value) -> Value {
    let Value::Object(map) = data else {
        return data.clone();
    };
    let mut out = Map::new();
    for (key, value) in map {
        let redacted = match value {
            Value::String(s) => Value::String(if is_secret_name(key) && !s.is_empty() {
                REDACTED.into()
            } else {
                redact_urls(s)
            }),
            other => other.clone(),
        };
        out.insert(key.clone(), redacted);
    }
    Value::Object(out)
}

fn redact_field(field: &Value) -> Value {
    let Value::Object(f) = field else {
        return field.clone();
    };
    let Some(value) = f.get("value").filter(|v| is_set(v)) else {
        return field.clone();
    };
    let with_value = |v: Value| {
        let mut out = f.clone();
        out.insert("value".into(), v);
        Value::Object(out)
    };
    let private = matches!(f.get("privacy"), Some(Value::String(p)) if p != "normal");
    if private {
        return with_value(Value::String(REDACTED.into()));
    }
    let Value::String(text) = value else {
        return field.clone();
    };
    let name = match f.get("name") {
        None | Some(Value::Null) => String::new(),
        Some(n) => to_js_string(n),
    };
    if is_secret_name(&name) {
        return with_value(Value::String(REDACTED.into()));
    }
    with_value(Value::String(redact_urls(text)))
}

pub fn redact_provider(data: &Value) -> Value {
    match data {
        Value::Array(items) => Value::Array(items.iter().map(redact_provider).collect()),
        Value::Object(_) => {
            let Value::Object(mut out) = redact_secrets(data) else {
                return data.clone();
            };
            if let Some(Value::Array(fields)) = out.get("fields") {
                let mapped = fields.iter().map(redact_field).collect();
                out.insert("fields".into(), Value::Array(mapped));
            }
            if let Some(Value::Array(presets)) = out.get("presets") {
                let mapped = presets.iter().map(redact_provider).collect();
                out.insert("presets".into(), Value::Array(mapped));
            }
            Value::Object(out)
        }
        _ => data.clone(),
    }
}

pub fn has_redacted(data: &Value) -> bool {
    match data {
        Value::String(s) => s.contains(REDACTED),
        Value::Array(items) => items.iter().any(has_redacted),
        Value::Object(map) => map.values().any(has_redacted),
        _ => false,
    }
}

pub fn strict_equal(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(Value::Null), Some(Value::Null)) => true,
        (Some(Value::Bool(x)), Some(Value::Bool(y))) => x == y,
        (Some(Value::String(x)), Some(Value::String(y))) => x == y,
        (Some(Value::Number(x)), Some(Value::Number(y))) => x.as_f64() == y.as_f64(),
        _ => false,
    }
}

fn has_key(stored: &Value, key: &str) -> Result<bool> {
    match stored {
        Value::Object(m) => Ok(m.contains_key(key)),
        Value::Array(a) => Ok(key == "length" || key.parse::<usize>().is_ok_and(|i| i < a.len())),
        other => Err(Error::named(
            "TypeError",
            format!(
                "Cannot use 'in' operator to search for '{key}' in {}",
                to_js_string(other)
            ),
        )),
    }
}

pub fn restore_redacted(
    incoming: &Map<String, Value>,
    stored: &Value,
) -> Result<Map<String, Value>> {
    let mut out = Map::new();
    for (key, value) in incoming {
        if key != "fields" && has_redacted(value) {
            if !has_key(stored, key)? {
                return Err(Error::new(format!(
                    "'{key}' is redacted and has no stored value"
                )));
            }
            if let Some(v) = prop(stored, key) {
                out.insert(key.clone(), v.clone());
            }
        } else {
            out.insert(key.clone(), value.clone());
        }
    }
    if let Some(Value::Array(fields)) = incoming.get("fields") {
        let current: Vec<Value> = match prop(stored, "fields") {
            Some(Value::Array(a)) => a.clone(),
            _ => Vec::new(),
        };
        let mut restored = Vec::new();
        for field in fields {
            if !has_redacted(field) {
                restored.push(field.clone());
                continue;
            }
            let mut found = None;
            for c in &current {
                if strict_equal(read(c, "name")?, prop(field, "name")) {
                    found = Some(c);
                    break;
                }
            }
            let Some(m) = found else {
                let name = match prop(field, "name") {
                    None => "undefined".to_string(),
                    Some(n) => to_js_string(n),
                };
                return Err(Error::new(format!(
                    "Field '{name}' is redacted and has no stored value"
                )));
            };
            let mut merged = spread(field);
            match prop(m, "value") {
                Some(v) => {
                    merged.insert("value".into(), v.clone());
                }
                None => {
                    merged.shift_remove("value");
                }
            }
            restored.push(Value::Object(merged));
        }
        out.insert("fields".into(), Value::Array(restored));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn qs_returns_an_empty_string_when_nothing_is_set() {
        assert_eq!(
            Qs::new()
                .add("a", None)
                .add("b", Some(&Value::Null))
                .build(),
            ""
        );
    }

    #[test]
    fn qs_repeats_array_values_as_separate_parameters() {
        let q = Qs::new()
            .add("seriesIds", Some(&json!([1, 2])))
            .set("page", 3);
        assert_eq!(q.build(), "?seriesIds=1&seriesIds=2&page=3");
    }

    #[test]
    fn qs_keeps_false_and_zero() {
        assert_eq!(
            Qs::new().set("monitored", false).set("page", 0).build(),
            "?monitored=false&page=0"
        );
    }

    #[test]
    fn prune_drops_missing_but_keeps_null_and_false() {
        let out = prune(vec![
            ("a", None),
            ("b", Some(Value::Null)),
            ("c", Some(json!(false))),
        ]);
        assert_eq!(Value::Object(out), json!({"b": null, "c": false}));
    }

    #[test]
    fn summarize_series_flattens_the_statistics_block() {
        let s = summarize_series(&json!({
            "id": 7,
            "title": "Show",
            "year": 2020,
            "monitored": true,
            "overview": "long text",
            "images": [{}],
            "statistics": {"seasonCount": 3, "episodeFileCount": 20, "sizeOnDisk": 123}
        }))
        .unwrap();
        assert_eq!(s["id"], 7);
        assert_eq!(s["title"], "Show");
        assert_eq!(s["seasonCount"], 3);
        assert_eq!(s["sizeOnDisk"], 123);
        assert!(s.get("overview").is_none());
        assert!(s.get("images").is_none());
    }

    #[test]
    fn summarize_episode_lifts_the_series_title_and_drops_the_episode_file_object() {
        let e = summarize_episode(&json!({
            "id": 3,
            "seriesId": 7,
            "seasonNumber": 1,
            "episodeNumber": 2,
            "title": "Pilot",
            "hasFile": true,
            "episodeFileId": 44,
            "episodeFile": {"path": "/tv/x.mkv"},
            "series": {"id": 7, "title": "Show"}
        }))
        .unwrap();
        assert_eq!(e["id"], 3);
        assert_eq!(e["seriesTitle"], "Show");
        assert_eq!(e["episodeFileId"], 44);
        assert!(e.get("episodeFile").is_none());
    }

    #[test]
    fn summarize_release_flattens_quality_and_languages() {
        let r = summarize_release(&json!({
            "guid": "g",
            "title": "Show.S01E01",
            "indexerId": 2,
            "quality": {"quality": {"name": "WEBDL-1080p"}},
            "languages": [{"id": 1, "name": "English"}],
            "rejected": true,
            "rejections": ["size"]
        }))
        .unwrap();
        assert_eq!(r["guid"], "g");
        assert_eq!(r["quality"], "WEBDL-1080p");
        assert_eq!(r["languages"], json!(["English"]));
        assert_eq!(r["rejections"], json!(["size"]));
    }

    #[test]
    fn summarize_list_maps_paged_records_and_honours_detailed() {
        let paged =
            json!({"page": 1, "totalRecords": 1, "records": [{"id": 1, "seasonNumber": 2}]});
        let mapped = summarize_list(&paged, summarize_episode, false).unwrap();
        assert_eq!(mapped["totalRecords"], 1);
        assert_eq!(mapped["records"][0], json!({"id": 1, "seasonNumber": 2}));
        assert_eq!(
            summarize_list(&paged, summarize_episode, true).unwrap(),
            paged
        );
    }

    #[test]
    fn redact_secrets_masks_secret_looking_keys_and_credentials_inside_urls() {
        let out = redact_secrets(&json!({
            "apiKey": "k",
            "api_key": "k",
            "proxyPassword": "p",
            "authToken": "t",
            "clientSecret": "s",
            "password": "",
            "port": 8989,
            "authenticationMethod": "forms",
            "url": "http://a:b@host/path?token=abc&x=1"
        }));
        assert_eq!(
            out,
            json!({
                "apiKey": REDACTED,
                "api_key": REDACTED,
                "proxyPassword": REDACTED,
                "authToken": REDACTED,
                "clientSecret": REDACTED,
                "password": "",
                "port": 8989,
                "authenticationMethod": "forms",
                "url": format!("http://{REDACTED}@host/path?token={REDACTED}&x=1")
            })
        );
        assert_eq!(redact_secrets(&json!([1])), json!([1]));
        assert_eq!(redact_secrets(&json!("text")), json!("text"));
    }

    #[test]
    fn redact_provider_handles_arrays_presets_and_non_string_private_values() {
        let out = redact_provider(&json!([{
            "fields": [{"name": "pin", "value": 1234, "privacy": "password"}],
            "presets": [{"fields": [{"name": "apiKey", "value": "x"}]}]
        }]));
        assert_eq!(out[0]["fields"][0]["value"], REDACTED);
        assert_eq!(out[0]["presets"][0]["fields"][0]["value"], REDACTED);
    }

    #[test]
    fn has_redacted_finds_placeholders_at_any_depth() {
        assert!(has_redacted(
            &json!({"a": [{"b": format!("x{REDACTED}y")}]})
        ));
        assert!(!has_redacted(
            &json!({"a": [{"b": "********"}], "c": 1, "d": null})
        ));
    }

    #[test]
    fn restore_redacted_takes_top_level_values_and_fields_from_the_stored_object() {
        let incoming = obj(json!({
            "name": "n",
            "url": format!("http://{REDACTED}@h"),
            "fields": [{"name": "k", "value": REDACTED}]
        }));
        let stored = json!({"url": "http://a:b@h", "fields": [{"name": "k", "value": "real"}]});
        assert_eq!(
            Value::Object(restore_redacted(&incoming, &stored).unwrap()),
            json!({"name": "n", "url": "http://a:b@h", "fields": [{"name": "k", "value": "real"}]})
        );
        let missing = restore_redacted(&obj(json!({"url": REDACTED})), &json!({})).unwrap_err();
        assert!(missing.to_string().contains("no stored value"));
        let missing = restore_redacted(
            &obj(json!({"fields": [{"name": "k", "value": REDACTED}]})),
            &json!({}),
        )
        .unwrap_err();
        assert!(missing.to_string().contains("no stored value"));
    }
}
