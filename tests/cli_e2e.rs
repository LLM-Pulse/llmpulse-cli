use std::{
    io::{Read, Write},
    net::TcpListener,
    process::Command,
    sync::mpsc,
    thread,
    time::Duration,
};

#[derive(Debug)]
struct CapturedRequest {
    method: String,
    path: String,
    authorization: Option<String>,
    body: String,
}

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_llmpulse")
}

fn mock_server(
    status: u16,
    response_body: &'static str,
) -> (
    String,
    mpsc::Receiver<CapturedRequest>,
    thread::JoinHandle<()>,
) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (sender, receiver) = mpsc::channel();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut bytes = Vec::new();
        let mut buffer = [0_u8; 4096];
        loop {
            let count = stream.read(&mut buffer).unwrap_or(0);
            if count == 0 {
                break;
            }
            bytes.extend_from_slice(&buffer[..count]);
            if request_is_complete(&bytes) {
                break;
            }
        }
        let raw = String::from_utf8(bytes).unwrap();
        let (headers, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
        let mut lines = headers.lines();
        let request_line = lines.next().unwrap();
        let mut request_parts = request_line.split_whitespace();
        let method = request_parts.next().unwrap().to_owned();
        let path = request_parts.next().unwrap().to_owned();
        let authorization = lines.find_map(|line| {
            line.strip_prefix("authorization: ")
                .or_else(|| line.strip_prefix("Authorization: "))
                .map(str::to_owned)
        });
        sender
            .send(CapturedRequest {
                method,
                path,
                authorization,
                body: body.to_owned(),
            })
            .unwrap();

        let reason = if status == 201 { "Created" } else { "OK" };
        write!(
            stream,
            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response_body}",
            response_body.len()
        )
        .unwrap();
    });
    (format!("http://{address}/api/v1"), receiver, handle)
}

fn request_is_complete(bytes: &[u8]) -> bool {
    let Some(header_end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") else {
        return false;
    };
    let headers = String::from_utf8_lossy(&bytes[..header_end]);
    let content_length = headers.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("content-length")
            .then(|| value.trim().parse::<usize>().ok())
            .flatten()
    });
    bytes.len() >= header_end + 4 + content_length.unwrap_or(0)
}

fn run(base_url: &str, args: &[&str]) -> std::process::Output {
    Command::new(binary())
        .args(args)
        .args(["--api-key", "test_key", "--base-url", base_url])
        .output()
        .unwrap()
}

#[test]
fn reports_the_rust_cli_version() {
    let output = Command::new(binary()).arg("--version").output().unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "llmpulse 2.14.1"
    );
}

#[test]
fn ping_uses_bearer_authentication() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"status":"ok"}"#);
    let output = run(&base_url, &["ping"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"status\":\"ok\""));
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "GET");
    assert_eq!(request.path, "/api/v1/ping");
    assert_eq!(request.authorization.as_deref(), Some("Bearer test_key"));
    handle.join().unwrap();
}

