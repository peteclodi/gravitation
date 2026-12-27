//! End-to-end local `127.0.0.1` HTTP integration tests for `DesktopBugSmasher` + `AppSession`.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use bug_smasher_rust::{
    encode_rgba_to_png, sha256_hex, BugPlatform, BugSeverity, FinalizeBugRequest, IngestBugRequest,
    UploadBannerState, INGEST_KEY_HEADER, MINIDUMP_MAGIC,
};
use gravitation_desktop::{AppSession, BugSmasherRuntimeConfig, BuildIdentity, DesktopBugSmasher};
use gravitation_hud::{egui, HudAction};
use gravitation_render_wgpu::{NativeQualityTier, RenderQualitySettings};

const PNG_MAGIC: [u8; 8] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];

#[derive(Debug, Clone)]
struct RecordedPut {
    content_type: String,
    bytes: Vec<u8>,
}

#[derive(Debug, Default)]
struct MockServerState {
    ingest_key_header: Option<String>,
    ingest_request: Option<IngestBugRequest>,
    puts: HashMap<String, RecordedPut>,
    finalize_key_header: Option<String>,
    finalize_request: Option<FinalizeBugRequest>,
}

struct MockBugSmasherServer {
    base_url: String,
    state: Arc<Mutex<MockServerState>>,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl MockBugSmasherServer {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind 127.0.0.1:0");
        listener
            .set_nonblocking(true)
            .expect("set listener nonblocking");
        let addr = listener.local_addr().expect("local addr");
        let base_url = format!("http://{addr}");
        let base_url_thread = base_url.clone();
        let state = Arc::new(Mutex::new(MockServerState::default()));
        let state_thread = Arc::clone(&state);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);

        let handle = thread::spawn(move || {
            while !stop_thread.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                        handle_connection(stream, &base_url_thread, &state_thread);
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });

        Self {
            base_url,
            state,
            stop,
            handle: Some(handle),
        }
    }
}

impl Drop for MockBugSmasherServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn handle_connection(mut stream: TcpStream, base_url: &str, state: &Arc<Mutex<MockServerState>>) {
    let mut reader = BufReader::new(stream.try_clone().expect("clone tcp stream"));

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let method = parts[0];
    let path = parts[1];

    let mut headers: HashMap<String, String> = HashMap::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }

    let content_length: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0_u8; content_length];
    if content_length > 0 {
        reader
            .read_exact(&mut body)
            .expect("read exact HTTP request body");
    }

    let key_header_name = INGEST_KEY_HEADER.to_ascii_lowercase();

    match (method, path) {
        ("POST", "/api/v1/ingest/bugs") => {
            let ingest_req: IngestBugRequest =
                serde_json::from_slice(&body).expect("valid IngestBugRequest JSON");
            let bug_id = "bug_win_int_001";
            let grants: Vec<serde_json::Value> = ingest_req
                .artifacts
                .iter()
                .map(|art| {
                    serde_json::json!({
                        "artifactId": art.artifact_id,
                        "uploadUrl": format!("{base_url}/upload/{}", art.artifact_id),
                        "gcsPath": format!("bugs/{bug_id}/{}", art.filename),
                        "expiresAt": "2026-12-23T23:59:59.000Z"
                    })
                })
                .collect();

            {
                let mut guard = state.lock().expect("lock state");
                guard.ingest_key_header = headers.get(&key_header_name).cloned();
                guard.ingest_request = Some(ingest_req);
            }

            let resp_body = serde_json::json!({
                "bugId": bug_id,
                "status": "open",
                "uploadGrants": grants,
                "createdAt": "2026-12-23T22:50:00.000Z"
            })
            .to_string();
            write_http_response(&mut stream, 201, "Created", "application/json", &resp_body);
        }
        ("PUT", p) if p.starts_with("/upload/") => {
            let artifact_id = p.trim_start_matches("/upload/").to_owned();
            let content_type = headers.get("content-type").cloned().unwrap_or_default();
            {
                let mut guard = state.lock().expect("lock state");
                guard.puts.insert(
                    artifact_id,
                    RecordedPut {
                        content_type,
                        bytes: body,
                    },
                );
            }
            write_http_response(&mut stream, 200, "OK", "text/plain", "");
        }
        ("POST", p) if p.starts_with("/api/v1/ingest/bugs/") && p.ends_with("/finalize") => {
            let finalize_req: FinalizeBugRequest =
                serde_json::from_slice(&body).expect("valid FinalizeBugRequest JSON");
            {
                let mut guard = state.lock().expect("lock state");
                guard.finalize_key_header = headers.get(&key_header_name).cloned();
                guard.finalize_request = Some(finalize_req);
            }
            write_http_response(&mut stream, 200, "OK", "application/json", r#"{"ok":true}"#);
        }
        _ => {
            write_http_response(
                &mut stream,
                404,
                "Not Found",
                "application/json",
                r#"{"error":"not_found"}"#,
            );
        }
    }
}

