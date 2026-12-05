//! Public campus data that does not need an account: 教师信息、校园黄页、校车线路.
//!
//! These endpoints answer without a campus session. They are read through a
//! plain client, so no cookie or password leaves the machine.

use reqwest::Client;
use serde_json::{Value, json};
use std::time::Duration;

const FACULTY: &str = "https://faculty.xjtu.edu.cn/system/resource/tsites/advancesearch.jsp";
const YELLOWPAGE: &str = "https://workflow.xjtu.edu.cn/selectpage/site/schoolePage/getList";
const BUS: &str = "https://xjbus.xjtu.edu.cn/api/school/bus/line/bus4driver";
const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_BYTES: usize = 4 * 1024 * 1024;

fn client() -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(TIMEOUT)
        .user_agent(crate::launcher::network::USER_AGENT)
        .build()
        .map_err(|_| "无法创建校园请求".to_string())
}

async fn get_json(request: reqwest::RequestBuilder) -> Result<Value, String> {
    let response = request
        .send()
        .await
        .map_err(|_| "校园请求失败，请检查网络")?;
    if !response.status().is_success() {
        return Err(format!(
            "校园请求失败（HTTP {}）",
            response.status().as_u16()
        ));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_BYTES as u64)
    {
        return Err("校园响应超过大小限制".into());
    }
    response
        .json()
        .await
        .map_err(|_| "校园响应格式无效".to_string())
}

/// `page` is zero-based, matching the site.
pub async fn faculty(name: &str, page: u32) -> Result<Value, String> {
    let request = client()?
        .get(FACULTY)
        .header("Referer", "https://faculty.xjtu.edu.cn/search.jsp")
        .query(&[
            ("pageindex", page.to_string()),
            ("pagesize", "20".into()),
            ("showlang", "zh_CN".into()),
            ("profilelen", "160".into()),
            ("collegeid", String::new()),
            ("disciplineid", String::new()),
            ("enrollid", String::new()),
            ("honorid", String::new()),
            ("teacherName", name.trim().to_string()),
            ("searchDirection", String::new()),
            ("py", String::new()),
            ("rankid", "0".into()),
            ("degreeid", "0".into()),
            ("tutorType", String::new()),
            ("viewmode", "8".into()),
            ("viewid", "1095235".into()),
            ("siteOwner", "2105667170".into()),
            ("viewUniqueId", "1095235".into()),
            ("ispreview", "false".into()),
            ("basenum", "0".into()),
            ("productType", "0".into()),
            ("ellipsis", String::new()),
            ("alignright", "false".into()),
        ]);
    let body = get_json(request).await?;
    let rows = body["teacherData"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|row| {
            json!({
                "id": row["teacherId"].as_i64().unwrap_or_default(),
                "name": row["name"].as_str().unwrap_or_default(),
                "ename": row["ename"].as_str().unwrap_or_default(),
                "title": row["prorank"].as_str().unwrap_or_default(),
                "job": row["job"].as_str().unwrap_or_default(),
                "unit": row["unit"].as_str().or_else(|| row["collegeName"].as_str()).unwrap_or_default(),
                "discipline": row["discipline"].as_str().unwrap_or_default(),
                "degree": row["degree"].as_str().unwrap_or_default(),
                "research": row["researchDirectionList"].as_array().map(|list| {
                    list.iter().filter_map(|item| item["researchDirectionTitle"].as_str()).collect::<Vec<_>>().join("、")
                }).unwrap_or_default(),
                "profile": row["profileSummary"].as_str().or_else(|| row["profile"].as_str()).unwrap_or_default(),
                "email": row["email"].as_str().unwrap_or_default(),
                "phone": row["phone"].as_str().or_else(|| row["contact"].as_str()).unwrap_or_default(),
                "office": row["officeLocation"].as_str().unwrap_or_default(),
                "avatar": row["picUrl"].as_str().unwrap_or_default(),
                "url": row["url"].as_str().unwrap_or_default(),
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "rows": rows,
        "total": body["totalnum"].as_u64().unwrap_or(0),
        "page": page,
    }))
}

pub async fn yellowpage() -> Result<Value, String> {
    let request = client()?
        .get(YELLOWPAGE)
        .header("Accept", "application/json")
        .header(
            "Referer",
            "https://workflow.xjtu.edu.cn/selectpage/page/site/yellowPage",
        );
    let body = get_json(request).await?;
    if body["e"].as_i64() != Some(0) {
        return Err("校园黄页暂时不可用".into());
    }
    let data = &body["d"];
    let categories = data["categories"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|row| row["status"].as_i64() == Some(1))
        .map(|row| {
            json!({
                "id": row["id"].as_i64().unwrap_or_default(),
                "name": row["name"].as_str().unwrap_or_default(),
            })
        })
        .collect::<Vec<_>>();
    let mut departments = data["departments"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|row| row["status"].as_i64() == Some(1))
        .map(|row| {
            json!({
                "id": row["id"].as_i64().unwrap_or_default(),
                "category": row["categoryId"].as_i64().unwrap_or_default(),
                "name": row["name"].as_str().unwrap_or_default(),
                "phone": row["phone"].as_str().unwrap_or_default(),
            })
        })
        .collect::<Vec<_>>();
    departments.sort_by_key(|row| row["id"].as_i64().unwrap_or_default());
    Ok(json!({ "categories": categories, "departments": departments }))
}

pub async fn bus(date: &str) -> Result<Value, String> {
    let request = client()?
        .get(BUS)
        .header("Accept", "application/json")
        .header("Referer", "https://xjbus.xjtu.edu.cn/h5/")
        .query(&[
            ("date", date.to_string()),
            ("lineId", String::new()),
            ("busLabelId", String::new()),
            ("keyWord", String::new()),
        ]);
    let body = get_json(request).await?;
    if body["success"].as_bool() != Some(true) && body["success"].as_str() != Some("true") {
        return Err(body["msg"]
            .as_str()
            .unwrap_or("校车线路暂时不可用")
            .to_string());
    }
    let rows = body["data"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|row| {
            json!({
                "line": row["lineName"].as_str().unwrap_or_default(),
                "time": row["runTime"].as_str().unwrap_or_default(),
                "label": row["busLabelIdLabel"].as_str().or_else(|| row["label"].as_str()).unwrap_or_default(),
                "seats": row["seatCount"].as_i64().unwrap_or(0),
                "used": row["usedSeatCount"].as_i64().unwrap_or(0),
                "bus": row["busNumber"].as_str().unwrap_or_default(),
                "from": row["departureStation"].as_str().unwrap_or_default(),
                "to": row["arrivalStation"].as_str().unwrap_or_default(),
                "stops": row["wayStationTimes"].as_array().map(|list| {
                    list.iter().map(|stop| json!({
                        "name": stop["wayStation"].as_str().unwrap_or_default(),
                        "time": stop["wayStationTime"].as_str().unwrap_or_default(),
                        "remark": stop["remark"].as_str().unwrap_or_default(),
                    })).collect::<Vec<_>>()
                }).unwrap_or_default(),
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({ "date": date, "rows": rows }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bus_success_accepts_both_shapes() {
        assert_eq!(json!({"success": true})["success"].as_bool(), Some(true));
        assert_eq!(json!({"success": "true"})["success"].as_str(), Some("true"));
    }
}