#[test]
fn creates_prompts_with_a_json_body() {
    let (base_url, receiver, handle) = mock_server(201, r#"{"created":2}"#);
    let output = run(
        &base_url,
        &[
            "prompts",
            "create",
            "best crm",
            "top crm tools",
            "--country-code",
            "US",
            "--language-code",
            "en",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/api/v1/prompts");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(body["project_id"], 42);
    assert_eq!(
        body["prompts"],
        serde_json::json!(["best crm", "top crm tools"])
    );
    handle.join().unwrap();
}

#[test]
fn edits_llms_txt_report_content_with_a_json_body() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"id":7,"changed_files":["llms_txt"]}"#);
    let output = run(
        &base_url,
        &[
            "reports",
            "technical-geo-update-content",
            "7",
            "--report-type",
            "llms_txt",
            "--content-version",
            "1790683200",
            "--edits",
            r##"{"llms_txt":"# example.com\n"}"##,
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "PATCH");
    assert_eq!(request.path, "/api/v1/technical_geo_reports/7/content");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(body["project_id"], 42);
    assert_eq!(body["report_type"], "llms_txt");
    assert_eq!(body["content_version"], "1790683200");
    assert_eq!(
        body["edits"],
        serde_json::json!({ "llms_txt": "# example.com\n" })
    );
    handle.join().unwrap();
}

#[test]
fn rejects_llms_txt_edits_that_are_not_a_json_object() {
    let output = run(
        "http://127.0.0.1:9/api/v1",
        &[
            "reports",
            "technical-geo-update-content",
            "7",
            "--report-type",
            "llms_txt",
            "--content-version",
            "1790683200",
            "--edits",
            r#"["llms_txt"]"#,
            "--project-id",
            "42",
        ],
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--edits must be a JSON object"));
}

#[test]
fn edits_and_deletes_geo_writer_documents() {
    let dir = tempfile::tempdir().unwrap();
    let text = dir.path().join("text.md");
    std::fs::write(&text, "# Boots\n\nText.").unwrap();
    let changes = dir.path().join("changes.json");
    std::fs::write(&changes, r#"[{"op":"delete","id":"b2"}]"#).unwrap();
    let (text, changes) = (text.to_str().unwrap(), changes.to_str().unwrap());
    let cases: Vec<(Vec<&str>, &str, &str, serde_json::Value)> = vec![
        (
            vec!["create", "--markdown-file", text],
            "POST",
            "/api/v1/intelligence_tasks",
            serde_json::json!({ "project_id": 42, "markdown": "# Boots\n\nText." }),
        ),
        (
            vec!["update", "77", "--title", "Boots", "--archived", "false"],
            "PATCH",
            "/api/v1/intelligence_tasks/77",
            serde_json::json!({ "project_id": 42, "title": "Boots", "archived": false }),
        ),
        (
            vec![
                "update",
                "77",
                "--published-url",
                "https://acme.example/boots",
                "--published-on",
                "2026-12-03",
            ],
            "PATCH",
            "/api/v1/intelligence_tasks/77",
            serde_json::json!({
                "project_id": 42,
                "published_url": "https://acme.example/boots",
                "published_on": "2026-12-03"
            }),
        ),
        (
            vec!["update", "77", "--published-url", ""],
            "PATCH",
            "/api/v1/intelligence_tasks/77",
            serde_json::json!({ "project_id": 42, "published_url": "" }),
        ),
        (
            vec![
                "edit-document",
                "77",
                "--revision",
                "3.ab",
                "--changes-file",
                changes,
            ],
            "PATCH",
            "/api/v1/intelligence_tasks/77/document",
            serde_json::json!({ "project_id": 42, "revision": "3.ab", "changes": [{ "op": "delete", "id": "b2" }] }),
        ),
        (
            vec!["regenerate", "77", "--instructions", "Shorter."],
            "POST",
            "/api/v1/intelligence_tasks/77/regenerate",
            serde_json::json!({ "project_id": 42, "user_instructions": "Shorter." }),
        ),
    ];
    for (args, method, path, body) in cases {
        let (base_url, receiver, handle) = mock_server(200, r#"{"id":77}"#);
        let args = [vec!["intelligence-tasks"], args, vec!["--project-id", "42"]].concat();
        let output = run(&base_url, &args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let request = receiver.recv().unwrap();
        assert_eq!(
            (request.method.as_str(), request.path.as_str()),
            (method, path)
        );
        let sent: serde_json::Value = serde_json::from_str(&request.body).unwrap();
        assert_eq!(sent, body);
        handle.join().unwrap();
    }

    for (args, method, path) in [
        (
            vec!["document", "77", "--version-number", "2", "--versions"],
            "GET",
            "/api/v1/intelligence_tasks/77/document?project_id=42&version=2&versions=true",
        ),
        (
            vec!["delete", "77", "--yes"],
            "DELETE",
            "/api/v1/intelligence_tasks/77?project_id=42",
        ),
        (
            vec!["list", "--archived"],
            "GET",
            "/api/v1/intelligence_tasks?project_id=42&archived=true",
        ),
    ] {
        let (base_url, receiver, handle) = mock_server(200, r#"{"data":[]}"#);
        let args = [vec!["intelligence-tasks"], args, vec!["--project-id", "42"]].concat();
        let output = run(&base_url, &args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let request = receiver.recv().unwrap();
        assert_eq!(request.method, method);
        assert!(request.path.starts_with(path), "{}", request.path);
        handle.join().unwrap();
    }
}

#[test]
fn asks_before_deleting_a_geo_writer_task() {
    let output = run(
        "http://127.0.0.1:9",
        &["intelligence-tasks", "delete", "77", "--project-id", "42"],
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("requires --yes"));
}

#[test]
fn sends_a_geo_writer_task_to_wordpress() {
    let (base_url, receiver, handle) = mock_server(202, r#"{"created":true}"#);
    let output = run(
        &base_url,
        &[
            "intelligence-tasks",
            "send-to-cms",
            "77",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/api/v1/intelligence_tasks/77/send_to_cms");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(body, serde_json::json!({ "project_id": 42 }));
    handle.join().unwrap();
}

#[test]
fn lists_wordpress_content() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"data":[]}"#);
    let output = run(
        &base_url,
        &[
            "cms",
            "list",
            "--type",
            "page",
            "--status",
            "draft",
            "--per-page",
            "50",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "GET");
    assert_eq!(
        request.path,
        "/api/v1/cms/content?project_id=42&type=page&status=draft&per_page=50"
    );
    handle.join().unwrap();
}

#[test]
fn reverts_llms_txt_report_content() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"id":7}"#);
    let output = run(
        &base_url,
        &[
            "reports",
            "technical-geo-revert-content",
            "7",
            "--report-type",
            "llms_txt",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "POST");
    assert_eq!(
        request.path,
        "/api/v1/technical_geo_reports/7/revert_content"
    );
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({ "project_id": 42, "report_type": "llms_txt" })
    );
    handle.join().unwrap();
}

#[test]
fn sends_the_result_version_with_a_geo_writer_edit() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"id":12,"changed_paths":["title"]}"#);
    let output = run(
        &base_url,
        &[
            "intelligence-tasks",
            "update",
            "12",
            "--edits",
            r#"{"title":"New title"}"#,
            "--result-version",
            "1775642580",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "PATCH");
    assert_eq!(request.path, "/api/v1/intelligence_tasks/12");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(body["project_id"], 42);
    assert_eq!(body["result_version"], "1775642580");
    assert_eq!(body["edits"], serde_json::json!({ "title": "New title" }));
    handle.join().unwrap();
}

#[test]
fn leaves_the_result_version_out_of_a_geo_writer_edit_without_one() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"id":12,"changed_paths":["title"]}"#);
    let output = run(
        &base_url,
        &[
            "intelligence-tasks",
            "update",
            "12",
            "--edits",
            r#"{"title":"New title"}"#,
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({ "project_id": 42, "edits": { "title": "New title" } })
    );
    handle.join().unwrap();
}

#[test]
fn sends_the_additional_owned_domains_with_a_project_update() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"project":{"id":123}}"#);
    let output = run(
        &base_url,
        &[
            "projects",
            "update",
            "123",
            "--additional-owned-domains",
            "acme-blog.com,acme.co.uk",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "PATCH");
    assert_eq!(request.path, "/api/v1/projects/123");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({ "additional_owned_domains": ["acme-blog.com", "acme.co.uk"] })
    );
    handle.join().unwrap();
}

#[test]
fn clears_the_additional_owned_domains_with_an_empty_list() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"project":{"id":123}}"#);
    let output = run(
        &base_url,
        &[
            "projects",
            "update",
            "123",
            "--clear-additional-owned-domains",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(body, serde_json::json!({ "additional_owned_domains": [] }));
    handle.join().unwrap();
}

#[test]
fn refuses_a_list_and_a_clear_of_the_additional_owned_domains_together() {
    let output = run(
        "http://127.0.0.1:9/api/v1",
        &[
            "projects",
            "update",
            "123",
            "--additional-owned-domains",
            "acme-blog.com",
            "--clear-additional-owned-domains",
        ],
    );
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("cannot be used with"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn sends_the_prompt_limit_with_a_project_update() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"project":{"id":123}}"#);
    let output = run(
        &base_url,
        &["projects", "update", "123", "--prompt-limit", "250"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "PATCH");
    assert_eq!(request.path, "/api/v1/projects/123");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(body, serde_json::json!({ "prompt_limit": 250 }));
    handle.join().unwrap();
}

#[test]
fn creates_a_pitch_project_and_converts_it() {
    let (base_url, receiver, handle) = mock_server(201, r#"{"project":{"id":7}}"#);
    let output = run(
        &base_url,
        &[
            "projects",
            "create",
            "--website-url",
            "https://prospect.example",
            "--name",
            "Prospect",
            "--main-country",
            "US",
            "--main-language",
            "en",
            "--prompts",
            "best running shoes",
            "--pitch",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.path, "/api/v1/projects");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(body["pitch"], true);
    assert_eq!(body["execute_prompts_immediately"], true);
    handle.join().unwrap();

    let (base_url, receiver, handle) = mock_server(200, r#"{"project":{"id":7}}"#);
    let output = run(&base_url, &["projects", "update", "7", "--convert-pitch"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "PATCH");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(body, serde_json::json!({ "pitch": false }));
    handle.join().unwrap();

    let output = run(
        "http://127.0.0.1:9/api/v1",
        &[
            "projects",
            "update",
            "7",
            "--convert-pitch",
            "--goals",
            "Win",
        ],
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--convert-pitch is sent on its own"));
}

#[test]
fn clears_the_prompt_limit_with_null() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"project":{"id":123}}"#);
    let output = run(
        &base_url,
        &["projects", "update", "123", "--clear-prompt-limit"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "PATCH");
    assert_eq!(request.path, "/api/v1/projects/123");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(body, serde_json::json!({ "prompt_limit": null }));
    assert!(body.as_object().unwrap().contains_key("prompt_limit"));
    handle.join().unwrap();
}

#[test]
fn refuses_a_prompt_limit_and_a_clear_of_it_together() {
    let output = run(
        "http://127.0.0.1:9/api/v1",
        &[
            "projects",
            "update",
            "123",
            "--prompt-limit",
            "250",
            "--clear-prompt-limit",
        ],
    );
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("cannot be used with"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn refuses_a_prompt_limit_outside_the_accepted_range() {
    for value in ["0", "-1", "2147483648", "1.5"] {
        let flag = format!("--prompt-limit={value}");
        let output = run(
            "http://127.0.0.1:9/api/v1",
            &["projects", "update", "123", &flag],
        );
        assert!(!output.status.success(), "accepted {flag}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("invalid value '{value}' for '--prompt-limit")),
            "{flag}: {stderr}"
        );
    }
}

#[test]
fn accepts_the_largest_prompt_limit() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"project":{"id":123}}"#);
    let output = run(
        &base_url,
        &["projects", "update", "123", "--prompt-limit", "2147483647"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let body: serde_json::Value = serde_json::from_str(&receiver.recv().unwrap().body).unwrap();
    assert_eq!(body, serde_json::json!({ "prompt_limit": 2_147_483_647 }));
    handle.join().unwrap();
}

#[test]
fn pushes_ai_orders_from_a_json_file_with_put() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"stored":1,"ignored":0}"#);
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("orders.json");
    std::fs::write(
        &file,
        r#"{"platform":"shopify","currency":"EUR","from":"2026-09-01","to":"2026-09-30","days":[{"day":"2026-09-10","referrer":"chatgpt.com","orders":2,"revenue":"40.10"}]}"#,
    )
    .unwrap();
    let output = run(
        &base_url,
        &[
            "store",
            "push-orders",
            "--file",
            file.to_str().unwrap(),
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "PUT");
    assert_eq!(request.path, "/api/v1/ai_orders");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(body["project_id"], 42);
    assert_eq!(body["days"][0]["referrer"], "chatgpt.com");
    handle.join().unwrap();
}

#[test]
fn store_connection_does_not_require_a_project() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"project":null,"candidates":[]}"#);
    let output = run(
        &base_url,
        &["store", "connection", "--domain", "acme-store.com"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        receiver.recv().unwrap().path,
        "/api/v1/store_connection?platform=shopify&domain=acme-store.com"
    );
    handle.join().unwrap();
}

#[test]
fn agent_bot_catalog_does_not_require_a_project() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"bots":[{"slug":"gptbot"}]}"#);
    let output = run(&base_url, &["dimensions", "agent-bots"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("gptbot"));
    assert_eq!(
        receiver.recv().unwrap().path,
        "/api/v1/dimensions/agent_bots"
    );
    handle.join().unwrap();
}

#[test]
fn refuses_remote_plain_http_urls() {
    let output = Command::new(binary())
        .args([
            "ping",
            "--api-key",
            "test_key",
            "--base-url",
            "http://example.com/api/v1",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Refusing to use insecure base URL"));
}

#[test]
fn writes_configuration_with_restricted_permissions() {
    let directory = tempfile::tempdir().unwrap();
    let output = Command::new(binary())
        .args(["config", "set", "default_project_id", "77"])
        .env("LLMPULSE_CONFIG_DIR", directory.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.path().join("config.json")).unwrap())
            .unwrap();
    assert_eq!(value["default_project_id"], 77);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(directory.path().join("config.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
}

#[test]
fn creates_geo_audits_with_a_json_body() {
    let (base_url, receiver, handle) = mock_server(201, r#"{"data":[]}"#);
    let output = run(
        &base_url,
        &[
            "geo-audits",
            "create",
            "--target",
            "https://example.com/pricing",
            "--audit-types",
            "content_readiness,discoverability",
            "--cadence",
            "once",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/api/v1/geo_audits");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({
            "project_id": 42,
            "target": "https://example.com/pricing",
            "audit_types": ["content_readiness", "discoverability"],
            "cadence": "once",
        })
    );
    handle.join().unwrap();
}

#[test]
fn updates_a_geo_audit_with_only_the_given_fields() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"id":"abc"}"#);
    let output = run(
        &base_url,
        &[
            "geo-audits",
            "update",
            "abc",
            "--schedule-day",
            "0",
            "--email-alerts",
            "false",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "PATCH");
    assert_eq!(request.path, "/api/v1/geo_audits/abc");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({ "project_id": 42, "schedule_day": 0, "email_alerts": false })
    );
    handle.join().unwrap();
}

#[test]
fn refuses_a_geo_audit_update_without_fields() {
    let output = run(
        "http://127.0.0.1:9/api/v1",
        &["geo-audits", "update", "abc", "--project-id", "42"],
    );
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("Provide at least one GEO audit field to update")
    );
}

#[test]
fn archiving_a_geo_audit_requires_yes_without_a_terminal() {
    let output = Command::new(binary())
        .args(["geo-audits", "delete", "abc", "--project-id", "42"])
        .args([
            "--api-key",
            "test_key",
            "--base-url",
            "http://127.0.0.1:9/api/v1",
        ])
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("Archiving GEO audit abc requires --yes")
    );
}

#[test]
fn reopens_a_geo_audit_issue() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"id":9}"#);
    let output = run(
        &base_url,
        &[
            "geo-audits",
            "issues",
            "update",
            "abc",
            "9",
            "--accepted",
            "false",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "PATCH");
    assert_eq!(request.path, "/api/v1/geo_audits/abc/issues/9");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({ "project_id": 42, "accepted": false })
    );
    handle.join().unwrap();
}

#[test]
fn creates_a_url_list_with_entries_from_a_file_and_flags() {
    let (base_url, receiver, handle) = mock_server(201, r#"{"entries_added":3}"#);
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("entries.json");
    std::fs::write(
        &file,
        r#"[{"value":"https://news.example.com/acme-review","cost":120,"channel":"PR agency"},"acme.com/blog/*"]"#,
    )
    .unwrap();
    let output = run(
        &base_url,
        &[
            "url-lists",
            "create",
            "--name",
            "Sponsored posts",
            "--currency",
            "EUR",
            "--entries-file",
            file.to_str().unwrap(),
            "--entry",
            "https://example.org/a,b",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/api/v1/url_lists");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({
            "project_id": 42,
            "name": "Sponsored posts",
            "currency": "EUR",
            "entries": [
                {"value": "https://news.example.com/acme-review", "cost": 120, "channel": "PR agency"},
                "acme.com/blog/*",
                "https://example.org/a,b",
            ],
        })
    );
    handle.join().unwrap();
}

#[test]
fn refuses_to_add_url_list_entries_without_any() {
    let output = run(
        "http://127.0.0.1:9/api/v1",
        &[
            "url-lists",
            "add-entries",
            "7",
            "--match-type",
            "domain",
            "--project-id",
            "42",
        ],
    );
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("Provide at least one entry with --entry or --entries-file")
    );
}

#[test]
fn removes_url_list_entries_by_id_and_value() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"removed":3}"#);
    let output = run(
        &base_url,
        &[
            "url-lists",
            "remove-entries",
            "7",
            "--entry-ids",
            "11,12",
            "--value",
            "acme.com/blog/*",
            "--yes",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/api/v1/url_lists/7/entries/remove");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({
            "project_id": 42,
            "entry_ids": [11, 12],
            "values": ["acme.com/blog/*"],
        })
    );
    handle.join().unwrap();
}

#[test]
fn removing_url_list_entries_requires_yes_without_a_terminal() {
    let output = Command::new(binary())
        .args([
            "url-lists",
            "remove-entries",
            "7",
            "--entry-ids",
            "11",
            "--project-id",
            "42",
        ])
        .args([
            "--api-key",
            "test_key",
            "--base-url",
            "http://127.0.0.1:9/api/v1",
        ])
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("Removing entries from URL list 7 requires --yes")
    );
}

