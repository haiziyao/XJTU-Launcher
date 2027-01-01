//! Library seat booking: 预约 / 换座 / 签到 / 离馆 / 回馆 / 取消.
//!
//! The seat system is the same plain-HTTP campus service as `super::library`;
//! it keeps its own CAS cookie under `sites.library` and WebVPN reaches it via
//! the port-aware `http-8086` mapping. Reads reuse the session; every write is
//! followed by a fresh `/my/` read and never retried automatically.
//!
//! Protocol details were cross-checked against the local reference adapter
//! (`XJTUToolBox/library/seats.py`):
//! * page action names differ from the URL query keys (`ruguan1` → `firstruguan`,
//!   `leave` → `midleave`, `return` → `midreturn`);
//! * `/my/` answers HTML: the active card is `div.well`, its first `<hr>` tail is
//!   `区域\u{a0}座位号`, and the status is the first classless `<h3>` inside
//!   `.cta-button`;
//! * `showConfirmModal('...', 'action', 'reserveId')` is the only source for the
//!   reserve id and for which buttons the current state allows.
use crate::{
    accounts::Account,
    network::{limited_bytes, AccessMode, Transport},
};
use scraper::{ElementRef, Html, Selector};
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::OnceLock};
use url::Url;

const BASE: &str = "http://rg.lib.xjtu.edu.cn:8086";
// Machine-readable errors until the command boundary. Only these trigger a read renewal.
pub(crate) const SESSION_MISSING: &str = "library.session_missing";
pub(crate) const SESSION_EXPIRED: &str = "library.session_expired";
pub(crate) fn session_error(error: &str) -> bool {
    matches!(error, SESSION_MISSING | SESSION_EXPIRED)
}
pub(crate) fn readable(error: String) -> String {
    if session_error(&error) {
        "图书馆会话不可用，请刷新后重新核对预约。".to_string()
    } else {
        error
    }
}

const MAX_BODY: usize = 2 * 1024 * 1024;

/// Page action name → (public kind, Chinese label).
const PAGE_ACTIONS: [(&str, &str, &str); 4] = [
    ("cancel", "cancel", "取消预约"),
    ("ruguan1", "checkin", "入馆签到"),
    ("leave", "leave", "中途离开"),
    ("return", "return", "中途返回"),
];

/// Public kind → the `/my/` query key. The keys are fixed by the site's own
/// frontend; do not derive them from the page action names.
fn kind_param(kind: &str) -> Option<(&'static str, &'static str)> {
    match kind.trim() {
        "cancel" | "取消" | "取消预约" => Some(("cancel", "取消预约")),
        "checkin" | "签到" | "入馆签到" | "firstruguan" | "ruguan1" => {
            Some(("firstruguan", "入馆签到"))
        }
        "leave" | "离开" | "中途离开" | "midleave" => Some(("midleave", "中途离开")),
        "return" | "返回" | "中途返回" | "midreturn" => Some(("midreturn", "中途返回")),
        _ => None,
    }
}

pub fn valid_seat(seat: &str) -> bool {
    !seat.is_empty()
        && seat.len() <= 32
        && seat
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub fn valid_reserve_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.bytes().all(|byte| byte.is_ascii_digit())
}

fn validate_seat_area(seat: &str, area: &str) -> Result<(), String> {
    if !super::library::valid_area(area) {
        return Err("请选择有效的图书馆区域".into());
    }
    if !valid_seat(seat) {
        return Err("请选择有效的图书馆座位".into());
    }
    Ok(())
}

pub struct Client {
    transport: Transport,
    mode: AccessMode,
}

impl Client {
    pub fn connect(account: &Account) -> Result<Self, String> {
        let cookies = account.library_cookies().ok_or(SESSION_MISSING)?;
        Ok(Self {
            transport: Transport::new(Some(cookies))?,
            mode: account.mode,
        })
    }

    fn url(path: &str, params: &[(&str, String)]) -> Result<Url, String> {
        if !path.starts_with('/') || path.contains("..") {
            return Err("图书馆接口路径无效".into());
        }
        Url::parse_with_params(&format!("{BASE}{path}"), params)
            .map_err(|_| "图书馆接口地址无效".into())
    }

    async fn send(&self, url: &Url, ajax: bool) -> Result<reqwest::Response, String> {
        let address = Transport::address(url, self.mode)?;
        let mut request = self
            .transport
            .client
            .get(address)
            .header("Referer", format!("{BASE}/seat/"));
        request = if ajax {
            request
                .header("X-Requested-With", "XMLHttpRequest")
                .header("Accept", "application/json, text/javascript, */*; q=0.01")
        } else {
            request.header("Accept", "text/html,application/xhtml+xml,*/*;q=0.8")
        };
        request
            .send()
            .await
            .map_err(|_| "无法连接图书馆座位系统，请检查校园网后重试".into())
    }

