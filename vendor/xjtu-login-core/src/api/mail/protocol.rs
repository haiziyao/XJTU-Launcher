use super::{DownloadedAttachment, MailDraft, MessageRef, OpenedMessage, OutgoingAttachment};
use crate::auth::{self, Credentials};
use crate::constants::{self, MAIL_ORIGINS, MAIL_SSO};
use crate::error::{Error, Result};
use crate::session::Route;
use crate::transport::{AccessMode, check_status, limited_bytes, network_error, parse_url};
use crate::webvpn;
use reqwest::{Method, RequestBuilder, Response, StatusCode, header, multipart};
use serde_json::{Value, json};
use url::Url;
use zeroize::Zeroizing;

const RPC_PATH: &str = "/coremail/s/json";
const FOLDER_PATH: &str = "/coremail/XT/jsp/mail.jsp";
const READ_PATH: &str = "/coremail/XT/jsp/readMessage.jsp";
const ATTACHMENT_PATH: &str = "/coremail/mbox-data";
const COMPOSE_PATH: &str = "/coremail/XT/jsp/compose.jsp";
const UPLOAD_PATH: &str = "/coremail/XT/jsp/upload.jsp";
const RPC_LIMIT: usize = 8 * 1024 * 1024;
const X_JSON: &str = "text/x-json; charset=UTF-8";

pub(super) struct Session {
    pub(super) mode: AccessMode,
    origin: &'static str,
    sid: Zeroizing<String>,
    sender: Option<String>,
}

impl Session {
    pub(super) async fn login(route: &Route, credentials: Credentials<'_>) -> Result<Self> {
        let target = parse_url(MAIL_SSO)?;
        let mode = route.mode;
        let portal = mode == AccessMode::Webvpn;
        let transport = &route.transport;
        let response = match auth::login_from(transport, &target, mode, portal, credentials).await {
            Err(Error::WebvpnExpired) if portal => {
                auth::gateway(transport, mode, credentials).await?;
                auth::login_from(transport, &target, mode, portal, credentials).await?
            }
            result => result?,
        };
        auth::check_session(&response, mode)?;
        check_status(response.status())?;
        let landing = webvpn::logical(response.url())?;
        let origin = mailbox_origin(&landing)
            .ok_or_else(|| Error::Unexpected("统一认证未返回校园邮箱入口".into()))?;
        let rpc = mode.resolve(&parse_url(&format!("{origin}{RPC_PATH}"))?)?;

        let sid = sid_from_landing(&landing)
            .or(transport.cookie(&rpc, "Coremail.sid")?)
            .filter(|id| valid_sid(id))
            .ok_or(Error::NotLoggedIn)?;
        if transport
            .cookie(&rpc, "Coremail")?
            .is_none_or(|cookie| cookie.is_empty())
        {
            return Err(Error::NotLoggedIn);
        }

        let mut session = Self {
            mode,
            origin,
            sid: Zeroizing::new(sid),
            sender: None,
        };
        let attrs = Mailbox {
            route,
            session: &session,
        }
        .attributes()
        .await?;
        session.sender = attrs
            .get("var")
            .and_then(|attrs| {
                ["email", "default_sender_address"]
                    .into_iter()
                    .filter_map(|key| attrs.get(key).and_then(Value::as_str))
                    .find(|address| valid_address(address))
            })
            .map(str::to_owned);
        Ok(session)
    }

    fn url(&self, path: &str, func: Option<&str>) -> Result<Url> {
        let mut url = parse_url(&format!("{}{path}", self.origin))?;
        let mut query = url.query_pairs_mut();
        query.append_pair("sid", self.sid.as_str());
        if let Some(func) = func {
            query.append_pair("func", func);
        }
        drop(query);
        Ok(url)
    }
}

pub(super) struct Mailbox<'a> {
    pub(super) route: &'a Route,
    pub(super) session: &'a Session,
}