#[test]
fn reads_the_web_analytics_schema_for_the_project() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"provider":"plausible","rules":[]}"#);
    let output = run(
        &base_url,
        &["web-analytics", "schema", "--project-id", "42"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "GET");
    assert_eq!(request.path, "/api/v1/web_analytics/schema?project_id=42");
    handle.join().unwrap();
}

#[test]
fn reads_the_search_console_schema_for_the_project() {
    let (base_url, receiver, handle) =
        mock_server(200, r#"{"provider":"google_search_console","rules":[]}"#);
    let output = run(
        &base_url,
        &["search-console", "schema", "--project-id", "42"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "GET");
    assert_eq!(request.path, "/api/v1/search_console/schema?project_id=42");
    handle.join().unwrap();
}

#[test]
fn sends_a_native_search_console_query_as_an_object() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"columns":[],"rows":[]}"#);
    let output = run(
        &base_url,
        &[
            "search-console",
            "query",
            "--property",
            "sc-domain:example.com",
            "--query",
            r#"{"startDate":"2026-11-01","endDate":"2026-11-30","scope":"generativeAi","dimensions":["page"]}"#,
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/api/v1/search_console/query");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({
            "project_id": 42,
            "property": "sc-domain:example.com",
            "query": {
                "startDate": "2026-11-01",
                "endDate": "2026-11-30",
                "scope": "generativeAi",
                "dimensions": ["page"]
            }
        })
    );
    handle.join().unwrap();
}