fn write_http_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    content_type: &str,
    body: &str,
) {
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

fn make_temp_dir(name: &str) -> PathBuf {
    let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "gravitation_bs_int_{}_{}_{}",
        std::process::id(),
        seq,
        name
    ));
    let _ = fs::create_dir_all(&dir);
    dir
}

#[test]
fn desktop_bug_smasher_executes_full_two_step_windows_ingest_over_loopback() {
    let server = MockBugSmasherServer::start();
    let temp_dir = make_temp_dir("loopback");
    let log_path = temp_dir.join("gravitation.log");
    let dump_dir = temp_dir.join("dumps");
    fs::create_dir_all(&dump_dir).expect("create dumps dir");

    fs::write(
        &log_path,
        "[1000] [INFO] GPU initialized: DX12 RTX 4070\n\
         [1001] [WARN] SLOW_FRAME total=92.4ms user=pilot@example.com Authorization: Bearer super_secret_token_999\n",
    )
    .expect("write log file");
    let dump_path = dump_dir.join("crash-42.dmp");
    fs::write(
        &dump_path,
        b"MDMP\x93\xa7\x00\x00windows_seh_minidump_payload",
    )
    .expect("write minidump");

    let build_identity = BuildIdentity {
        app_version: "2.0.108".to_owned(),
        commit_sha: "1234567890abcdef1234567890abcdef12345678".to_owned(),
        run_id: "55443322".to_owned(),
        built_at: "2026-12-27T17:26:29Z".to_owned(),
    };

    let cfg = BugSmasherRuntimeConfig::new(&server.base_url, "bsk_integration_test_key")
        .with_platform(BugPlatform::Windows)
        .with_project_id(Some("proj_gravitation_win".to_owned()));

    let mut bs = DesktopBugSmasher::from_config(Some(cfg), build_identity);
    bs.set_paths(Some(log_path.clone()), Some(dump_dir.clone()));
    bs.set_gpu_info(
        "DX12 (Dx12)",
        "NVIDIA GeForce RTX 4070 (Dx12, DiscreteGpu)",
        1920,
        1080,
        1.5,
    );

    let mut session = AppSession::new(
        RenderQualitySettings::for_tier(NativeQualityTier::Ultra),
        None,
    );
    session.set_bug_smasher(bs);
    assert!(session.hud.state.bug_reporter_enabled);

    // Press F9 through a normal AppSession frame to open the modal and trigger capture.
    let mut f9_input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 720.0),
        )),
        ..Default::default()
    };
    f9_input.events.push(egui::Event::Key {
        key: egui::Key::F9,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let (mut out1, _) = session.step_frame(0.016, 1280, 720, f9_input);
    out1.textures_delta.clear();

    assert!(session.bug_smasher.is_modal_open());
    assert!(session.bug_smasher.take_pending_screenshot());

    // Simulate DesktopApp capturing an RGBA framebuffer into PNG and handing it to the widget.
    let rgba = vec![
        255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
    ];
    let png_bytes = encode_rgba_to_png(2, 2, &rgba).expect("encode 2x2 RGBA PNG");
    session.bug_smasher.set_screenshot_png(png_bytes.clone());

    // Author report in the widget and submit asynchronously.
    let client = session
        .bug_smasher
        .client()
        .expect("configured client")
        .clone();
    {
        let widget = session.bug_smasher.widget_mut();
        widget.set_title("Black hole accretion disk flicker on DX12");
        widget.set_description("Reproduced at 1920x1080 Ultra tier.");
        widget.set_severity(BugSeverity::High);
        assert_eq!(
            widget.trigger_submit(&client),
            bug_smasher_rust::WidgetAction::Submitted
        );
    }

    // Pump non-blocking frames until background upload finishes.
    let raw_idle = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 720.0),
        )),
        ..Default::default()
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        let (mut out, _) = session.step_frame(0.016, 1280, 720, raw_idle.clone());
        out.textures_delta.clear();
        if !matches!(
            session.bug_smasher.widget().banner(),
            UploadBannerState::Uploading
        ) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }

    assert_eq!(
        session.bug_smasher.widget().banner(),
        &UploadBannerState::Succeeded {
            bug_id: "bug_win_int_001".to_owned(),
        }
    );

    // Inspect exact payloads received by the 127.0.0.1 mock Bug Smasher API.
    let recorded = server.state.lock().expect("lock state");
    assert_eq!(
        recorded.ingest_key_header.as_deref(),
        Some("bsk_integration_test_key")
    );
    assert_eq!(
        recorded.finalize_key_header.as_deref(),
        Some("bsk_integration_test_key")
    );

    let ingest = recorded
        .ingest_request
        .as_ref()
        .expect("Step 1 ingest request recorded");
    assert_eq!(ingest.project_id.as_deref(), Some("proj_gravitation_win"));
    assert_eq!(ingest.platform, BugPlatform::Windows);
    assert_eq!(ingest.severity, BugSeverity::High);
    assert_eq!(ingest.environment.platform, BugPlatform::Windows);
    assert_eq!(ingest.environment.app_version.as_deref(), Some("2.0.108"));
    assert_eq!(
        ingest.environment.gpu_renderer.as_deref(),
        Some("NVIDIA GeForce RTX 4070 (Dx12, DiscreteGpu)")
    );
    assert_eq!(ingest.environment.viewport_width, Some(1920));
    assert_eq!(ingest.environment.viewport_height, Some(1080));

    // Every manifest item must have a matching PUT with exact MIME type and SHA-256.
    assert!(ingest.artifacts.len() >= 5);
    for item in &ingest.artifacts {
        let put = recorded
            .puts
            .get(&item.artifact_id)
            .unwrap_or_else(|| panic!("missing PUT for artifact '{}'", item.artifact_id));
        assert_eq!(put.content_type, item.mime_type.as_str());
        assert_eq!(put.bytes.len() as u64, item.size_bytes);
        assert_eq!(sha256_hex(&put.bytes), item.sha256);
    }

    // Verify PNG screenshot bytes.
    let shot_put = recorded.puts.get("screenshot").expect("screenshot PUT");
    assert_eq!(shot_put.content_type, "image/png");
    assert_eq!(&shot_put.bytes[..8], &PNG_MAGIC);
    assert_eq!(shot_put.bytes, png_bytes);

    // Verify gravitation.log tail was attached and PII-redacted.
    let log_put = recorded.puts.get("log_file_1").expect("log_file_1 PUT");
    assert_eq!(log_put.content_type, "text/plain");
    let log_text = String::from_utf8(log_put.bytes.clone()).expect("UTF-8 log");
    assert!(log_text.contains("GPU initialized: DX12 RTX 4070"));
    assert!(log_text.contains("[REDACTED]"));
    assert!(!log_text.contains("pilot@example.com"));
    assert!(!log_text.contains("super_secret_token_999"));

    // Verify Windows minidump attachment has MDMP magic.
    let dmp_put = recorded.puts.get("minidump_1").expect("minidump_1 PUT");
    assert_eq!(dmp_put.content_type, "application/x-dmp");
    assert_eq!(&dmp_put.bytes[..4], &MINIDUMP_MAGIC);

    // Verify custom-state.json contains live simulation & build metadata.
    let state_put = recorded.puts.get("custom_state").expect("custom_state PUT");
    assert_eq!(state_put.content_type, "application/json");
    let state_json: serde_json::Value =
        serde_json::from_slice(&state_put.bytes).expect("valid custom-state.json");
    assert!(state_json["body_count"].as_u64().unwrap_or(0) > 0);
    assert!(state_json["sim_time_days"].is_number());
    assert_eq!(state_json["camera_mode"], "Orbit");
    assert_eq!(state_json["quality_tier"], "Ultra (Tier 3)");
    assert_eq!(state_json["gpu_backend"], "DX12 (Dx12)");
    assert_eq!(
        state_json["commitSha"],
        "1234567890abcdef1234567890abcdef12345678"
    );
    assert_eq!(state_json["buildRunId"], "55443322");

    // Verify Step 3 finalize payload lists every uploaded artifact ID.
    let finalize = recorded
        .finalize_request
        .as_ref()
        .expect("Step 3 finalize request recorded");
    assert_eq!(finalize.bug_id, "bug_win_int_001");
    assert_eq!(finalize.uploaded_artifact_ids.len(), ingest.artifacts.len());
    for item in &ingest.artifacts {
        assert!(finalize.uploaded_artifact_ids.contains(&item.artifact_id));
    }

    drop(recorded);
    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn hud_action_open_bug_report_opens_modal_when_configured_and_is_noop_when_dormant() {
    let mut dormant_session = AppSession::new(
        RenderQualitySettings::for_tier(NativeQualityTier::High),
        None,
    );
    dormant_session.set_bug_smasher(DesktopBugSmasher::dormant(BuildIdentity::current()));
    assert!(!dormant_session.hud.state.bug_reporter_enabled);
    dormant_session.apply_hud_action(HudAction::OpenBugReport);
    assert!(!dormant_session.bug_smasher.is_modal_open());
    assert!(!dormant_session.bug_smasher.has_pending_screenshot());

    let cfg = BugSmasherRuntimeConfig::new("http://127.0.0.1:9", "bsk_hud_test_key");
    let mut configured_session = AppSession::new(
        RenderQualitySettings::for_tier(NativeQualityTier::High),
        None,
    );
    configured_session.set_bug_smasher(DesktopBugSmasher::from_config(
        Some(cfg),
        BuildIdentity::current(),
    ));
    assert!(configured_session.hud.state.bug_reporter_enabled);

    configured_session.apply_hud_action(HudAction::OpenBugReport);
    assert!(configured_session.bug_smasher.is_modal_open());
    assert!(configured_session.bug_smasher.has_pending_screenshot());
}