    /// One logical request, following only on-site redirects. The site answers
    /// `/seat/` with a redirect to `/my/` on success, so the final URL matters.
    async fn fetch(
        &self,
        path: &str,
        params: &[(&str, String)],
        follow: bool,
        ajax: bool,
    ) -> Result<(Url, Vec<u8>), String> {
        let url = Self::url(path, params)?;
        let mut response = self.send(&url, ajax).await?;
        let mut hops = 0;
        loop {
            let status = response.status();
            if status.is_redirection() {
                if !follow || hops >= 5 {
                    return Err("图书馆请求跳转次数过多".into());
                }
                let location = response
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|value| value.to_str().ok())
                    .ok_or("图书馆跳转缺少目标地址")?;
                let next = response
                    .url()
                    .join(location)
                    .map_err(|_| "图书馆跳转地址无效")?;
                let logical = crate::network::original_url(&next).map_err(|_| SESSION_EXPIRED)?;
                let origin = Url::parse(BASE).map_err(|_| "图书馆接口地址无效")?.origin();
                if logical.origin() != origin {
                    return Err(SESSION_EXPIRED.into());
                }
                // Never let a redirect replay a seat mutation or select a new action.
                if !is_my_page(&logical)
                    || logical
                        .query_pairs()
                        .any(|(key, v)| key != "ri" || !valid_reserve_id(&v))
                {
                    return Err(SESSION_EXPIRED.into());
                }
                response = self.send(&logical, ajax).await?;
                hops += 1;
                continue;
            }
            if matches!(status.as_u16(), 401 | 403) {
                return Err(SESSION_EXPIRED.into());
            }
            if !status.is_success() {
                return Err(format!("图书馆服务暂不可用（HTTP {}）", status.as_u16()));
            }
            let final_url = crate::network::original_url(response.url())?;
            let bytes = limited_bytes(response, MAX_BODY).await?;
            return Ok((final_url, bytes));
        }
    }

    async fn current_reservation(&self) -> Result<Option<Value>, String> {
        let (url, bytes) = self.fetch("/my/", &[], true, false).await?;
        let body = String::from_utf8_lossy(&bytes);
        parse_my_page(&body, url.as_str())
    }

    /// Current reservation plus the actions the page is rendering. No active
    /// card means `reservation: null`; a card we cannot parse is an error.
    pub async fn my_reservations(&self) -> Result<Value, String> {
        Ok(json!({"reservation": self.current_reservation().await?}))
    }

    async fn spaces(&self, floor: &str) -> Result<Value, String> {
        if !super::library::valid_floor(floor) {
            return Err("请选择有效的图书馆楼层".into());
        }
        let (_, bytes) = self
            .fetch(
                "/qspace",
                &[("lang", "zh".into()), ("floor", floor.into())],
                true,
                true,
            )
            .await?;
        parse_json("楼层区域", &bytes)
    }

    async fn availability(&self, area: &str) -> Result<Value, String> {
        if !super::library::valid_area(area) {
            return Err("请选择有效的图书馆区域".into());
        }
        let (_, bytes) = self
            .fetch("/qseat", &[("sp", area.into())], true, true)
            .await?;
        parse_json("座位状态", &bytes)
    }

    pub async fn areas(&self, floor: &str) -> Result<Value, String> {
        let spaces = self.spaces(floor).await?;
        let areas: Vec<_> = area_names(&spaces)?
            .into_iter()
            .map(|(code, name)| json!({"code":code,"name":name}))
            .collect();
        Ok(json!({"floor":floor,"areas":areas,"stats":counts(&spaces)}))
    }

    pub async fn area_seats(&self, area: &str) -> Result<Value, String> {
        let seats = self.availability(area).await?;
        Ok(json!({"area":area,"seats":seat_rows(&seats)?,"stats":counts(&seats)}))
    }

    /// Areas of one floor plus the live seat status for `area`. Both reads are
    /// the same AJAX endpoints the site uses.
    pub async fn seats(&self, floor: &str, area: &str) -> Result<Value, String> {
        let spaces = self.spaces(floor).await?;
        if !area_names(&spaces)?.iter().any(|(code, _)| code == area) {
            return Err("所选分区不属于当前楼层，请刷新后重选".into());
        }
        let seats = self.availability(area).await?;
        build_seats(floor, area, &spaces, &seats)
    }

    pub async fn book(&self, seat: &str, area: &str, confirm: bool) -> Result<Value, String> {
        validate_seat_area(seat, area)?;
        if !confirm {
            return Ok(book_preview(seat, area));
        }
        // The site turns `/seat/` into a seat switch when an active reservation
        // exists. This API separates booking from switching, so refuse first
        // instead of silently changing an existing reservation.
        if let Some(existing) = self.current_reservation().await? {
            let booked = existing["seat"].as_str().unwrap_or_default().to_string();
            if booked.eq_ignore_ascii_case(seat) {
                return Err(format!("座位 {booked} 已经是您当前的预约"));
            }
            return Err(format!(
                "您已有其他座位预约（当前 {booked}），如需更换请使用换座"
            ));
        }
        let (final_url, bytes) = self
            .fetch(
                "/seat/",
                &[("kid", seat.to_string()), ("sp", area.to_string())],
                true,
                false,
            )
            .await?;
        let body = String::from_utf8_lossy(&bytes);
        if looks_like_login(&body) {
            return Err(SESSION_EXPIRED.into());
        }
        // The success page is `/my/` itself. Otherwise re-read it so a result
        // that is not visible on the landing page is still verified.
        let landed_on_my = is_my_page(&final_url);
        let reservation = if landed_on_my {
            parse_my_page(&body, final_url.as_str())?
        } else {
            self.current_reservation().await?
        };
        if let Some(reservation) = reservation {
            let booked = reservation["seat"].as_str().unwrap_or_default().to_string();
            if booked.eq_ignore_ascii_case(seat) {
                return Ok(json!({
                    "ok": true,
                    "action": "book",
                    "message": format!("座位 {booked} 预约成功"),
                    "reservation": reservation,
                }));
            }
            return Err(format!(
                "您已有其他座位预约（当前 {booked}），如需更换请使用换座"
            ));
        }
        if landed_on_my {
            // The site accepted the request and showed `/my/`, but no active card
            // appeared. That is an unknown result, not a seat-taken message.
            return Err("预约后未读取到预约记录，请刷新确认学校状态".into());
        }
        let text = plain_text(&body);
        if already_booked(&text) {
            return Err("您已有其他座位预约，请使用换座".into());
        }
        let reason = failure_reason(&text);
        if reason == "预约失败" {
            // No known notice: report the page itself instead of guessing.
            return Err(html_reason("预约结果", &body));
        }
        Err(reason)
    }

    pub async fn change(&self, seat: &str, area: &str, confirm: bool) -> Result<Value, String> {
        validate_seat_area(seat, area)?;
        if !confirm {
            return Ok(change_preview(seat, area));
        }
        self.fetch(
            "/updateseat/",
            &[("kid", seat.to_string()), ("sp", area.to_string())],
            true,
            false,
        )
        .await?;
        // A switch is only confirmed when `/my/` reports the exact target seat.
        match self.current_reservation().await? {
            Some(reservation) => {
                let booked = reservation["seat"].as_str().unwrap_or_default().to_string();
                if booked.eq_ignore_ascii_case(seat) {
                    Ok(json!({
                        "ok": true,
                        "action": "change",
                        "message": format!("已换座到 {booked}"),
                        "reservation": reservation,
                    }))
                } else {
                    Err(format!("换座未生效，当前仍为 {booked}"))
                }
            }
            None => Err("换座未生效，当前没有预约".into()),
        }
    }

    /// 签到 / 离馆 / 回馆 / 取消. `kind` accepts both the public names and the
    /// page/URL names; `reserveId` comes from the last `/my/` read.
    pub async fn action(
        &self,
        kind: &str,
        reserve_id: &str,
        confirm: bool,
    ) -> Result<Value, String> {
        let (param, label) = kind_param(kind).ok_or("不支持的图书馆预约操作")?;
        if !valid_reserve_id(reserve_id) {
            return Err("预约编号无效，请刷新后重试".into());
        }
        if !confirm {
            return Ok(action_preview(kind, param, label, reserve_id));
        }
        self.fetch(
            "/my/",
            &[(param, "1".to_string()), ("ri", reserve_id.to_string())],
            true,
            false,
        )
        .await?;
        let reservation = self.current_reservation().await?;
        if param == "cancel" {
            return match &reservation {
                None => Ok(json!({
                    "ok": true,
                    "action": "cancel",
                    "message": "已取消预约",
                    "reservation": Value::Null,
                })),
                Some(reservation) => {
                    let booked = reservation["seat"].as_str().unwrap_or_default();
                    Err(format!("取消未生效，当前仍为 {booked}"))
                }
            };
        }
        let message = if reservation.is_some() {
            "操作已提交，已重新读取最新状态"
        } else {
            "操作已提交，但未读取到当前预约，请到学校系统确认"
        };
        Ok(json!({
            "ok": true,
            "action": kind,
            "verified": false,
            "message": message,
            "reservation": reservation,
        }))
    }

    /// Current campus from `/modify`. Not wired to the page yet: the floor list
    /// is fixed, so this only documents the account's school setting. The CSRF
    /// token on the same page is only needed for changing the campus, which is
    /// out of scope.
    #[allow(dead_code)]
    pub async fn campus(&self) -> Result<Value, String> {
        let (_, bytes) = self.fetch("/modify", &[], true, false).await?;
        let html = String::from_utf8_lossy(&bytes);
        if looks_like_login(&html) {
            return Err(SESSION_EXPIRED.into());
        }
        Ok(parse_campus(&html))
    }
}

