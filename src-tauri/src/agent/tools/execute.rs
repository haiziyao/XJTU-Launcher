use super::args::*;
use super::{Kind, ToolDef, OUTPUT_LIMIT};
use crate::{mcp, school};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use tauri::{AppHandle, Manager};

pub(super) fn truncate(mut text: String) -> String {
    if text.chars().count() <= OUTPUT_LIMIT {
        return text;
    }
    let cut: String = text.chars().take(OUTPUT_LIMIT).collect();
    text = format!("{cut}\n…输出过长，已截断");
    text
}

pub(super) fn render_mcp(value: Value) -> String {
    if let Some(items) = value.get("content").and_then(Value::as_array) {
        let texts: Vec<String> = items
            .iter()
            .filter_map(|item| item.get("text").and_then(Value::as_str))
            .map(str::to_string)
            .collect();
        if !texts.is_empty() {
            return truncate(texts.join("\n"));
        }
    }
    truncate(value.to_string())
}

impl ToolDef {
    pub async fn call(&self, app: &AppHandle, args: Value) -> Result<String, String> {
        match &self.kind {
            Kind::Campus(name) => match *name {
                "campus_timetable" => match action_of(&args, "current").as_str() {
                    "current" => {
                        let timetable = crate::run_timetable(app).await?;
                        Ok(truncate(
                            serde_json::to_string(&timetable).map_err(|_| "无法序列化课表")?,
                        ))
                    }
                    "customizations" => {
                        let data = crate::timetable_customizations(app, text(&args, "semester"))?;
                        Ok(truncate(
                            serde_json::to_string_pretty(&data)
                                .map_err(|_| "无法序列化课表修改记录")?,
                        ))
                    }
                    other => Err(invalid_action(
                        "campus_timetable",
                        other,
                        "current、customizations",
                    )),
                },
                "campus_timetable_edit" => {
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let data =
                        crate::apply_timetable_edit(app, timetable_request(&args)?, confirm)?;
                    Ok(truncate(
                        serde_json::to_string_pretty(&data)
                            .map_err(|_| "无法序列化课表修改结果")?,
                    ))
                }
                "campus_leave_apply" => {
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let request = school::leave::Apply {
                        leave_type: required(&args, "leaveType")?,
                        start_time: required(&args, "startTime")?,
                        end_time: required(&args, "endTime")?,
                        reason: required(&args, "reason")?,
                        destination: text(&args, "destination"),
                        contact_phone: text(&args, "contactPhone"),
                        evidence: Vec::new(),
                    };
                    crate::leave_apply_inner(app, request, confirm)
                        .await
                        .map(|value| truncate(value.to_string()))
                }
                "campus_leave_withdraw" | "campus_leave_cancel" => {
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let id = required(&args, "id")?;
                    if *name == "campus_leave_withdraw" {
                        crate::leave_withdraw_inner(app, id, confirm)
                            .await
                            .map(|value| truncate(value.to_string()))
                    } else {
                        crate::leave_cancel_inner(app, id, confirm)
                            .await
                            .map(|value| truncate(value.to_string()))
                    }
                }
                "campus_library_book" | "campus_library_change" | "campus_library_action" => {
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let seat = text(&args, "seat").unwrap_or_default();
                    let area = text(&args, "area").unwrap_or_default();
                    let reserve = text(&args, "reserveId").unwrap_or_default();
                    let kind = if *name == "campus_library_book" {
                        "book"
                    } else if *name == "campus_library_change" {
                        "change"
                    } else {
                        "action"
                    };
                    crate::library_write(app, kind, seat, area, reserve, confirm)
                        .await
                        .map(|value| truncate(value.to_string()))
                }
                "campus_venue_book" => {
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let venue = args
                        .get("venue")
                        .and_then(Value::as_u64)
                        .ok_or_else(|| "缺少有效的场馆编号 venue".to_string())?;
                    let stocks = args
                        .get("stocks")
                        .and_then(Value::as_array)
                        .map(|items| items.iter().filter_map(Value::as_u64).collect::<Vec<_>>())
                        .unwrap_or_default();
                    let captcha = text(&args, "captcha").unwrap_or_default();
                    crate::venue_book_inner(app, venue, stocks, captcha, confirm)
                        .await
                        .map(|value| truncate(value.to_string()))
                }
                "campus_fitness_appoint" | "campus_fitness_cancel" => {
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let class_id = required(&args, "classId")?;
                    let class_time = required(&args, "classTime")?;
                    let location_id = required(&args, "locationId")?;
                    if *name == "campus_fitness_appoint" {
                        crate::fitness_appoint_inner(
                            app,
                            class_id,
                            class_time,
                            location_id,
                            confirm,
                        )
                        .await
                        .map(|value| truncate(value.to_string()))
                    } else {
                        crate::fitness_cancel_inner(app, class_id, class_time, location_id, confirm)
                            .await
                            .map(|value| truncate(value.to_string()))
                    }
                }
                "campus_evaluation" => match action_of(&args, "list").as_str() {
                    "preview" => {
                        let request = school::evaluation::Prepare {
                            ids: strings(&args, "ids")?,
                            rank: args
                                .get("rank")
                                .and_then(Value::as_u64)
                                .unwrap_or(2)
                                .clamp(1, 5) as u8,
                            comment: text(&args, "comment").unwrap_or_default(),
                            overrides: BTreeMap::new(),
                            comments: comments(&args)?,
                        };
                        let data = crate::prepare_evaluations(app, request).await?;
                        Ok(truncate(
                            serde_json::to_string_pretty(&data)
                                .map_err(|_| "无法序列化评教预览")?,
                        ))
                    }
                    "list" => {
                        let query = query_for(name, &args)?;
                        let data = crate::run_school_query(app, query, None, true).await?;
                        Ok(truncate(
                            serde_json::to_string(&data).map_err(|_| "无法序列化查询结果")?,
                        ))
                    }
                    other => Err(invalid_action("campus_evaluation", other, "list、preview")),
                },
                "campus_evaluations_submit" => {
                    let preview_id = required(&args, "previewId")?;
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    if !confirm {
                        return Ok(truncate(
                            serde_json::json!({
                                "confirmRequired": true,
                                "previewId": preview_id,
                                "message": "尚未提交。请把预览中的课程、评分和评语如实告知用户；用户明确要求提交后，再带 confirm=true 调用。",
                            })
                            .to_string(),
                        ));
                    }
                    let data = crate::submit_evaluations(app, preview_id).await?;
                    Ok(truncate(
                        serde_json::to_string_pretty(&data).map_err(|_| "无法序列化评教结果")?,
                    ))
                }
                "campus_lms_drive" => {
                    let state = app.state::<crate::AppState>();
                    let action = action_of(&args, "list");
                    let result = match action.as_str() {
                        "list" => {
                            let query = crate::features::lms_drive::DriveListQuery {
                                parent_id: args.get("parentId").and_then(Value::as_u64),
                                keyword: text(&args, "keyword"),
                                kind: text(&args, "kind"),
                                page: args
                                    .get("page")
                                    .and_then(Value::as_u64)
                                    .map(|value| value as u32),
                                page_size: args
                                    .get("pageSize")
                                    .and_then(Value::as_u64)
                                    .map(|value| value as u32),
                                sort: text(&args, "sort"),
                                reverse: args.get("reverse").and_then(Value::as_bool),
                            };
                            let page =
                                crate::features::lms_drive::list_inner(app, &state, query).await?;
                            serde_json::to_value(page)
                                .map_err(|_| "无法序列化网盘列表".to_string())?
                        }
                        "storage" => crate::features::lms_drive::storage_inner(app, &state).await?,
                        "limits" => crate::features::lms_drive::limits_inner(app, &state).await?,
                        "references" => {
                            let upload = id(&args, "uploadId")?;
                            crate::features::lms_drive::references_inner(app, &state, upload)
                                .await?
                        }
                        "webdav" => serde_json::to_value(
                            crate::features::lms_drive::webdav::status_snapshot(),
                        )
                        .map_err(|_| "无法序列化 WebDAV 状态".to_string())?,
                        other => {
                            return Err(invalid_action(
                                "campus_lms_drive",
                                other,
                                "list、storage、limits、references、webdav",
                            ))
                        }
                    };
                    Ok(truncate(
                        json!({ "action": action, "result": result }).to_string(),
                    ))
                }
                "campus_lms_drive_download" => {
                    let state = app.state::<crate::AppState>();
                    let upload = id(&args, "uploadId")?;
                    let name = required(&args, "name")?;
                    let chunked = args
                        .get("chunked")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let parent = args.get("parentId").and_then(Value::as_u64);
                    let data = crate::features::lms_drive::download_inner(
                        app, &state, upload, &name, chunked, parent,
                    )
                    .await?;
                    Ok(truncate(
                        serde_json::to_string_pretty(&data).map_err(|_| "无法序列化下载结果")?,
                    ))
                }
                "campus_lms_drive_edit" => {
                    let state = app.state::<crate::AppState>();
                    let action = required(&args, "action")?;
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let parent = args.get("parentId").and_then(Value::as_u64);
                    let chunked = args
                        .get("chunked")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    match action.as_str() {
                        "upload" => {
                            let path = required(&args, "path")?;
                            let info = crate::features::lms_drive::probe_inner(app, &path)?;
                            if !confirm {
                                return Ok(truncate(
                                    json!({
                                        "confirmRequired": true,
                                        "action": "upload",
                                        "parentId": parent.unwrap_or(0),
                                        "file": serde_json::to_value(info)
                                            .map_err(|_| "无法序列化文件信息")?,
                                        "message": "尚未上传。请把文件名、大小和是否分片告知用户；用户明确要求上传后再带 confirm=true 调用。"
                                    })
                                    .to_string(),
                                ));
                            }
                            let data = crate::features::lms_drive::upload_inner(
                                app, &state, parent, &path,
                            )
                            .await?;
                            Ok(truncate(
                                serde_json::to_string_pretty(&data)
                                    .map_err(|_| "无法序列化上传结果")?,
                            ))
                        }
                        "mkdir" => {
                            let name = required(&args, "name")?;
                            if !confirm {
                                return Ok(truncate(
                                    json!({
                                        "confirmRequired": true,
                                        "action": "mkdir",
                                        "parentId": parent.unwrap_or(0),
                                        "name": name,
                                        "message": "尚未新建。请向用户复述文件夹名称；用户明确要求后再带 confirm=true 调用。"
                                    })
                                    .to_string(),
                                ));
                            }
                            let data = crate::features::lms_drive::create_folder_inner(
                                app, &state, parent, &name,
                            )
                            .await?;
                            Ok(truncate(
                                serde_json::to_string_pretty(&data)
                                    .map_err(|_| "无法序列化新建结果")?,
                            ))
                        }
                        "rename" => {
                            let upload = id(&args, "uploadId")?;
                            let name = required(&args, "name")?;
                            if chunked {
                                return Err("分片文件暂不支持重命名，请下载后重新上传".into());
                            }
                            if !confirm {
                                return Ok(truncate(
                                    json!({
                                        "confirmRequired": true,
                                        "action": "rename",
                                        "uploadId": upload,
                                        "name": name,
                                        "message": "尚未重命名。请向用户复述旧名称与新名称；用户明确要求后再带 confirm=true 调用。"
                                    })
                                    .to_string(),
                                ));
                            }
                            let data = crate::features::lms_drive::rename_inner(
                                app, &state, upload, &name, false,
                            )
                            .await?;
                            Ok(truncate(
                                serde_json::to_string_pretty(&data)
                                    .map_err(|_| "无法序列化重命名结果")?,
                            ))
                        }
                        "delete" => {
                            let upload = id(&args, "uploadId")?;
                            let name = text(&args, "name");
                            if !confirm {
                                return Ok(truncate(
                                    json!({
                                        "confirmRequired": true,
                                        "action": "delete",
                                        "uploadId": upload,
                                        "name": name,
                                        "chunked": chunked,
                                        "parentId": parent.unwrap_or(0),
                                        "message": "尚未删除。请向用户复述要删除的文件；分片文件会整组删除。用户明确要求后再带 confirm=true 调用。"
                                    })
                                    .to_string(),
                                ));
                            }
                            let data = crate::features::lms_drive::delete_inner(
                                app,
                                &state,
                                upload,
                                chunked,
                                parent,
                                name.as_deref(),
                            )
                            .await?;
                            Ok(truncate(
                                serde_json::to_string_pretty(&data)
                                    .map_err(|_| "无法序列化删除结果")?,
                            ))
                        }
                        other => Err(invalid_action(
                            "campus_lms_drive_edit",
                            other,
                            "upload、mkdir、rename、delete",
                        )),
                    }
                }
                "campus_lms_download" => {
                    let upload = id(&args, "upload")?;
                    let name = required(&args, "name")?;
                    let data = crate::download_lms_file(app, upload, name).await?;
                    Ok(truncate(
                        serde_json::to_string_pretty(&data).map_err(|_| "无法序列化下载结果")?,
                    ))
                }
                "workbench_files" => {
                    let request: crate::WorkbenchRead = serde_json::from_value(args)
                        .map_err(|error| format!("参数格式不正确：{error}"))?;
                    let data = crate::run_workbench_read(app, request).await?;
                    Ok(truncate(
                        serde_json::to_string_pretty(&data).map_err(|_| "无法序列化工作台内容")?,
                    ))
                }
                "workbench_edit" => {
                    let request: crate::WorkbenchEdit = serde_json::from_value(args)
                        .map_err(|error| format!("参数格式不正确：{error}"))?;
                    let data = crate::run_workbench_edit(app, request).await?;
                    Ok(truncate(
                        serde_json::to_string_pretty(&data)
                            .map_err(|_| "无法序列化工作台修改结果")?,
                    ))
                }
                "campus_lms_submit" => {
                    let request = school::lms::Homework {
                        activity: id(&args, "activity")?,
                        comment: text(&args, "comment").unwrap_or_default(),
                        files: strings(&args, "files")?,
                        draft: args.get("draft").and_then(Value::as_bool).unwrap_or(false),
                    };
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let data = crate::run_lms_homework(app, request, confirm).await?;
                    Ok(truncate(
                        serde_json::to_string_pretty(&data).map_err(|_| "无法序列化提交结果")?,
                    ))
                }
                other => {
                    let query = query_for(other, &args)?;
                    let data = crate::run_school_query(app, query, None, true).await?;
                    Ok(truncate(
                        serde_json::to_string(&data).map_err(|_| "无法序列化查询结果")?,
                    ))
                }
            },
            Kind::Library => {
                let query = text(&args, "query").unwrap_or_default();
                let source = text(&args, "source");
                let folder = text(&args, "folder");
                let ext = text(&args, "ext");
                let limit = number(&args, "limit", 50) as usize;
                crate::features::library::search_for_tool(
                    app,
                    &query,
                    source.as_deref(),
                    folder.as_deref(),
                    ext.as_deref(),
                    limit,
                )
            }
            Kind::LibraryFile { download } => {
                let entry_id = required(&args, "entryId")?;
                if *download {
                    crate::features::library::download_for_tool(app, &entry_id).await
                } else {
                    crate::features::library::link_for_tool(&entry_id).await
                }
            }
            Kind::Mcp { server, tool } => {
                let mut session = mcp::Session::connect(server).await?;
                let result = session.call_tool(tool, args).await?;
                Ok(render_mcp(result))
            }
        }
    }
}
