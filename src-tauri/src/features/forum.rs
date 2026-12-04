//! 社区帖子中心：读取 ApiHub 的公开外链接口（标题、摘要、原帖链接）。
//!
//! 这些接口不需要社区登录，所以这里不读 accessToken，也不带 Authorization。
//! 仍然走三级入口（校内直连 → WebVPN → 云），复用社区的客户端与错误约定。

use std::time::Duration;

use reqwest::Method;
use reqwest::StatusCode;
use serde_json::Value;
use tauri::{AppHandle, State, WebviewWindow};

const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_QUERY_CHARS: usize = 120;

/// ApiHub 的成功响应统一包在 `{"code":200,"data":...}` 里。
fn payload(value: Value) -> Value {
    match value {
        Value::Object(mut map) => {
            if map.get("data").is_some_and(|data| !data.is_null()) {
                map.remove("data").unwrap_or(Value::Null)
            } else {
                Value::Object(map)
            }
        }
        other => other,
    }
}

fn response_error(status: StatusCode, value: &Value) -> String {
    let reason = value
        .get("message")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(|text| text.chars().take(200).collect::<String>());
    match status {
        StatusCode::NOT_FOUND => "没有找到这条帖子".into(),
        other => match reason {
            Some(reason) => reason,
            None => format!("社区服务请求失败（HTTP {}）", other.as_u16()),
        },
    }
}

fn push_query(
    query: &mut Vec<(&'static str, String)>,
    key: &'static str,
    raw: &str,
) -> Result<(), String> {
    let value = raw.trim();
    if value.chars().count() > MAX_QUERY_CHARS {
        return Err("搜索词过长".into());
    }
    if !value.is_empty() {
        query.push((key, value.to_string()));
    }
    Ok(())
}

/// 只接受页面上已有的三种排序，其余按最后活动时间。
/// `mode` 目前只有 `semantic`；不传或 `keyword` 时保持原来的关键词搜索。
fn list_query(
    category: Option<String>,
    tag: Option<String>,
    keyword: Option<String>,
    sort: Option<String>,
    mode: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<Vec<(&'static str, String)>, String> {
    let mut query = Vec::with_capacity(7);
    if let Some(category) = category {
        push_query(&mut query, "category", &category)?;
    }
    if let Some(tag) = tag {
        push_query(&mut query, "tag", &tag)?;
    }
    if let Some(keyword) = keyword {
        push_query(&mut query, "q", &keyword)?;
    }
    let sort = sort.unwrap_or_default();
    if !sort.trim().is_empty() {
        if !matches!(sort.trim(), "active" | "latest" | "hot") {
            return Err("排序方式无效".into());
        }
        query.push(("sort", sort.trim().to_string()));
    }
    let mode = mode.unwrap_or_default();
    if !mode.trim().is_empty() {
        match mode.trim() {
            "semantic" => query.push(("mode", "semantic".to_string())),
            "keyword" => {}
            _ => return Err("搜索模式无效".into()),
        }
    }
    query.push(("limit", limit.unwrap_or(20).clamp(1, 50).to_string()));
    query.push(("offset", offset.unwrap_or(0).to_string()));
    Ok(query)
}

async fn get(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    path: &str,
    query: &[(&str, String)],
) -> Result<Value, String> {
    let endpoints = crate::features::community_auth::endpoint_chain(app, state).await;
    let (status, value) =
        crate::features::community_auth::send_on_chain(&endpoints, true, true, |endpoint| {
            let builder = crate::features::community_auth::client_with(TIMEOUT, endpoint)?
                .request(Method::GET, endpoint.url(path))
                .header(reqwest::header::ACCEPT, "application/json");
            let builder = if query.is_empty() {
                builder
            } else {
                builder.query(query)
            };
            Ok(builder)
        })
        .await?;
    if status.is_success() {
        return Ok(payload(value));
    }
    Err(response_error(status, &value))
}

fn topic_id(raw: &str) -> Result<i64, String> {
    let value = raw.trim().parse::<i64>().map_err(|_| "帖子编号无效")?;
    if value <= 0 {
        return Err("帖子编号无效".into());
    }
    Ok(value)
}

// A command's arguments come from the invoke payload, so the list is long by
// design rather than a function that grew too many parameters.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub(crate) async fn forum_posts(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    category: Option<String>,
    tag: Option<String>,
    q: Option<String>,
    sort: Option<String>,
    mode: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let query = list_query(category, tag, q, sort, mode, limit, offset)?;
    get(&app, &state, "/api/forum/posts", &query).await
}

#[tauri::command]
pub(crate) async fn forum_post(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    id: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let id = topic_id(&id)?;
    get(&app, &state, &format!("/api/forum/posts/{id}"), &[]).await
}

#[tauri::command]
pub(crate) async fn forum_meta(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    category: Option<String>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let mut query = Vec::new();
    if let Some(category) = category {
        push_query(&mut query, "category", &category)?;
    }
    get(&app, &state, "/api/forum/meta", &query).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn payload_unwraps_data() {
        assert_eq!(
            payload(json!({"code": 200, "data": {"a": 1}})),
            json!({"a": 1})
        );
        assert_eq!(
            payload(json!({"code": 200, "data": null})),
            json!({"code": 200, "data": null})
        );
    }

    #[test]
    fn list_query_clamps_and_validates() {
        let query = list_query(
            None,
            None,
            Some(" 选课 ".into()),
            Some("hot".into()),
            None,
            Some(999),
            None,
        )
        .unwrap();
        assert!(query.contains(&("q", "选课".to_string())));
        assert!(query.contains(&("limit", "50".to_string())));
        assert!(query.contains(&("offset", "0".to_string())));
        assert!(query.contains(&("sort", "hot".to_string())));
        assert!(list_query(None, None, None, Some("weird".into()), None, None, None).is_err());
        assert!(list_query(None, None, Some("x".repeat(121)), None, None, None, None).is_err());
    }

    #[test]
    fn list_query_accepts_semantic_mode() {
        let query = list_query(
            None,
            None,
            Some("宿舍".into()),
            None,
            Some("semantic".into()),
            None,
            None,
        )
        .unwrap();
        assert!(query.contains(&("mode", "semantic".to_string())));
        // keyword 等于默认行为，不必显式发送。
        let keyword = list_query(
            None,
            None,
            Some("宿舍".into()),
            None,
            Some("keyword".into()),
            None,
            None,
        )
        .unwrap();
        assert!(!keyword.iter().any(|(key, _)| *key == "mode"));
        assert!(list_query(None, None, None, None, Some("fuzzy".into()), None, None).is_err());
    }

    #[test]
    fn topic_id_rejects_paths() {
        assert_eq!(topic_id(" 15664 "), Ok(15664));
        assert!(topic_id("0").is_err());
        assert!(topic_id("../x").is_err());
    }

    #[test]
    fn not_found_has_its_own_message() {
        assert_eq!(
            response_error(StatusCode::NOT_FOUND, &json!({})),
            "没有找到这条帖子"
        );
        assert!(response_error(
            StatusCode::SERVICE_UNAVAILABLE,
            &json!({"message": "维护中"})
        )
        .contains("维护中"));
    }
}