#[test]
fn queries_search_console_ai_comparison_with_filters() {
    let (base_url, receiver, handle) =
        mock_server(200, r#"{"data":[],"total":0,"page":1,"per_page":20}"#);
    let output = run(
        &base_url,
        &[
            "search-console",
            "ai-comparison",
            "--search-type",
            "webMultimodal",
            "--view",
            "gaps",
            "--country",
            "usa",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "GET");
    assert!(
        request
            .path
            .starts_with("/api/v1/search_console/ai_comparison?")
    );
    assert!(request.path.contains("search_type=webMultimodal"));
    assert!(request.path.contains("view=gaps"));
    assert!(request.path.contains("country=usa"));
    handle.join().unwrap();
}

#[test]
fn queries_the_google_vs_bing_comparison_of_one_bing_site() {
    let (base_url, receiver, handle) =
        mock_server(200, r#"{"data":[],"total":0,"page":1,"per_page":20}"#);
    let output = run(
        &base_url,
        &[
            "search-console",
            "bing-comparison",
            "--site",
            "https://example.com/",
            "--dimension",
            "query",
            "--presence",
            "google_only",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "GET");
    assert!(
        request
            .path
            .starts_with("/api/v1/search_console/bing_comparison?")
    );
    assert!(request.path.contains("site=https%3A%2F%2Fexample.com%2F"));
    assert!(request.path.contains("dimension=query"));
    assert!(request.path.contains("presence=google_only"));
    handle.join().unwrap();
}

#[test]
fn sends_a_json_web_analytics_query_as_an_object() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"columns":[],"rows":[]}"#);
    let output = run(
        &base_url,
        &[
            "web-analytics",
            "query",
            "--query",
            r#"{"metrics":["visitors"],"date_range":"7d"}"#,
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/api/v1/web_analytics/query");
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({ "project_id": 42, "query": { "metrics": ["visitors"], "date_range": "7d" } })
    );
    handle.join().unwrap();
}

#[test]
fn sends_hogql_from_a_file_as_a_string() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"columns":[],"rows":[]}"#);
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("query.sql");
    std::fs::write(&file, "SELECT event, count() FROM events GROUP BY event\n").unwrap();
    let output = run(
        &base_url,
        &[
            "web-analytics",
            "query",
            "--file",
            file.to_str().unwrap(),
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = receiver.recv().unwrap();
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(
        body["query"],
        "SELECT event, count() FROM events GROUP BY event"
    );
    handle.join().unwrap();
}

#[test]
fn sends_include_project_false_to_leave_the_project_out() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"summary":{}}"#);
    let output = run(
        &base_url,
        &[
            "metrics",
            "summary",
            "--include-project",
            "false",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        receiver.recv().unwrap().path,
        "/api/v1/metrics/summary?project_id=42&include_project=false"
    );
    handle.join().unwrap();
}

#[test]
fn keeps_a_bare_include_project_flag_meaning_true() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"current":[]}"#);
    let output = run(
        &base_url,
        &["metrics", "sov", "--include-project", "--project-id", "42"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        receiver.recv().unwrap().path,
        "/api/v1/metrics/sov?project_id=42&include_project=true"
    );
    handle.join().unwrap();
}

#[test]
fn sends_the_top_sources_tag_union_and_domains_as_one_list_each() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"data":[]}"#);
    let output = run(
        &base_url,
        &[
            "metrics",
            "top-sources",
            "--collection-ids",
            "12,15",
            "--domains",
            "wikipedia.org,reddit.com",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        receiver.recv().unwrap().path,
        "/api/v1/metrics/top_sources?project_id=42&collection_ids=12%2C15&domains=wikipedia.org%2Creddit.com"
    );
    handle.join().unwrap();
}