impl Mailbox<'_> {
    fn request(&self, method: Method, url: &Url) -> Result<RequestBuilder> {
        self.route.transport.campus_request(
            method,
            url,
            self.session.mode,
            self.session.mode == AccessMode::Webvpn,
        )
    }

    fn json_request(&self, url: &Url, body: &Value) -> Result<RequestBuilder> {
        let payload =
            serde_json::to_vec(body).map_err(|_| Error::Unexpected("无法编码邮箱请求".into()))?;
        Ok(self
            .request(Method::POST, url)?
            .header(header::ACCEPT, "text/x-json, application/json")
            .header(header::CONTENT_TYPE, X_JSON)
            .header("X-Requested-With", "XMLHttpRequest")
            .body(payload))
    }

    async fn rpc(&self, func: &str, body: &Value) -> Result<Value> {
        let url = self.session.url(RPC_PATH, Some(func))?;
        self.read_rpc(self.json_request(&url, body)?).await
    }

    async fn read_rpc(&self, request: RequestBuilder) -> Result<Value> {
        let response = request.send().await.map_err(network_error)?;
        check_mail_status(response.status())?;
        decode_rpc(&limited_bytes(response, RPC_LIMIT).await?)
    }

    pub(super) async fn attributes(&self) -> Result<Value> {
        self.rpc(
            "user:getAttrs",
            &json!({"optionalAttrIds": ["email", "default_sender_address"]}),
        )
        .await
    }

    pub(super) async fn folders(&self) -> Result<Value> {
        let url = self.session.url(FOLDER_PATH, Some("getAllFolders"))?;
        self.read_rpc(
            self.request(Method::POST, &url)?
                .header(header::ACCEPT, "text/x-json, application/json")
                .header("X-Requested-With", "XMLHttpRequest")
                .form(&[("stats", "true"), ("threads", "false")]),
        )
        .await
    }

    pub(super) async fn messages(&self, folder: i32, start: u32, limit: u32) -> Result<Value> {
        self.rpc("mbox:listMessages", &list_body(folder, start, limit))
            .await
    }

    pub(super) async fn open_message(
        &self,
        message: &MessageRef,
        part: Option<&str>,
    ) -> Result<OpenedMessage> {
        let url = self.session.url(READ_PATH, Some("readMessage"))?;
        let response = self
            .json_request(
                &url,
                &json!({
                    "mid": message.id,
                    "mboxa": message.mailbox,
                    "part": part.unwrap_or_default(),
                    "mailCipherPassword": "",
                }),
            )?
            .send()
            .await
            .map_err(network_error)?;
        check_mail_status(response.status())?;
        opened_message(&limited_bytes(response, RPC_LIMIT).await?)
    }

    pub(super) async fn attachment(
        &self,
        message: &MessageRef,
        part: &str,
        max_bytes: usize,
    ) -> Result<DownloadedAttachment> {
        let url = attachment_url(self.session.origin, message, part)?;
        let response = self
            .request(Method::GET, &url)?
            .send()
            .await
            .map_err(network_error)?;
        check_mail_status(response.status())?;
        let mime = content_type(&response);
        let disposition = response
            .headers()
            .get(header::CONTENT_DISPOSITION)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let attachment = disposition
            .as_deref()
            .and_then(|value| value.split(';').next())
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("attachment"));
        let bytes = limited_bytes(response, max_bytes).await?;
        if !attachment {
            if contains_login_form(&bytes) {
                return Err(Error::NotLoggedIn);
            }
            if mime
                .as_deref()
                .is_some_and(|value| value.starts_with("text/x-json"))
            {
                decode_rpc(&bytes)?;
                return Err(Error::Unexpected("邮箱未返回附件字节".into()));
            }
        }
        Ok(DownloadedAttachment {
            content_type: mime,
            content_disposition: disposition,
            bytes,
        })
    }

    pub(super) async fn send(&self, draft: MailDraft) -> Result<()> {
        let sender = self
            .session
            .sender
            .as_deref()
            .ok_or_else(|| Error::Unexpected("邮箱未返回发件地址".into()))?;
        let url = self.session.url(COMPOSE_PATH, None)?;
        let compose = self
            .read_rpc(
                self.request(Method::POST, &url)?
                    .header(header::ACCEPT, "text/x-json, application/json")
                    .form(&[("ctype", "normal"), ("returnInfo", "true")]),
            )
            .await?;
        let id = response_id(&compose, &["id", "composeId"])
            .ok_or_else(|| Error::Unexpected("邮箱未返回写信编号".into()))?;

        let mut delivery = delivery_body(&draft, sender, &id);
        let mut attachments = Vec::with_capacity(draft.attachments.len());
        for attachment in draft.attachments {
            match self.upload_attachment(&id, attachment).await {
                Ok(uploaded) => attachments.push(uploaded),
                Err(error) => {
                    let _ = self.rpc("mbox:cancelComposes", &json!({"ids": id})).await;
                    return Err(error);
                }
            }
        }
        delivery["attrs"]["attachments"] = Value::Array(attachments);

        let mut url = self.session.url(RPC_PATH, Some("mbox:compose"))?;
        url.query_pairs_mut().append_pair("isUserConfirmed", "true");
        submit_delivery(self.json_request(&url, &delivery)?).await
    }

    async fn upload_attachment(
        &self,
        compose: &str,
        attachment: OutgoingAttachment,
    ) -> Result<Value> {
        let length = attachment.bytes.len();
        let result = self
            .rpc(
                "upload:prepare",
                &json!({
                    "composeId": compose,
                    "attachmentId": -1,
                    "fileName": attachment.name,
                    "size": length,
                    "contentType": "",
                }),
            )
            .await?;
        let fields = ["attachmentId", "id"];
        let prepared = identifier(&result, &fields)
            .ok_or_else(|| Error::Unexpected("邮箱未返回附件上传编号".into()))?;
        let upload_id = id_as_text(prepared);
        let mut url = self.session.url(UPLOAD_PATH, Some("directData"))?;
        url.query_pairs_mut()
            .append_pair("composeId", compose)
            .append_pair("attachmentId", &upload_id)
            .append_pair("offset", "0");
        let content_type = attachment
            .content_type
            .as_deref()
            .unwrap_or("application/octet-stream");
        let part = multipart::Part::bytes(attachment.bytes)
            .file_name(attachment.name.clone())
            .mime_str(content_type)
            .map_err(|_| Error::InvalidInput("附件媒体类型无效"))?;
        let result = self
            .read_rpc(
                self.request(Method::POST, &url)?
                    .multipart(multipart::Form::new().part("undefined", part)),
            )
            .await?;
        let uploaded = identifier(&result, &fields).unwrap_or(prepared);
        let entry = result.get("var");
        let name = entry
            .and_then(|value| value.get("fileName"))
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .unwrap_or(&attachment.name);
        let size = entry
            .and_then(|value| value.get("size"))
            .and_then(as_count)
            .unwrap_or(length as u64);
        Ok(
            json!({"id": uploaded, "type": "upload", "name": name, "displayName": name, "size": size}),
        )
    }
}

