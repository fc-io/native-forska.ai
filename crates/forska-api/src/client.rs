use std::{env, fmt, time::Duration};

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::types::{
    ArticlesPage, CountResponse, DataEnvelope, DetailResponse, ListQuery, Project, ReviewsWarnings,
};

/// Ports of the primary and secondary runtime profiles' API servers.
const DEFAULT_BASE_URLS: [&str; 2] = ["http://127.0.0.1:3001", "http://127.0.0.1:3101"];
/// Detail responses carry whole full texts.
const MAX_BODY_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub enum ApiError {
    /// The server could not be reached.
    Connect(String),
    /// A non-success status; the server sends thrown errors as plain text.
    Status {
        status: u16,
        message: String,
    },
    /// The list cursor no longer matches the review index; start over
    /// without a cursor.
    CursorInvalid,
    Decode(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::Connect(message) => write!(f, "could not reach the server: {message}"),
            ApiError::Status { status, message } => write!(f, "HTTP {status}: {message}"),
            ApiError::CursorInvalid => write!(f, "the review index changed; reload the list"),
            ApiError::Decode(message) => write!(f, "unexpected response: {message}"),
        }
    }
}

impl std::error::Error for ApiError {}

pub type Result<T> = std::result::Result<T, ApiError>;

/// Where review data comes from. Calls block, so run them off the UI thread.
pub trait Backend: Send + Sync + 'static {
    /// A short description for the status bar.
    fn describe(&self) -> String;
    fn projects(&self) -> Result<Vec<Project>>;
    fn warnings(&self, project_id: &str) -> Result<ReviewsWarnings>;
    fn articles(&self, query: &ListQuery, cursor: Option<&str>) -> Result<ArticlesPage>;
    fn count(&self, query: &ListQuery) -> Result<CountResponse>;
    fn detail(&self, project_id: &str, article_id: &str) -> Result<DetailResponse>;
}

/// The forska.ai API over HTTP. There is no auth; the server binds 127.0.0.1.
pub struct HttpBackend {
    base_url: String,
    agent: ureq::Agent,
}

impl HttpBackend {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self::with_timeout(base_url, Duration::from_secs(60))
    }

    fn with_timeout(base_url: impl Into<String>, timeout: Duration) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .timeout_connect(Some(Duration::from_millis(500)))
            .http_status_as_error(false)
            .build()
            .into();
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            agent,
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// `FORSKA_API_URL` if set, else the first runtime profile whose API
    /// answers `/api/runtime/ready`, else the primary profile's URL.
    pub fn discover() -> Self {
        if let Ok(url) = env::var("FORSKA_API_URL") {
            let url = url.trim();
            if !url.is_empty() {
                return Self::new(url);
            }
        }
        DEFAULT_BASE_URLS
            .iter()
            .find(|url| Self::with_timeout(**url, Duration::from_secs(2)).is_ready())
            .map(|url| Self::new(*url))
            .unwrap_or_else(|| Self::new(DEFAULT_BASE_URLS[0]))
    }

    fn is_ready(&self) -> bool {
        self.get::<Value>("/api/runtime/ready").is_ok()
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let response = self
            .agent
            .get(format!("{}{path}", self.base_url))
            .header("Accept", "application/json")
            .call();
        let (status, body) = read(response)?;
        decode(status, &body)
    }

    fn post<T: DeserializeOwned>(&self, path: &str, body: &Value) -> Result<(u16, T)> {
        let response = self
            .agent
            .post(format!("{}{path}", self.base_url))
            .header("Accept", "application/json")
            .send_json(body);
        let (status, text) = read(response)?;
        if status == 409 {
            // An archived project's detail is a JSON body with status 409.
            return parse(&text).map(|value| (status, value));
        }
        decode(status, &text).map(|value| (status, value))
    }
}

impl Backend for HttpBackend {
    fn describe(&self) -> String {
        self.base_url.clone()
    }

    fn projects(&self) -> Result<Vec<Project>> {
        Ok(self
            .get::<DataEnvelope<Vec<Project>>>("/api/projects")?
            .data)
    }

    fn warnings(&self, project_id: &str) -> Result<ReviewsWarnings> {
        let body = json!({ "projectId": project_id });
        let (_, envelope) =
            self.post::<DataEnvelope<ReviewsWarnings>>("/api/projectsreviewswarnings", &body)?;
        Ok(envelope.data)
    }

    fn articles(&self, query: &ListQuery, cursor: Option<&str>) -> Result<ArticlesPage> {
        let result = self.post::<ArticlesPage>("/api/articlesreviews", &query.body(cursor));
        match result {
            Ok((_, page)) => Ok(page),
            Err(ApiError::Status { message, .. })
                if message.contains("cursorInvalid")
                    || message.contains("filterSignatureMismatch") =>
            {
                Err(ApiError::CursorInvalid)
            }
            Err(error) => Err(error),
        }
    }

    fn count(&self, query: &ListQuery) -> Result<CountResponse> {
        let mut body = query.body(None);
        if let Some(object) = body.as_object_mut() {
            object.remove("page");
        }
        Ok(self
            .post::<CountResponse>("/api/articlesreviewscount", &body)?
            .1)
    }

    fn detail(&self, project_id: &str, article_id: &str) -> Result<DetailResponse> {
        let body = json!({ "projectId": project_id, "articleId": article_id });
        Ok(self.post::<DetailResponse>("/api/projectsreview", &body)?.1)
    }
}

fn read(
    response: std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<(u16, String)> {
    let mut response = response.map_err(|error| ApiError::Connect(error.to_string()))?;
    let status = response.status().as_u16();
    let text = response
        .body_mut()
        .with_config()
        .limit(MAX_BODY_BYTES)
        .read_to_string()
        .map_err(|error| ApiError::Connect(error.to_string()))?;
    Ok((status, text))
}

fn decode<T: DeserializeOwned>(status: u16, text: &str) -> Result<T> {
    if !(200..300).contains(&status) {
        return Err(ApiError::Status {
            status,
            message: error_message(text),
        });
    }
    parse(text)
}

fn parse<T: DeserializeOwned>(text: &str) -> Result<T> {
    serde_json::from_str(text).map_err(|error| ApiError::Decode(error.to_string()))
}

/// Error bodies are plain text, or JSON with `error` (proxy failures) or
/// `message`/`summary` (validation).
fn error_message(text: &str) -> String {
    if let Ok(value) = serde_json::from_str::<Value>(text) {
        for key in ["error", "summary", "message"] {
            if let Some(message) = value.get(key).and_then(Value::as_str) {
                return message.to_string();
            }
        }
    }
    let text = text.trim();
    if text.is_empty() {
        "empty response".to_string()
    } else {
        text.chars().take(300).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_messages_from_text_and_json() {
        assert_eq!(error_message("Project not found"), "Project not found");
        assert_eq!(
            error_message(r#"{"data":null,"error":"DuckDB owner proxy target unavailable"}"#),
            "DuckDB owner proxy target unavailable"
        );
        assert_eq!(error_message("  "), "empty response");
    }

    #[test]
    fn unreachable_server_is_a_connect_error() {
        // Port 9 (discard) is closed on a developer machine.
        let backend = HttpBackend::with_timeout("http://127.0.0.1:9", Duration::from_secs(1));
        assert!(matches!(backend.projects(), Err(ApiError::Connect(_))));
    }
}