// ---- command-facing wrappers -------------------------------------------------

pub async fn my_reservations(account: &Account) -> Result<Value, String> {
    Client::connect(account)?.my_reservations().await
}

pub async fn seats(account: &Account, floor: &str, area: &str) -> Result<Value, String> {
    Client::connect(account)?.seats(floor, area).await
}

pub async fn book(
    account: &Account,
    seat: &str,
    area: &str,
    confirm: bool,
) -> Result<Value, String> {
    validate_seat_area(seat, area)?;
    if !confirm {
        return Ok(book_preview(seat, area));
    }
    Client::connect(account)?.book(seat, area, true).await
}

pub async fn change(
    account: &Account,
    seat: &str,
    area: &str,
    confirm: bool,
) -> Result<Value, String> {
    validate_seat_area(seat, area)?;
    if !confirm {
        return Ok(change_preview(seat, area));
    }
    Client::connect(account)?.change(seat, area, true).await
}

pub async fn action(
    account: &Account,
    kind: &str,
    reserve_id: &str,
    confirm: bool,
) -> Result<Value, String> {
    let (param, label) = kind_param(kind).ok_or("不支持的图书馆预约操作")?;
    if !valid_reserve_id(reserve_id) {
        return Err("预约编号无效，请刷新后重试".into());
    }
    if !confirm {
        return Ok(action_preview(kind, param, label, reserve_id));
    }
    Client::connect(account)?
        .action(kind, reserve_id, true)
        .await
}