/// Optional live smoke test against a running Bug Smasher Fastify API configured via
/// `BUG_SMASHER_ENDPOINT` and `BUG_SMASHER_INGEST_KEY`.
#[test]
#[ignore = "requires live Bug Smasher API via BUG_SMASHER_ENDPOINT and BUG_SMASHER_INGEST_KEY"]
fn live_api_smoke_upload_from_env() {
    let runtime_cfg = BugSmasherRuntimeConfig::from_env()
        .expect("BUG_SMASHER_ENDPOINT and BUG_SMASHER_INGEST_KEY must be set")
        .with_platform(BugPlatform::Windows);

    let temp_dir = make_temp_dir("live_api_smoke");
    let log_path = temp_dir.join("gravitation.log");
    let dump_dir = temp_dir.join("dumps");
    fs::create_dir_all(&dump_dir).expect("create dumps dir");
    fs::write(
        &log_path,
        "[2000] [INFO] Gravitation native live smoke test started\n\
         [2001] [PERF] fps=120.0 avg=8.3ms tier='Ultra (Tier 3)'\n",
    )
    .expect("write gravitation.log");
    fs::write(
        dump_dir.join("smoke-live.dmp"),
        b"MDMP\x93\xa7\x00\x00phase8_live_api_smoke_minidump",
    )
    .expect("write smoke-live.dmp");

    let mut bs = DesktopBugSmasher::from_config(Some(runtime_cfg), BuildIdentity::current());
    bs.set_paths(Some(log_path), Some(dump_dir));
    bs.set_gpu_info(
        "DX12 (Dx12)",
        "NVIDIA GeForce RTX 4070 (Dx12, DiscreteGpu)",
        1920,
        1080,
        1.0,
    );

    let mut session = AppSession::new(
        RenderQualitySettings::for_tier(NativeQualityTier::Ultra),
        None,
    );
    session.set_bug_smasher(bs);
    assert!(session.open_bug_report());
    assert!(session.bug_smasher.take_pending_screenshot());

    let rgba: Vec<u8> = vec![
        20, 40, 220, 255, 255, 180, 40, 255, 30, 200, 120, 255, 240, 240, 255, 255,
    ];
    let png = encode_rgba_to_png(2, 2, &rgba).expect("encode RGBA PNG");
    session.bug_smasher.set_screenshot_png(png);

    let client = session
        .bug_smasher
        .client()
        .expect("configured client")
        .clone();
    {
        let widget = session.bug_smasher.widget_mut();
        widget.set_title("Phase 8 Live Fastify API Smoke Report");
        widget.set_description(
            "Automated Phase 8 verification uploading RGBA PNG + gravitation.log + MDMP minidump.",
        );
        widget.set_severity(BugSeverity::Low);
        assert_eq!(
            widget.trigger_submit(&client),
            bug_smasher_rust::WidgetAction::Submitted
        );
    }

    let raw_idle = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 720.0),
        )),
        ..Default::default()
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        let (mut out, _) = session.step_frame(0.016, 1280, 720, raw_idle.clone());
        out.textures_delta.clear();
        if !matches!(
            session.bug_smasher.widget().banner(),
            UploadBannerState::Uploading
        ) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }

    let banner = session.bug_smasher.widget().banner().clone();
    let _ = fs::remove_dir_all(&temp_dir);

    match banner {
        UploadBannerState::Succeeded { bug_id } => {
            assert_ne!(bug_id, "");
            eprintln!("LIVE_API_SMOKE_UPLOAD_OK bug_id={bug_id}");
        }
        other => panic!("expected UploadBannerState::Succeeded, got {other:?}"),
    }
}