async fn submit_delivery(request: RequestBuilder) -> Result<()> {
    let response = request.send().await.map_err(|_| Error::MailSendUncertain)?;
    match response.status() {
        StatusCode::UNAUTHORIZED => return Err(Error::NotLoggedIn),
        StatusCode::FORBIDDEN => return Err(Error::PermissionDenied),
        status if status.is_client_error() => {
            return Err(Error::Unexpected(format!(
                "邮箱拒绝发送请求（HTTP {}）",
                status.as_u16()
            )));
        }
        status if !status.is_success() => return Err(Error::MailSendUncertain),
        _ => {}
    }
    let body = limited_bytes(response, RPC_LIMIT)
        .await
        .map_err(|_| Error::MailSendUncertain)?;
    deliver_result(&body)
}

fn mailbox_origin(url: &Url) -> Option<&'static str> {
    if !url.username().is_empty()
        || url.password().is_some()
        || !url.path().starts_with("/coremail/")
    {
        return None;
    }
    MAIL_ORIGINS
        .into_iter()
        .find(|origin| constants::at_origin(url, origin))
}

fn sid_from_landing(url: &Url) -> Option<String> {
    let mut values = url.query_pairs().filter(|(name, _)| name == "sid");
    let (_, sid) = values.next()?;
    (values.next().is_none() && valid_sid(&sid)).then(|| sid.into_owned())
}