// ---- previews ----------------------------------------------------------------

fn book_preview(seat: &str, area: &str) -> Value {
    json!({
        "preview": true,
        "action": "book",
        "seat": seat,
        "area": area,
        "message": "确认后才会预约该座位，结果不明时不会自动重试",
    })
}

fn change_preview(seat: &str, area: &str) -> Value {
    json!({
        "preview": true,
        "action": "change",
        "seat": seat,
        "area": area,
        "message": "确认后才会换成该座位，结果不明时不会自动重试",
    })
}

fn action_preview(kind: &str, param: &str, label: &str, reserve_id: &str) -> Value {
    let message = if param == "cancel" {
        "确认后才会取消预约，取消后不可撤回"
    } else {
        "确认后才会提交该操作，结果不明时不会自动重试"
    };
    json!({
        "preview": true,
        "action": kind,
        "label": label,
        "reserveId": reserve_id,
        "message": message,
    })
}

// ---- pure parsing ------------------------------------------------------------

fn looks_like_login(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    lower.contains("cas/login")
        || lower.contains("oauth2url")
        || lower.contains("统一身份")
        || page_title(html).is_some_and(|title| title.contains("登录") || title.contains("认证"))
}

fn login_form(doc: &Html) -> bool {
    doc.select(
        &Selector::parse("input[type=password],form[action^='/auth/login/']")
            .expect("fixed selector"),
    )
    .next()
    .is_some()
}

fn page_title(html: &str) -> Option<&str> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<title>")? + "<title>".len();
    let end = lower[start..].find("</title>")? + start;
    Some(html[start..end].trim())
}

