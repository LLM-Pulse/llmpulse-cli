use std::time::{Duration, Instant};

use reqwest::{Client as HttpClient, Method, header};
use serde_json::Value;

use crate::{
    VERSION,
    config::ResolvedConfig,
    error::{CliError, Result},
};

#[derive(Clone)]
pub struct ApiClient {
    http: HttpClient,
    config: ResolvedConfig,
}

#[derive(Clone, Debug)]
pub struct ApiResponse {
    pub data: Value,
    pub status: u16,
}

impl ApiClient {
    pub fn new(config: ResolvedConfig) -> Result<Self> {
        if config.api_key.is_empty() {
            return Err(CliError::Api {
                code: "ERR_MISSING_AUTH".into(),
                message: "No API key configured".into(),
                status: 401,
                request_id: None,
                meta: None,
            });
        }

        let mut headers = header::HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            header::HeaderValue::from_str(&format!("Bearer {}", config.api_key)).map_err(|_| {
                CliError::Config("The API key contains invalid header characters".into())
            })?,
        );
        headers.insert(
            header::ACCEPT,
            header::HeaderValue::from_static("application/json"),
        );

        let http = HttpClient::builder()
            .default_headers(headers)
            .user_agent(format!("llmpulse-cli/{VERSION}"))
            .timeout(Duration::from_secs(120))
            .build()?;
        Ok(Self { http, config })
    }

    pub fn project_id(&self) -> Result<u64> {
        self.config.project_id.ok_or_else(|| {
            CliError::Usage(
                "--project-id is required. Set a default with: llmpulse config set default_project_id <id>"
                    .into(),
            )
        })
    }

    pub async fn get(&self, path: &str, query: &[(String, String)]) -> Result<ApiResponse> {
        self.request(Method::GET, path, query, None).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<ApiResponse> {
        self.request(Method::POST, path, &[], Some(body)).await
    }

    pub async fn put(&self, path: &str, body: Value) -> Result<ApiResponse> {
        self.request(Method::PUT, path, &[], Some(body)).await
    }

    pub async fn patch(&self, path: &str, body: Value) -> Result<ApiResponse> {
        self.request(Method::PATCH, path, &[], Some(body)).await
    }

    pub async fn delete(&self, path: &str, query: &[(String, String)]) -> Result<ApiResponse> {
        self.request(Method::DELETE, path, query, None).await
    }

    pub async fn request(
        &self,
        method: Method,
        path: &str,
        query: &[(String, String)],
        body: Option<Value>,
    ) -> Result<ApiResponse> {
        let url = self.url(path);
        let mut request = self.http.request(method.clone(), &url).query(query);
        if let Some(body) = &body {
            request = request.json(body);
        }
        self.send(&method, &url, request, body.as_ref()).await
    }

    /// A multipart/form-data POST: the text fields, then the file as a part
    /// named `file`. Built by hand, so the CLI needs no multipart dependency.
    pub async fn post_file(
        &self,
        path: &str,
        fields: &[(&str, String)],
        file_name: &str,
        bytes: Vec<u8>,
    ) -> Result<ApiResponse> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        let mut boundary = format!("llmpulse-cli-{}-{nanos:x}", std::process::id());
        while bytes
            .windows(boundary.len())
            .any(|window| window == boundary.as_bytes())
        {
            boundary.push('x');
        }
        let file_name: String = file_name
            .chars()
            .filter(|c| !matches!(c, '"' | '\\' | '\r' | '\n'))
            .collect();

        let mut body = Vec::with_capacity(bytes.len() + 512);
        for (name, value) in fields {
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
                )
                .as_bytes(),
            );
        }
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\n\
                 Content-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(&bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        let url = self.url(path);
        let request = self
            .http
            .post(&url)
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(body);
        self.send(&Method::POST, &url, request, None).await
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.config.base_url.trim_end_matches('/'), path)
    }

    async fn send(
        &self,
        method: &Method,
        url: &str,
        request: reqwest::RequestBuilder,
        body: Option<&Value>,
    ) -> Result<ApiResponse> {
        let started = Instant::now();
        if self.config.verbose {
            eprintln!("{method} {url}");
            if let Some(body) = body {
                eprintln!("{body}");
            }
        }

        let response = request.send().await?;
        let status = response.status();
        let status_text = status.canonical_reason().unwrap_or("Unknown status");
        let bytes = response.bytes().await?;
        let data = if bytes.is_empty() {
            Value::Object(Default::default())
        } else {
            serde_json::from_slice(&bytes).map_err(|error| CliError::Api {
                code: format!("HTTP_{}", status.as_u16()),
                message: format!("The API returned a non-JSON response: {error}"),
                status: status.as_u16(),
                request_id: None,
                meta: None,
            })?
        };

        if self.config.verbose {
            eprintln!(
                "{} {} ({}ms)",
                status.as_u16(),
                status_text,
                started.elapsed().as_millis()
            );
            if let Some(request_id) = data.get("request_id").and_then(Value::as_str) {
                eprintln!("Request ID: {request_id}");
            }
        }

        if !status.is_success() {
            let error = data.get("error");
            return Err(CliError::Api {
                code: error
                    .and_then(|value| value.get("code"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("HTTP_{}", status.as_u16())),
                message: error
                    .and_then(|value| value.get("message"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| status_text.to_owned()),
                status: status.as_u16(),
                request_id: data
                    .get("request_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                meta: error.and_then(|value| value.get("meta")).cloned(),
            });
        }

        Ok(ApiResponse {
            data,
            status: status.as_u16(),
        })
    }
}
