//! Only the main window can prepare or confirm a reservation. The map cannot
//! create a draft. The second click consumes the exact draft, even on failure.
use super::{require_school_feature, run_school_query};
use crate::{
    school::{library_booking as library, Query},
    AppState,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, WebviewWindow};
use tokio::sync::Mutex;

#[derive(Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Intent {
    Seat {
        floor: String,
        area: String,
        seat: String,
    },
    Action {
        kind: String,
        #[serde(rename = "reserveId")]
        reserve_id: String,
    },
}

#[derive(Default)]
pub(crate) struct Desk(Mutex<Option<Draft>>);

struct Draft {
    id: String,
    generation: u64,
    when: Instant,
    intent: Intent,
    review: Value,
}

fn review(intent: &Intent, ticket: &Value, room: Option<&Value>) -> Result<Value, String> {
    match intent {
        Intent::Seat { floor, area, seat } => {
            let data = room.ok_or("未读取到选座分区")?;
            let name = data["areaName"]
                .as_str()
                .filter(|n| !n.is_empty())
                .ok_or("学校未返回该分区名称")?;
            if data["floor"] != *floor
                || data["area"] != *area
                || !library::valid_seat(seat)
                || !data["seats"]
                    .as_array()
                    .is_some_and(|rows| rows.iter().any(|r| r["id"] == *seat && r["free"] == true))
            {
                return Err("该座位已不可用，请刷新后重选".into());
            }
            let change = !ticket.is_null();
            if change && ticket["area"] == name && ticket["seat"] == *seat {
                return Err("这已经是当前预约的座位".into());
            }
            Ok(
                json!({"action":if change {"change"} else {"book"},"label":if change {"换座"} else {"预约"},
                "floor":floor,"area":area,"areaName":name,"seat":seat,"reservation":ticket}),
            )
        }
        Intent::Action { kind, reserve_id } => {
            let action = ticket["actions"]
                .as_array()
                .and_then(|list| list.iter().find(|a| a["kind"] == *kind));
            if !library::valid_reserve_id(reserve_id)
                || ticket["reserveId"] != *reserve_id
                || action.is_none()
            {
                return Err("当前预约已变化或学校未开放此操作，请刷新后重试".into());
            }
            Ok(json!({"action":kind,"label":action.unwrap()["label"],"reservation":ticket}))
        }
    }
}

async fn read_review(app: &AppHandle, intent: &Intent) -> Result<Value, String> {
    let mine = run_school_query(app, Query::LibraryReservations, None, true).await?;
    let ticket = mine.get("reservation").ok_or("无法核实当前图书馆预约")?;
    let room = match intent {
        Intent::Seat { floor, area, .. } => Some(
            run_school_query(
                app,
                Query::LibraryBookingSeats {
                    floor: floor.clone(),
                    area: area.clone(),
                },
                None,
                true,
            )
            .await?,
        ),
        Intent::Action { .. } => None,
    };
    review(intent, ticket, room.as_ref())
}

#[tauri::command]
pub(crate) async fn library_prepare(
    window: WebviewWindow,
    app: AppHandle,
    intent: Intent,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let desk = app.state::<Desk>();
    let mut slot = desk.0.lock().await;
    *slot = None;
    let state = app.state::<AppState>();
    let snapshot = state.login().snapshot().await?;
    let review = read_review(&app, &intent).await?;
    state.login().ensure_current(&snapshot).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let answer = json!({"previewId":id,"review":review});
    *slot = Some(Draft {
        id,
        generation: snapshot.generation,
        when: Instant::now(),
        intent,
        review,
    });
    Ok(answer)
}

fn take_draft(
    slot: &mut Option<Draft>,
    id: &str,
    generation: u64,
    confirm: bool,
) -> Result<Draft, String> {
    if !confirm || !slot.as_ref().is_some_and(|d| d.id == id) {
        return Err("请先预览并确认本次图书馆操作".into());
    }
    slot.take()
        .filter(|draft| {
            draft.generation == generation && draft.when.elapsed() < Duration::from_secs(120)
        })
        .ok_or_else(|| "预约预览已失效，请重新核对".into())
}

#[tauri::command]
pub(crate) async fn library_confirm(
    window: WebviewWindow,
    app: AppHandle,
    preview_id: String,
    confirm: bool,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let state = app.state::<AppState>();
    let desk = app.state::<Desk>();
    let mut slot = desk.0.lock().await;
    let snapshot = state.login().snapshot().await?;
    let draft = take_draft(&mut slot, &preview_id, snapshot.generation, confirm)?;
    let latest = read_review(&app, &draft.intent).await?;
    if latest != draft.review {
        return Err("当前预约或座位信息已变化，请重新预览".into());
    }
    let _lock = state.school_lock.lock().await;
    require_school_feature(&app, "library")?;
    state.login().ensure_current(&snapshot).await?;
    let current = state.login().snapshot().await?;
    if current.generation != draft.generation {
        return Err("校园账号已切换，请重新预览".into());
    }
    let account = &current.account;
    let result = match draft.intent {
        Intent::Seat { seat, area, .. } if latest["action"] == "book" => {
            library::book(account, &seat, &area, true).await
        }
        Intent::Seat { seat, area, .. } => library::change(account, &seat, &area, true).await,
        Intent::Action { kind, reserve_id } => {
            library::action(account, &kind, &reserve_id, true).await
        }
    };
    state.login().ensure_current(&current).await?;
    let result = result.map_err(library::readable)?;
    if latest.get("areaName").is_some()
        && (result["reservation"]["area"] != latest["areaName"]
            || result["reservation"]["seat"] != latest["seat"])
    {
        return Err("学校回读的分区或座号与目标不一致，请核对我的预约".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn seat() -> Intent {
        Intent::Seat {
            floor: "f".into(),
            area: "a".into(),
            seat: "001".into(),
        }
    }
    #[test]
    fn area_and_original_code_must_match_and_be_free() {
        let mut room =
            json!({"area":"a","floor":"f","areaName":"甲","seats":[{"id":"001","free":true}]});
        let run = |r: &Value| review(&seat(), &Value::Null, Some(r));
        assert_eq!(run(&room).unwrap()["action"], "book");
        assert_eq!(
            review(&seat(), &json!({"area":"乙","seat":"001"}), Some(&room)).unwrap()["action"],
            "change"
        );
        room["area"] = json!("b");
        assert!(run(&room).is_err());
        room["area"] = json!("a");
        room["seats"][0]["id"] = json!("1");
        assert!(run(&room).is_err());
        room["seats"][0] = json!({"id":"001","free":false});
        assert!(run(&room).is_err());
    }
    #[test]
    fn confirmation_is_explicit_single_use_and_account_bound() {
        let pending = || {
            Some(Draft {
                id: "test".into(),
                generation: 2,
                when: Instant::now(),
                intent: seat(),
                review: Value::Null,
            })
        };
        let mut slot = pending();
        assert!(take_draft(&mut slot, "test", 2, false).is_err());
        assert!(take_draft(&mut slot, "other", 2, true).is_err());
        assert!(take_draft(&mut slot, "test", 2, true).is_ok());
        assert!(take_draft(&mut slot, "test", 2, true).is_err());
        assert!(take_draft(&mut pending(), "test", 3, true).is_err());
        let mut old = pending();
        old.as_mut().unwrap().when -= Duration::from_secs(130);
        assert!(take_draft(&mut old, "test", 2, true).is_err());
    }
}