fn decode_entities(input: &str) -> String {
    input
        .replace("&#39;", "'")
        .replace("&#039;", "'")
        .replace("&apos;", "'")
        .replace("&quot;", "\"")
        .replace("&nbsp;", "\u{a0}")
        .replace("&#160;", "\u{a0}")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn is_my_page(url: &Url) -> bool {
    let path = url.path();
    matches!(path, "/my" | "/my/" | "/seat/my" | "/seat/my/")
}

fn parse_seat_line(inner: &str) -> Option<(String, String)> {
    let raw = seat_line_re().captures(inner)?.get(1)?.as_str();
    let text = decode_entities(raw).trim().to_string();
    let (area, seat) = text.rsplit_once('\u{a0}')?;
    let area = area.trim();
    let seat = seat.trim();
    if area.is_empty() || seat.is_empty() {
        return None;
    }
    Some((area.to_string(), seat.to_string()))
}

fn parse_status(card: &ElementRef<'_>) -> String {
    let Ok(selector) = Selector::parse(".cta-button h3") else {
        return String::new();
    };
    let mut fallback = String::new();
    for node in card.select(&selector) {
        let text = node.text().collect::<String>();
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        if node.value().attr("class").is_none() {
            return text.to_string();
        }
        if fallback.is_empty() {
            fallback = text.to_string();
        }
    }
    fallback
}

fn parse_actions(html: &str, final_url: &str) -> (String, Vec<Value>) {
    let decoded = decode_entities(html);
    let mut reserve_id = String::new();
    let mut present: Vec<&'static str> = Vec::new();
    for capture in confirm_re().captures_iter(&decoded) {
        let page_action = capture
            .get(1)
            .map(|value| value.as_str())
            .unwrap_or_default();
        if reserve_id.is_empty() {
            if let Some(id) = capture.get(2) {
                reserve_id = id.as_str().to_string();
            }
        }
        if let Some((_, kind, _)) = PAGE_ACTIONS
            .iter()
            .find(|(action, _, _)| *action == page_action)
        {
            if !present.contains(kind) {
                present.push(*kind);
            }
        }
    }
    if reserve_id.is_empty() {
        if let Some(capture) = ri_re().captures(final_url) {
            if let Some(id) = capture.get(1) {
                reserve_id = id.as_str().to_string();
            }
        }
    }
    let actions = PAGE_ACTIONS
        .iter()
        .filter(|(_, kind, _)| present.contains(kind))
        .map(|(_, kind, label)| json!({"kind": *kind, "label": *label}))
        .collect();
    (reserve_id, actions)
}

// A maintenance page, an unrecognised card or an unparseable login page
// must never authorize a booking in place of an existing reservation.
fn confirmed_empty(doc: &Html) -> bool {
    let select = |s| Selector::parse(s).expect("fixed selector");
    if doc
        .select(&select(
            ".well, [onclick*=showConfirmModal], a[href*='?cancel=']",
        ))
        .next()
        .is_some()
    {
        return false;
    }
    let history = doc.select(&select("div.notwell")).collect::<Vec<_>>();
    if [".cta-contents", ".cta-button"]
        .iter()
        .any(|key| doc.select(&select(key)).count() != history.len())
    {
        return false;
    }
    if history.is_empty() {
        return doc
            .select(&select("p,div,h3,h4,span,center,body"))
            .any(|n| {
                matches!(
                    n.text()
                        .collect::<String>()
                        .trim()
                        .trim_end_matches(['。', '！', '!']),
                    "暂无预约"
                        | "没有预约"
                        | "无预约"
                        | "当前暂无预约"
                        | "暂无预约记录"
                        | "暂无入馆申请"
                )
            });
    }
    let status = select(".cta-button h3");
    history.iter().all(|card| {
        let labels = card
            .select(&status)
            .map(|n| n.text().collect::<String>().trim().to_owned())
            .collect::<Vec<_>>();
        matches!(
            labels.first().map(String::as_str),
            Some(
                "超时未入馆"
                    | "已取消"
                    | "已取消预约"
                    | "正常离馆"
                    | "已离馆"
                    | "已结束"
                    | "已违约"
                    | "已失效"
                    | "超时取消"
                    | "已签退"
                    | "已退座"
            )
        ) && (labels.len() == 1 || (labels.len() == 2 && labels[1] == "查看详情信息"))
            && card
                .select(&select(".cta-title"))
                .any(|node| node.text().collect::<String>().contains("预约座位"))
            && parse_seat_line(&card.inner_html()).is_some()
    })
}

/// `/my/` is HTML and the active card is `div.well`. `Ok(None)` means the page
/// has no active reservation; a card whose seat line cannot be read is an error
/// rather than a silent "no booking".
fn parse_my_page(html: &str, final_url: &str) -> Result<Option<Value>, String> {
    if looks_like_login(html) {
        return Err(SESSION_EXPIRED.into());
    }
    let doc = Html::parse_document(html);
    let selector = Selector::parse("div.well").map_err(|_| "图书馆预约页选择器无效")?;
    let mut cards = doc.select(&selector);
    let unknown = "无法核实当前图书馆预约，请刷新后再试";
    if login_form(&doc) {
        return Err(SESSION_EXPIRED.into());
    }
    let Some(card) = cards.next() else {
        return if confirmed_empty(&doc) {
            Ok(None)
        } else {
            Err(unknown.into())
        };
    };
    if cards.next().is_some() {
        return Err(unknown.into());
    }
    let (area, seat) =
        parse_seat_line(&card.inner_html()).ok_or("图书馆预约页结构无法识别，无法读取座位号")?;
    let status = parse_status(&card);
    let (reserve_id, actions) = parse_actions(html, final_url);
    Ok(Some(json!({
        "area": area,
        "seat": seat,
        "status": status,
        "reserveId": reserve_id,
        "actions": actions,
    })))
}

fn parse_campus(html: &str) -> Value {
    let doc = Html::parse_document(html);
    let Ok(selector) = Selector::parse("select#rplace option") else {
        return json!({"campus": Value::Null, "campuses": []});
    };
    let mut campuses = Vec::new();
    let mut current = None;
    for option in doc.select(&selector) {
        let id = option.value().attr("value").unwrap_or_default().trim();
        if id.is_empty() {
            continue;
        }
        let name = option.text().collect::<String>().trim().to_string();
        if option.value().attr("selected").is_some() {
            current = Some(id.to_string());
        }
        campuses.push(json!({"id": id, "name": name}));
    }
    json!({"campus": current, "campuses": campuses})
}

fn parse_json(label: &str, bytes: &[u8]) -> Result<Value, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{label}返回了无法识别的编码"))?;
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with('<') {
        return Err(html_reason(label, text));
    }
    serde_json::from_str(trimmed).map_err(|_| format!("{label}返回了无法解析的数据"))
}

fn html_reason(label: &str, body: &str) -> String {
    if looks_like_login(body) || login_form(&Html::parse_document(body)) {
        return SESSION_EXPIRED.into();
    }
    match page_title(body) {
        Some(title) if !title.is_empty() => format!("{label}返回了网页而不是数据（{title}）"),
        _ => format!("{label}返回了网页而不是数据"),
    }
}

