//! Campus run (乐跑) data from the v3 API.
//!
//! The H5 app reaches these pages with `uid`, `school_id`, `token` and `sign`
//! in the URL. With a CAS cookie session those query values should not be
//! needed, but the envelope is still unverified; helpers therefore return the
//! decoded body without reshaping it. Verify with one real term before wiring
//! the UI.
use super::Session;
use serde_json::Value;

const RULE: &str = "bdlp_h5_fitness_test/view/kwdl/runscore_xajt.html";
const TERMS: &str =
    "bdlp_h5_fitness_test/public/index.php/index/extracurricular_activity/getTermList";
const TERM: &str =
    "bdlp_h5_fitness_test/public/index.php/index/extracurricular_activity/getTermScore";
const TERM_DETAIL: &str = "bdlp_h5_fitness_test/public/index.php/index/Run/getTermDetail";
const APPLY_FREE: &str = "v3/index.php/Running/applyFreeRun";

pub(crate) struct Client<'a> {
    pub(super) session: &'a Session,
}

impl Client<'_> {
    /// Terms that have personal run records.
    pub(crate) async fn terms(&self) -> Result<Value, String> {
        self.session.post_data(TERMS, &[]).await
    }

    /// The rule page is a server-rendered HTML document; keep the readable text.
    pub(crate) async fn rule(&self) -> Result<Value, String> {
        let html = self.session.page_text(RULE, &[]).await?;
        let document = scraper::Html::parse_document(&html);
        let selector = scraper::Selector::parse(".rule-item, .tips").unwrap();
        let text = document
            .select(&selector)
            .map(|node| {
                node.text()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        Ok(serde_json::json!({
            "title": "乐跑规则",
            "text": if text.is_empty() { "规则页没有可读文本".to_string() } else { text },
        }))
    }

    async fn latest_term(&self) -> Result<String, String> {
        let terms = self.terms().await?;
        terms
            .as_array()
            .and_then(|rows| rows.first())
            .and_then(|row| row.get("id"))
            .map(|id| id.to_string().trim_matches('"').to_string())
            .ok_or_else(|| "乐跑没有可用的学期".to_string())
    }

    /// This term's totals; the newest term is used when `term_id` is absent.
    pub(crate) async fn term(&self, term_id: Option<&str>) -> Result<Value, String> {
        let term = match term_id {
            Some(id) => id.to_string(),
            None => self.latest_term().await?,
        };
        self.session.post_data(TERM, &[("term_id", &term)]).await
    }

    /// Per-run records for one term, one page at a time.
    pub(crate) async fn term_detail(
        &self,
        term_id: Option<&str>,
        page: u32,
    ) -> Result<Value, String> {
        let term = match term_id {
            Some(id) => id.to_string(),
            None => self.latest_term().await?,
        };
        let page = page.clamp(1, 200).to_string();
        let uid = self.session.uid();
        self.session
            .post_data(
                TERM_DETAIL,
                &[("term_id", &term), ("page", &page), ("visit_uid", &uid)],
            )
            .await
    }

    /// Write: exempt-run application. Preview the request and obtain explicit
    /// confirmation first; never retry automatically.
    pub(crate) async fn apply_free(&self) -> Result<Value, String> {
        self.session.post_v3(APPLY_FREE, &[]).await
    }
}