#[test]
fn sends_inline_only_and_source_type_across_source_commands() {
    for (args, expected_prefix, expected_parts) in [
        (
            vec![
                "metrics",
                "top-sources",
                "--source-type",
                "third_party",
                "--inline-only",
                "--project-id",
                "42",
            ],
            "/api/v1/metrics/top_sources?",
            vec!["source_type=third_party", "inline_only=true"],
        ),
        (
            vec![
                "citations",
                "list",
                "--view",
                "domain",
                "--inline-only",
                "--project-id",
                "42",
            ],
            "/api/v1/citation_intelligence/groups?",
            vec!["view=domain", "inline_only=true"],
        ),
        (
            vec![
                "dimensions",
                "sources",
                "--source-type",
                "third_party",
                "--inline-only",
                "--project-id",
                "42",
            ],
            "/api/v1/dimensions/sources?",
            vec!["source_type=third_party", "inline_only=true"],
        ),
    ] {
        let (base_url, receiver, handle) = mock_server(200, r#"{"data":[]}"#);
        let output = run(&base_url, &args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let path = receiver.recv().unwrap().path;
        assert!(path.starts_with(expected_prefix), "unexpected path: {path}");
        for part in expected_parts {
            assert!(path.contains(part), "expected {part} in {path}");
        }
        handle.join().unwrap();
    }

    let (base_url, receiver, handle) = mock_server(200, r#"{"data":[]}"#);
    let output = run(&base_url, &["metrics", "top-sources", "--project-id", "42"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let path = receiver.recv().unwrap().path;
    assert!(
        !path.contains("inline_only"),
        "expected inline_only omitted by default, got {path}"
    );
    handle.join().unwrap();
}

#[test]
fn sends_the_citing_domains_as_one_comma_separated_value() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"domains":[]}"#);
    let output = run(
        &base_url,
        &[
            "citations",
            "mentions-by-domain",
            "gmac.com",
            "educaweb.com",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        receiver.recv().unwrap().path,
        "/api/v1/citation_intelligence/mentions_by_domain?project_id=42&domains=gmac.com%2Ceducaweb.com"
    );
    handle.join().unwrap();
}

#[test]
fn queries_agent_traffic_urls_and_segments_with_filters() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"data":[],"total":0}"#);
    let output = run(
        &base_url,
        &[
            "agent-traffic",
            "urls",
            "--project-id",
            "42",
            "--range",
            "14",
            "--status",
            "4xx",
            "--verified-only",
            "--sort",
            "errors",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let req = receiver.recv().unwrap();
    assert_eq!(req.method, "GET");
    assert!(req.path.starts_with("/api/v1/agent_traffic/urls?"));
    assert!(req.path.contains("project_id=42"));
    assert!(req.path.contains("range=14"));
    assert!(req.path.contains("status=4xx"));
    assert!(req.path.contains("verified_only=true"));
    assert!(req.path.contains("sort=errors"));
    handle.join().unwrap();

    let (base_url, receiver, handle) = mock_server(200, r#"{"data":[]}"#);
    let output = run(
        &base_url,
        &[
            "agent-traffic",
            "segments",
            "--project-id",
            "42",
            "--dimension",
            "page_type",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let req = receiver.recv().unwrap();
    assert_eq!(req.method, "GET");
    assert_eq!(
        req.path,
        "/api/v1/agent_traffic/segments?project_id=42&dimension=page_type"
    );
    handle.join().unwrap();
}

#[test]
fn previews_creates_and_deletes_url_segmentations() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"valid":true,"segments":[]}"#);
    let dir = tempfile::tempdir().unwrap();
    let rules_file = dir.path().join("rules.json");
    std::fs::write(
        &rules_file,
        r#"[{"name":"Blog","clauses":[[{"field":"path","op":"starts_with","value":"/blog"}]]}]"#,
    )
    .unwrap();
    let output = run(
        &base_url,
        &[
            "url-segmentations",
            "preview",
            "--project-id",
            "42",
            "--rules-file",
            rules_file.to_str().unwrap(),
            "--strip-www",
            "false",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let req = receiver.recv().unwrap();
    assert_eq!(req.method, "POST");
    assert_eq!(req.path, "/api/v1/url_segmentations/preview");
    let body: serde_json::Value = serde_json::from_str(&req.body).unwrap();
    assert_eq!(body["project_id"], 42);
    assert_eq!(body["strip_www"], false);
    assert_eq!(body["rules"][0]["name"], "Blog");
    handle.join().unwrap();

    // Preview with --suggest-unmatched true works even without rules/dsl
    let (base_url, receiver, handle) = mock_server(
        200,
        r#"{"valid":true,"segments":[],"suggested_additions":[{"action":"new_rule"}]}"#,
    );
    let output = run(
        &base_url,
        &[
            "url-segmentations",
            "preview",
            "--project-id",
            "42",
            "--suggest-unmatched",
            "true",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let req = receiver.recv().unwrap();
    assert_eq!(req.method, "POST");
    assert_eq!(req.path, "/api/v1/url_segmentations/preview");
    let body: serde_json::Value = serde_json::from_str(&req.body).unwrap();
    assert_eq!(body["project_id"], 42);
    assert_eq!(body["suggest_unmatched"], true);
    assert!(body.get("rules").is_none());
    assert!(body.get("dsl_source").is_none());
    handle.join().unwrap();

    // Deleting without --yes fails cleanly without a terminal
    let output = Command::new(binary())
        .args(["url-segmentations", "delete", "7", "--project-id", "42"])
        .args([
            "--api-key",
            "test_key",
            "--base-url",
            "http://127.0.0.1:9/api/v1",
        ])
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--yes"));

    // Deleting with --yes sends DELETE with project_id in query string
    let (base_url, receiver, handle) = mock_server(200, r#"{"deleted":true,"id":7}"#);
    let output = run(
        &base_url,
        &[
            "url-segmentations",
            "delete",
            "7",
            "--project-id",
            "42",
            "--yes",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let req = receiver.recv().unwrap();
    assert_eq!(req.method, "DELETE");
    assert_eq!(req.path, "/api/v1/url_segmentations/7?project_id=42");
    handle.join().unwrap();
}

// LLM-4782: a string ID is one path segment. Unencoded, "../api_keys" resolved
// to another endpoint, sent with the same API key.
#[test]
fn keeps_a_string_id_inside_its_own_path_segment() {
    let (base_url, receiver, handle) = mock_server(200, r#"{"id":"x"}"#);
    let output = run(
        &base_url,
        &[
            "intelligence-tasks",
            "get",
            "../api_keys?x=1#y",
            "--project-id",
            "42",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        receiver.recv().unwrap().path,
        "/api/v1/intelligence_tasks/..%2Fapi_keys%3Fx%3D1%23y?project_id=42"
    );
    handle.join().unwrap();
}

#[test]
fn refuses_a_dot_segment_as_an_id() {
    for id in ["..", ".", ""] {
        let output = Command::new(binary())
            .args([
                "geo-audits",
                "runs",
                "list",
                id,
                "--api-key",
                "test_key",
                "--base-url",
                "http://127.0.0.1:9/api/v1",
                "--project-id",
                "42",
            ])
            .output()
            .unwrap();
        assert!(!output.status.success(), "accepted {id:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("not empty, \".\" or \"..\""),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