fn build_seats(floor: &str, area: &str, spaces: &Value, seats: &Value) -> Result<Value, String> {
    let names = area_names(spaces)?;
    let mut stats = stats_map(spaces.get("scount"));
    for (code, value) in stats_map(seats.get("scount")) {
        stats.insert(code, value);
    }
    let mut rows = Vec::new();
    for (code, name) in names {
        let (total, free) = stats.get(&code).copied().unwrap_or((0, 0));
        rows.push(json!({"code": code, "name": name, "total": total, "free": free}));
    }
    let area_name = rows
        .iter()
        .find(|row| row.get("code").and_then(Value::as_str) == Some(area))
        .and_then(|row| row.get("name").and_then(Value::as_str))
        .unwrap_or_default()
        .to_string();
    let stats_rows: Vec<Value> = stats
        .iter()
        .map(|(code, (total, free))| json!({"code": code, "total": total, "free": free}))
        .collect();
    Ok(json!({
        "floor": floor,
        "area": area,
        "areaName": area_name,
        "areas": rows,
        "seats": seat_rows(seats)?,
        "stats": stats_rows,
    }))
}

fn area_names(spaces: &Value) -> Result<Vec<(String, String)>, String> {
    let map = spaces
        .get("sp")
        .and_then(Value::as_object)
        .ok_or("楼层区域数据格式已变化（缺少 sp）")?;
    let names: Vec<(String, String)> = map
        .iter()
        .filter_map(|(code, name)| {
            let name = name.as_str()?.trim();
            (super::library::valid_area(code) && !name.is_empty())
                .then(|| (code.clone(), name.to_string()))
        })
        .collect();
    if names.is_empty() && !map.is_empty() {
        return Err("楼层区域数据格式已变化（sp 中没有区域名）".into());
    }
    Ok(names)
}

fn counts(value: &Value) -> Vec<Value> {
    stats_map(value.get("scount"))
        .into_iter()
        .map(|(code, (total, free))| json!({"code":code,"total":total,"free":free}))
        .collect()
}

fn stats_map(value: Option<&Value>) -> BTreeMap<String, (i64, i64)> {
    let mut out = BTreeMap::new();
    let Some(map) = value.and_then(Value::as_object) else {
        return out;
    };
    for (code, value) in map {
        let Some(list) = value.as_array() else {
            continue;
        };
        let (Some(total), Some(free)) =
            (list.first().and_then(as_i64), list.get(1).and_then(as_i64))
        else {
            continue;
        };
        if code.is_empty() || total < 0 || !(0..=total).contains(&free) {
            continue;
        }
        out.insert(code.clone(), (total, free));
    }
    out
}

fn seat_rows(value: &Value) -> Result<Vec<Value>, String> {
    let map = value
        .get("seat")
        .and_then(Value::as_object)
        .ok_or("座位数据格式已变化（缺少 seat）")?;
    let mut rows: Vec<(String, i64)> = map
        .iter()
        .filter_map(|(id, status)| as_i64(status).map(|status| (id.clone(), status)))
        .collect();
    if rows.len() != map.len() || rows.iter().any(|(id, _)| !valid_seat(id)) {
        return Err("座位数据格式已变化（seat 中有无法识别的编号或状态）".into());
    }
    rows.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(rows
        .into_iter()
        .map(|(id, status)| json!({"id": id, "free": status == 0, "status": status}))
        .collect())
}

fn as_i64(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str()?.trim().parse().ok())
}

fn plain_text(html: &str) -> String {
    tag_re()
        .replace_all(&decode_entities(html), " ")
        .into_owned()
}

fn already_booked(text: &str) -> bool {
    ["已有预约", "已预约", "换座", "已经预约", "存在预约"]
        .iter()
        .any(|token| text.contains(token))
}

fn failure_reason(text: &str) -> String {
    if text.contains("30分钟") || text.contains("30 分钟") {
        "30 分钟内不能重复预约".into()
    } else if text.contains("已被预约") || text.contains("已被占") {
        "该座位已被他人预约".into()
    } else if already_booked(text) {
        "您已有其他座位预约，请使用换座".into()
    } else if text.contains("不在预约时间") || text.contains("未开放") {
        "当前不在预约开放时间".into()
    } else if text.contains("维护") {
        "系统维护中".into()
    } else {
        "预约失败".into()
    }
}

// ---- regexes -----------------------------------------------------------------

fn confirm_re() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| {
        regex::Regex::new(
            r#"showConfirmModal\(\s*['"][^'"]*['"]\s*,\s*['"](\w+)['"]\s*,\s*['"](\d+)['"]\s*\)"#,
        )
        .expect("confirm regex")
    })
}

fn ri_re() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"[?&]ri=(\d+)").expect("reserve id regex"))
}

fn seat_line_re() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| {
        regex::Regex::new(r"(?is)<hr\b[^>]*>\s*([^<\r\n]+)").expect("seat line regex")
    })
}

