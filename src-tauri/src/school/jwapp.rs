//! 移动教务（jwapp）成绩补充。
//!
//! 未评教时教务成绩页可能缺行，移动教务的 `termScore` 往往已经有分数。这里只在
//! 成绩查询缓存未命中时登录一次，把缺失的课程补进同一张表；任何一步失败都保持
//! 原成绩不变，不向界面报错。登录态不持久化，移动教务的令牌只在本次查询内使用。

use crate::identity::{accounts::Account, auth};
use crate::network::{AccessMode, Transport};
use serde_json::{json, Value};
use url::Url;

const LOGIN: &str = "https://org.xjtu.edu.cn/openplatform/oauth/authorize?appId=1370&redirectUri=http%3A%2F%2Fjwapp.xjtu.edu.cn%2Fapp%2Findex&responseType=code&scope=user_info&state=1234";
/// Must stay HTTPS: the platform drops the Authorization header on an HTTP hop.
const SCORES: &str = "https://jwapp.xjtu.edu.cn/api/biz/v410/score/termScore";

/// Extra grade rows in the same shape as `Query::Grades`. The caller merges
/// them by term + course name and ignores duplicates.
pub async fn extra_grades(account: &Account, visitor: &str) -> Result<Vec<Value>, String> {
    let password = account
        .password
        .as_ref()
        .ok_or("移动教务需要已保存的校园密码")?;
    // The mobile academic system is reachable directly; it does not need the
    // WebVPN mapping, which rejects this host.
    let (transport, page) = auth::service_login_landing(
        LOGIN,
        AccessMode::Direct,
        None,
        &account.username,
        &password.0,
        visitor,
    )
    .await?;
    let token = page
        .url
        .query_pairs()
        .find(|(key, _)| key == "token")
        .map(|(_, value)| value.into_owned())
        .filter(|value| !value.is_empty())
        .ok_or("移动教务登录未返回令牌")?;
    let url = Url::parse(SCORES).map_err(|_| "移动教务成绩地址无效")?;
    let response = transport
        .client
        .post(Transport::address(&url, AccessMode::Direct)?)
        .header("Authorization", token)
        .json(&json!({ "termCode": "*" }))
        .send()
        .await
        .map_err(|_| "移动教务成绩查询失败")?;
    if !response.status().is_success() {
        return Err(format!(
            "移动教务成绩查询失败（HTTP {}）",
            response.status().as_u16()
        ));
    }
    let body: Value = response.json().await.map_err(|_| "移动教务成绩格式无效")?;
    if body["code"].as_i64() != Some(200) {
        return Err("移动教务没有返回成绩".into());
    }
    let mut rows = Vec::new();
    let terms = body["data"]["termScoreList"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for term in terms {
        let term_code = term["termCode"].as_str().unwrap_or_default().trim();
        if term_code.is_empty() {
            continue;
        }
        for course in term["scoreList"].as_array().into_iter().flatten() {
            let row = row(course, term_code);
            if !row["name"].as_str().unwrap_or_default().is_empty() {
                rows.push(row);
            }
        }
    }
    Ok(rows)
}

fn row(course: &Value, term: &str) -> Value {
    let raw_name = course["courseName"].as_str().unwrap_or_default();
    let (name, code) = split_code(raw_name);
    let category = course["majorFlag"]
        .as_str()
        .or_else(|| course["examType"].as_str())
        .unwrap_or_default()
        .trim();
    json!({
        "id": format!("jwapp:{}", course["id"].as_str().unwrap_or_default()),
        "name": name,
        "code": code,
        "term": term,
        "credits": number(&course["coursePoint"]),
        "score": score_text(&course["score"]),
        "gpa": number(&course["gpa"]),
        "category": category,
        "passed": course["passFlag"].as_bool(),
    })
}

/// `操作系统(COMP3015)` → (`操作系统`, `COMP3015`). Only a suffix in ASCII
/// brackets is treated as the course code; anything else stays in the name.
fn split_code(name: &str) -> (String, String) {
    let trimmed = name.trim();
    for (open, close) in [('(', ')'), ('（', '）')] {
        if let Some(start) = trimmed.rfind(open) {
            if trimmed.ends_with(close) {
                let inner = &trimmed[start + open.len_utf8()..trimmed.len() - close.len_utf8()];
                if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_alphanumeric()) {
                    return (trimmed[..start].trim().to_string(), inner.to_string());
                }
            }
        }
    }
    (trimmed.to_string(), String::new())
}

fn number(value: &Value) -> Value {
    match value {
        Value::Number(number) => Value::Number(number.clone()),
        Value::String(text) => text
            .trim()
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn score_text(value: &Value) -> String {
    if let Some(text) = value.as_str() {
        return text.trim().to_string();
    }
    if let Some(number) = value.as_f64() {
        if number.fract() == 0.0 {
            return format!("{}", number as i64);
        }
        return format!("{number}");
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_a_trailing_course_code() {
        assert_eq!(
            split_code("操作系统(COMP3015)"),
            ("操作系统".into(), "COMP3015".into())
        );
        assert_eq!(
            split_code(" 高等数学（MATH1001） "),
            ("高等数学".into(), "MATH1001".into())
        );
        assert_eq!(
            split_code("大学物理(上)"),
            ("大学物理(上)".into(), String::new())
        );
        assert_eq!(split_code("数据结构"), ("数据结构".into(), String::new()));
    }

    #[test]
    fn maps_a_score_row_without_inventing_fields() {
        let row = row(
            &json!({
                "id": "abc",
                "courseName": "操作系统(COMP3015)",
                "score": 96,
                "passFlag": true,
                "coursePoint": "3.0",
                "examType": "考试",
                "majorFlag": "主修",
                "gpa": 4.5
            }),
            "2026-2027-1",
        );
        assert_eq!(row["id"], "jwapp:abc");
        assert_eq!(row["name"], "操作系统");
        assert_eq!(row["code"], "COMP3015");
        assert_eq!(row["credits"], 3.0);
        assert_eq!(row["score"], "96");
        assert_eq!(row["gpa"], 4.5);
        assert_eq!(row["category"], "主修");
        assert_eq!(row["passed"], true);
        assert_eq!(row["term"], "2026-2027-1");
    }

    #[test]
    fn keeps_text_scores_and_missing_gpa() {
        let row = row(
            &json!({"courseName": "体育", "score": "优秀", "passFlag": null}),
            "2026-2027-1",
        );
        assert_eq!(row["score"], "优秀");
        assert!(row["gpa"].is_null());
        assert!(row["passed"].is_null());
        assert_eq!(row["credits"], Value::Null);
    }
}