fn valid_sid(sid: &str) -> bool {
    !sid.is_empty()
        && sid.len() <= 128
        && sid
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn check_mail_status(status: StatusCode) -> Result<()> {
    if status.is_redirection() {
        return Err(Error::NotLoggedIn);
    }
    check_status(status)
}

fn content_type(response: &Response) -> Option<String> {
    response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

fn contains_login_form(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    if bytes.iter().find(|byte| !byte.is_ascii_whitespace()) != Some(&b'<') {
        return false;
    }
    let html = String::from_utf8_lossy(bytes);
    let doc = scraper::Html::parse_document(&html);
    let login = scraper::Selector::parse(
        "form[action*='/coremail/index.jsp'] input[type=password], \
         form[action^='index.jsp?cus='] input[type=password], \
         form[action*='/cas/login'] input[name=execution]",
    )
    .expect("static selector");
    doc.select(&login).next().is_some()
}

fn coremail_result(value: &Value) -> Result<()> {
    match value.get("code").and_then(Value::as_str) {
        Some("S_OK") => Ok(()),
        Some("FA_INVALID_SESSION" | "FA_SECURITY") => Err(Error::NotLoggedIn),
        Some(_) => Err(Error::Unexpected("邮箱拒绝请求".into())),
        None => Err(Error::Unexpected("邮箱响应缺少状态码".into())),
    }
}

fn decode_rpc(bytes: &[u8]) -> Result<Value> {
    let result = serde_json::from_slice::<Value>(bytes);
    let Ok(value) = result else {
        return Err(if contains_login_form(bytes) {
            Error::NotLoggedIn
        } else {
            Error::Unexpected("邮箱响应不是预期格式的 JSON".into())
        });
    };
    coremail_result(&value)?;
    Ok(value)
}

fn opened_message(bytes: &[u8]) -> Result<OpenedMessage> {
    if let Ok(data) = serde_json::from_slice::<Value>(bytes) {
        coremail_result(&data)?;
        return Ok(OpenedMessage::Data(data));
    }
    if contains_login_form(bytes) {
        return Err(Error::NotLoggedIn);
    }
    let html = String::from_utf8_lossy(bytes);
    if !html
        .trim_start_matches('\u{feff}')
        .trim_start()
        .starts_with('<')
    {
        return Err(Error::Unexpected("邮箱未返回邮件正文".into()));
    }
    Ok(OpenedMessage::Html(html.into_owned()))
}

fn as_count(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str()?.trim().parse().ok())
}

pub(super) fn folder_unread(data: &Value, folder: i32) -> Result<u64> {
    let count = data
        .get("var")
        .and_then(Value::as_array)
        .and_then(|folders| {
            folders.iter().find(|row| {
                row.get("id").is_some_and(|id| {
                    id.as_i64() == Some(i64::from(folder))
                        || id.as_str().and_then(|value| value.parse().ok()) == Some(folder)
                })
            })
        })
        .and_then(|row| row.get("stats"))
        .and_then(|stats| stats.get("unreadMessageCount"))
        .and_then(as_count);
    count.ok_or_else(|| Error::Unexpected("邮箱未返回收件箱未读数".into()))
}

fn list_body(folder: i32, start: u32, limit: u32) -> Value {
    json!({
        "start": start, "limit": limit, "mode": "count", "order": "receivedDate",
        "desc": true, "returnTotal": true, "returnTag": false,
        "summaryWindowSize": 20, "fid": folder, "mboxa": "", "tags": [],
        "filter": {}, "filterFlags": {}, "topFirst": true,
    })
}

fn attachment_url(origin: &str, message: &MessageRef, part: &str) -> Result<Url> {
    let mut url = parse_url(&format!("{origin}{ATTACHMENT_PATH}"))?;
    url.query_pairs_mut()
        .append_pair("part", part)
        .append_pair("mid", &message.id)
        .append_pair("mboxa", &message.mailbox)
        .append_pair("mode", "download");
    Ok(url)
}

pub(super) fn validate_message(message: &MessageRef, part: Option<&str>) -> Result<()> {
    if message.id.trim().is_empty()
        || message
            .id
            .chars()
            .chain(message.mailbox.chars())
            .chain(part.unwrap_or_default().chars())
            .any(char::is_control)
    {
        return Err(Error::InvalidInput("邮件或附件标识无效"));
    }
    Ok(())
}

fn valid_address(address: &str) -> bool {
    let Some((local, host)) = address.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && local.len() <= 64
        && address.len() <= 254
        && local
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".!#$%&'*+-=?^_`{|}~".contains(&byte))
        && !local.split('.').any(str::is_empty)
        && host.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

pub(super) fn validate_draft(draft: &MailDraft) -> Result<()> {
    if draft.to.is_empty()
        || draft
            .to
            .iter()
            .chain(&draft.cc)
            .chain(&draft.bcc)
            .any(|address| !valid_address(address))
    {
        return Err(Error::InvalidInput("请输入有效的收件人邮箱地址"));
    }
    if draft.subject.contains(['\r', '\n', '\0']) {
        return Err(Error::InvalidInput("邮件主题包含无效字符"));
    }
    for attachment in &draft.attachments {
        if attachment.name.trim().is_empty()
            || matches!(attachment.name.as_str(), "." | "..")
            || attachment.name.contains(['/', '\\'])
            || attachment.name.chars().any(char::is_control)
        {
            return Err(Error::InvalidInput("附件需要文件名，不能传入路径"));
        }
        if let Some(content_type) = &attachment.content_type {
            multipart::Part::bytes(Vec::new())
                .mime_str(content_type)
                .map_err(|_| Error::InvalidInput("附件媒体类型无效"))?;
        }
    }
    Ok(())
}

fn identifier<'a>(data: &'a Value, fields: &[&str]) -> Option<&'a Value> {
    let data = data.get("var")?;
    fields.iter().find_map(|key| {
        let value = data.get(key)?;
        (value.as_str().is_some_and(|id| !id.is_empty()) || value.as_u64().is_some())
            .then_some(value)
    })
}