fn tag_re() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"(?s)<[^>]*>").expect("tag regex"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MY_URL: &str = "http://rg.lib.xjtu.edu.cn:8086/my/";
    const CANCEL_BTN: &str = r#"<a class="btn btn-lg btn-block btn-primary">取消预约</a>"#;

    fn card_html(area: &str, seat: &str, status: &str, buttons: &str, class: &str) -> String {
        format!(
            r#"
            <div class="{class}">
            <div class="row">
              <div class="col-md-9 cta-contents">
                <h4>2026-08-22</h4><h4>创新港图书资料中心</h4><br>
                <h3 class="cta-title">业务类型:&nbsp;预约座位<br>
                <hr>{area}&nbsp;{seat}
                <h4><a href="/updateseat">我想换座</a></h4>
              </div>
              <div class="col-md-3 cta-button"><center>
                <h4>预约状态:</h4><h3>{status}</h3>
                {buttons}
              </center></div>
            </div></div></div></div></div></div>
            "#
        )
    }

    fn active_html() -> String {
        card_html("北楼二层外文库（东）", "A101", "已预约", CANCEL_BTN, "well")
            + r#"
        <script>showConfirmModal('确认', 'cancel', '88')</script>
        <script>showConfirmModal('确认您已到馆?', 'ruguan1', '88')</script>
        "#
    }

    #[test]
    fn maps_public_kinds_to_the_real_query_keys() {
        assert_eq!(kind_param("cancel"), Some(("cancel", "取消预约")));
        assert_eq!(kind_param("checkin"), Some(("firstruguan", "入馆签到")));
        assert_eq!(kind_param("ruguan1"), Some(("firstruguan", "入馆签到")));
        assert_eq!(kind_param("leave"), Some(("midleave", "中途离开")));
        assert_eq!(kind_param("return"), Some(("midreturn", "中途返回")));
        assert_eq!(kind_param("midreturn"), Some(("midreturn", "中途返回")));
        assert_eq!(kind_param("unknown"), None);
    }

    #[test]
    fn validates_seats_and_reserve_ids() {
        assert!(valid_seat("A101"));
        assert!(valid_seat("098"));
        assert!(!valid_seat(""));
        assert!(!valid_seat("A 101"));
        assert!(!valid_seat("座位/../x"));
        assert!(valid_reserve_id("88"));
        assert!(!valid_reserve_id("8a"));
        assert!(!valid_reserve_id(""));
    }

    #[test]
    fn parses_active_reservation_and_present_actions() {
        let value = parse_my_page(&active_html(), MY_URL)
            .unwrap()
            .expect("reservation");
        assert_eq!(value["area"], "北楼二层外文库（东）");
        assert_eq!(value["seat"], "A101");
        assert_eq!(value["status"], "已预约");
        assert_eq!(value["reserveId"], "88");
        assert_eq!(value["actions"][0]["kind"], "cancel");
        assert_eq!(value["actions"][0]["label"], "取消预约");
        assert_eq!(value["actions"][1]["kind"], "checkin");
        assert_eq!(value["actions"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn no_active_card_means_no_reservation() {
        assert!(parse_my_page("<div>暂无预约</div>", MY_URL)
            .unwrap()
            .is_none());
        let history = card_html("北楼二层外文库（东）", "D004", "超时未入馆", "", "notwell");
        assert!(parse_my_page(&history, MY_URL).unwrap().is_none());
    }

    #[test]
    fn unknown_records_never_imply_permission_to_book() {
        assert!(parse_my_page("<div>维护</div>", MY_URL).is_err());
        assert!(parse_my_page(&(active_html() + &active_html()), MY_URL).is_err());
        assert_eq!(
            parse_my_page("<form><input type=password></form>", MY_URL).unwrap_err(),
            SESSION_EXPIRED
        );
        assert!(parse_my_page("<p>暂无入馆申请。</p>", MY_URL)
            .unwrap()
            .is_none());
        let old = card_html("东", "001", "已签退", "", "notwell")
            .replace("已签退</h3>", "已签退</h3><h3>查看详情信息</h3>");
        assert!(parse_my_page(&old, MY_URL).unwrap().is_none());
        assert!(parse_my_page(&old.replace("已签退", "使用中"), MY_URL).is_err());
        assert!(seat_rows(&json!({"seat":{"001":0,"002":"?"}})).is_err());
    }

    #[test]
    fn malformed_active_card_is_an_error_not_an_empty_answer() {
        let html = r#"<div class="well"><div class="cta-button"><h3>已预约</h3></div></div>"#;
        let error = parse_my_page(html, MY_URL).unwrap_err();
        assert!(error.contains("结构无法识别"), "{error}");
    }

    #[test]
    fn webvpn_entity_quoted_actions_are_decoded() {
        let html = card_html("北楼二层外文库（东）", "D004", "待入馆", CANCEL_BTN, "well")
            + r#"
        <a onclick="eval(vpn_rewrite_js((function () { showConfirmModal(&#39;确认您已到馆?&#39;, &#39;ruguan1&#39;, &#39;4953117&#39;); })))">线上签到</a>
        "#;
        let value = parse_my_page(&html, ".../my/")
            .unwrap()
            .expect("reservation");
        assert_eq!(value["seat"], "D004");
        assert_eq!(value["reserveId"], "4953117");
        assert_eq!(value["actions"][0]["kind"], "checkin");
    }

    #[test]
    fn reserve_id_falls_back_to_the_page_url() {
        let html = card_html("北楼二层外文库（东）", "D004", "已预约", "", "well");
        let value = parse_my_page(&html, "http://rg.lib.xjtu.edu.cn:8086/my/?cancel=1&ri=42")
            .unwrap()
            .expect("reservation");
        assert_eq!(value["reserveId"], "42");
    }

    #[test]
    fn in_service_card_only_exposes_leave_and_return() {
        let html = card_html(
            "创新港图书资料中心一层阅览区（西）",
            "098",
            "使用中",
            r#"<a class="btn">中途离开</a><a class="btn">中途返回</a>"#,
            "well",
        ) + r#"
        <script>showConfirmModal('确认', 'leave', '77')</script>
        <script>showConfirmModal('确认', 'return', '77')</script>
        "#;
        let value = parse_my_page(&html, MY_URL).unwrap().expect("reservation");
        let kinds: Vec<_> = value["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|action| action["kind"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["leave", "return"]);
    }

    #[test]
    fn builds_areas_seats_and_stats_from_both_reads() {
        let spaces = json!({
            "sp": {"north2east": "北楼二层", "north2west": "北楼二层（西）"},
            "scount": {"north2east": [30, 12], "north2west": [10, 3]},
        });
        let seats = json!({
            "seat": {"A102": 1, "A101": 0},
            "scount": {"north2east": ["30", "12"]},
        });
        let value = build_seats("xingqing2floor", "north2east", &spaces, &seats).unwrap();
        assert_eq!(value["floor"], "xingqing2floor");
        assert_eq!(value["areaName"], "北楼二层");
        assert_eq!(value["seats"][0]["id"], "A101");
        assert_eq!(value["seats"][0]["free"], true);
        assert_eq!(value["seats"][1]["free"], false);
        assert_eq!(value["areas"][0]["free"], 12);
        assert_eq!(value["stats"][0]["code"], "north2east");
    }

    #[test]
    fn unexpected_json_shapes_report_the_missing_field() {
        let spaces = json!({"sp": {"north2east": "北楼二层"}});
        let error = build_seats("xingqing2floor", "north2east", &spaces, &json!({})).unwrap_err();
        assert!(error.contains("seat"), "{error}");

        let error = build_seats(
            "xingqing2floor",
            "north2east",
            &json!({}),
            &json!({"seat": {}}),
        )
        .unwrap_err();
        assert!(error.contains("sp"), "{error}");
    }

    #[test]
    fn unreadable_area_and_seat_entries_are_reported() {
        let error = build_seats(
            "xingqing2floor",
            "north2east",
            &json!({"sp": {"north2east": 1}}),
            &json!({"seat": {}}),
        )
        .unwrap_err();
        assert!(error.contains("区域名"), "{error}");

        let error = build_seats(
            "xingqing2floor",
            "north2east",
            &json!({"sp": {}}),
            &json!({"seat": {"A101": "?"}}),
        )
        .unwrap_err();
        assert!(error.contains("状态"), "{error}");
    }

    #[test]
    fn html_json_replies_name_the_reason() {
        assert_eq!(
            parse_json("座位状态", b"<form><input type=password></form>").unwrap_err(),
            SESSION_EXPIRED
        );
        assert!(parse_json("座位状态", br#"{"seat": {}}"#).is_ok());
        let error = parse_json(
            "座位状态",
            b"<html><head><title>\xe7\xbb\x9f\xe4\xb8\x80\xe8\xba\xab\xe4\xbb\xbd\xe8\xae\xa4\xe8\xaf\x81</title></head></html>",
        )
        .unwrap_err();
        assert_eq!(error, SESSION_EXPIRED);

        let error = parse_json(
            "座位状态",
            b"<html><title>\xe7\xbb\xb4\xe6\x8a\xa4\xe4\xb8\xad</title></html>",
        )
        .unwrap_err();
        assert!(error.contains("网页"), "{error}");
    }

    #[test]
    fn failure_reasons_stay_specific() {
        assert_eq!(failure_reason("该座位已被预约"), "该座位已被他人预约");
        assert_eq!(
            failure_reason("30分钟内不能重复预约"),
            "30 分钟内不能重复预约"
        );
        assert_eq!(failure_reason("当前不在预约时间"), "当前不在预约开放时间");
        assert_eq!(failure_reason("系统维护中"), "系统维护中");
        assert_eq!(failure_reason("未知错误"), "预约失败");
    }

    #[test]
    fn reads_the_selected_campus_from_modify() {
        let value = parse_campus(
            r#"<select id="rplace"><option value="west" selected>雁塔</option><option value="east">兴庆</option></select>"#,
        );
        assert_eq!(value["campus"], "west");
        assert_eq!(value["campuses"].as_array().unwrap().len(), 2);
        assert_eq!(value["campuses"][0]["name"], "雁塔");
    }
}