fn response_id(data: &Value, fields: &[&str]) -> Option<String> {
    identifier(data, fields).map(id_as_text)
}

fn id_as_text(id: &Value) -> String {
    id.as_str().map_or_else(|| id.to_string(), str::to_owned)
}

fn delivery_body(draft: &MailDraft, sender: &str, compose: &str) -> Value {
    json!({
        "action": "deliver", "id": compose, "returnInfo": true,
        "attrs": {
            "account": sender, "to": draft.to, "cc": draft.cc, "bcc": draft.bcc,
            "subject": draft.subject, "content": draft.body, "isHtml": draft.is_html,
            "saveSentCopy": true, "attachments": []
        }
    })
}

fn deliver_result(bytes: &[u8]) -> Result<()> {
    match decode_rpc(bytes) {
        Ok(_) => Ok(()),
        Err(Error::NotLoggedIn) => Err(Error::NotLoggedIn),
        Err(_) => Err(Error::MailSendUncertain),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_landing_accepts_only_school_mailbox_origins() {
        for origin in MAIL_ORIGINS {
            let url =
                parse_url(&format!("{origin}/coremail/XT/index.jsp?sid=fixture-sid")).unwrap();
            assert_eq!(mailbox_origin(&url), Some(origin));
            assert_eq!(sid_from_landing(&url).as_deref(), Some("fixture-sid"));
            assert!(crate::webvpn::supports(&url));
        }
        let wrong =
            parse_url("https://stu.xjtu.edu.cn.example.org/coremail/XT/index.jsp?sid=fixture")
                .unwrap();
        assert!(mailbox_origin(&wrong).is_none());
        let duplicate =
            parse_url("https://stu.xjtu.edu.cn/coremail/XT/index.jsp?sid=a&sid=b").unwrap();
        assert!(sid_from_landing(&duplicate).is_none());
    }

    #[test]
    fn inbox_counts_and_pagination_match_server_shapes() {
        let data = json!({"code": "S_OK", "var": [
            {"id": "1", "stats": {"unreadMessageCount": "17"}},
            {"id": 2, "stats": {"unreadMessageCount": 9}},
        ]});
        assert_eq!(folder_unread(&data, 1).unwrap(), 17);
        assert!(folder_unread(&data, 3).is_err());
        let message_list = list_body(5, 40, 20);
        assert_eq!(message_list["fid"], 5);
        assert_eq!(message_list["start"], 40);
        assert_eq!(message_list["limit"], 20);
        assert_eq!(message_list["order"], "receivedDate");
    }

    #[test]
    fn attachment_url_encodes_identifiers_without_inserting_sid() {
        let message = MessageRef {
            id: "id&sid=injected".into(),
            mailbox: "child box".into(),
        };
        let url = attachment_url(constants::STU_MAIL, &message, "part&mode=inline").unwrap();
        assert_eq!(url.path(), ATTACHMENT_PATH);
        let request: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(request["mid"], message.id);
        assert_eq!(request["mboxa"], message.mailbox);
        assert_eq!(request["mode"], "download");
        assert!(!request.contains_key("sid"));
    }

    #[test]
    fn login_pages_are_distinct_from_message_html() {
        let login = br#"<form action="/coremail/index.jsp?cus=1"><input type="password"></form>"#;
        assert!(matches!(decode_rpc(login), Err(Error::NotLoggedIn)));
        assert!(matches!(opened_message(login), Err(Error::NotLoggedIn)));
        let html_message = br#"<p>Fixture</p><form action="https://example.invalid"><input type="password"></form>"#;
        assert!(matches!(
            opened_message(html_message),
            Ok(OpenedMessage::Html(_))
        ));
        assert!(matches!(
            opened_message(br#"{"code":"S_OK","var":{}}"#),
            Ok(OpenedMessage::Data(_))
        ));
    }

    #[test]
    fn delivery_requires_affirmative_coremail_response() {
        assert!(deliver_result(br#"{"code":"S_OK"}"#).is_ok());
        assert!(matches!(
            deliver_result(br#"{"code":"FA_SECURITY"}"#),
            Err(Error::NotLoggedIn)
        ));
        for body in [
            br#"{"code":"FS_UNKNOWN"}"#.as_slice(),
            b"malformed",
            b"{}",
            b"",
        ] {
            assert!(matches!(
                deliver_result(body),
                Err(Error::MailSendUncertain)
            ));
        }
    }

    #[test]
    fn request_uses_server_compose_and_sender_values() {
        let draft = MailDraft {
            to: vec!["fixture@example.invalid".into()],
            cc: Vec::new(),
            bcc: Vec::new(),
            subject: "Fixture".into(),
            body: "Example".into(),
            is_html: false,
            attachments: Vec::new(),
        };
        assert!(validate_draft(&draft).is_ok());
        let compose = json!({"var":{"composeId": 123}});
        let id = response_id(&compose, &["id", "composeId"]).unwrap();
        let body = delivery_body(&draft, "sender@example.invalid", &id);
        assert_eq!(body["action"], "deliver");
        assert_eq!(body["id"], "123");
        assert_eq!(body["attrs"]["account"], "sender@example.invalid");
        assert_eq!(body["attrs"]["to"][0], "fixture@example.invalid");
        assert_eq!(body["attrs"]["saveSentCopy"], true);
        for address in [
            "a@b@c",
            "a@host\r\nb@other",
            "a@-example.invalid",
            "a..b@example.invalid",
        ] {
            assert!(!valid_address(address));
        }
    }
}

#[cfg(test)]
mod wire_tests {
    use super::*;

    #[test]
    fn rpc_requests_keep_session_and_payload_on_the_selected_route() {
        let body = list_body(1, 0, 20);
        for mode in [AccessMode::Direct, AccessMode::Webvpn] {
            let route = Route::new(mode, crate::transport::Transport::new());
            let session = Session {
                mode,
                origin: constants::STU_MAIL,
                sid: Zeroizing::new("fixture-sid".into()),
                sender: None,
            };
            let mailbox = Mailbox {
                route: &route,
                session: &session,
            };
            let url = session.url(RPC_PATH, Some("mbox:listMessages")).unwrap();
            let request = mailbox.json_request(&url, &body).unwrap().build().unwrap();
            assert_eq!(request.method(), Method::POST);
            assert_eq!(request.headers()[header::CONTENT_TYPE], X_JSON);
            assert_eq!(webvpn::logical(request.url()).unwrap(), url);
            assert_eq!(
                serde_json::from_slice::<Value>(request.body().unwrap().as_bytes().unwrap())
                    .unwrap(),
                body
            );
            assert_eq!(
                constants::webvpn_host(request.url()),
                mode == AccessMode::Webvpn
            );
        }
    }

    #[tokio::test]
    async fn disabling_vpn_invalidates_the_active_mailbox() {
        let mut context = crate::ContextLogin::new("fixture", None);
        context.mail.get_mut().session = Some(Session {
            mode: AccessMode::Webvpn,
            origin: constants::STU_MAIL,
            sid: Zeroizing::new("fixture-sid".into()),
            sender: None,
        });
        assert!(context.api().mail().status().await.is_ok());
        assert!(matches!(
            context.api_direct().mail().status().await,
            Err(Error::NotLoggedIn)
        ));
        context.set_allow_webvpn(false);
        assert!(matches!(
            context.api().mail().status().await,
            Err(Error::NotLoggedIn)
        ));
        assert!(matches!(context.api_webvpn(), Err(Error::WebvpnDisabled)));
    }

    #[tokio::test]
    #[ignore = "requires binding a local loopback socket"]
    async fn delivery_reports_an_uncertain_http_failure_using_only_loopback() {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::time::Duration;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let local = listener.local_addr().unwrap();
        let mock = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(4)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut path = String::new();
            reader.read_line(&mut path).unwrap();
            let mut length = 0;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            stream.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            (path, serde_json::from_slice::<Value>(&body).unwrap())
        });

        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(4))
            .retry(reqwest::retry::never())
            .build()
            .unwrap();
        let request = client
            .post(format!("http://{local}/coremail/s/json"))
            .json(&json!({"action":"deliver","id":"fixture-compose"}));
        assert!(matches!(
            submit_delivery(request).await,
            Err(Error::MailSendUncertain)
        ));
        let (path, body) = mock.join().unwrap();
        assert!(path.starts_with("POST /coremail/s/json "));
        assert_eq!(body["id"], "fixture-compose");
    }
}
