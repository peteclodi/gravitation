//! End-to-end local `127.0.0.1:0` 2-step HTTP upload integration test for Android Bug Smasher
//! capture configuration in `gravitation-android`.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use gravitation_android::{
    android_abi_for_arch, android_bug_smasher_config, resolve_android_log_path, MIN_SDK_VERSION,
};
use gravitation_desktop::bug_smasher_rust::{
    encode_rgba_to_png, sha256_hex, BugPlatform, BugSeverity, FinalizeBugRequest, IngestBugRequest,
    UploadBannerState, WidgetAction, INGEST_KEY_HEADER,
};
use gravitation_desktop::{AppSession, BuildIdentity};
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

struct MockAndroidBugSmasherServer {
    base_url: String,
    state: Arc<Mutex<MockServerState>>,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl MockAndroidBugSmasherServer {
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

impl Drop for MockAndroidBugSmasherServer {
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
            let bug_id = "bug_android_int_001";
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
                "createdAt": "2026-12-23T23:05:00.000Z"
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

fn make_temp_internal_data_dir(name: &str) -> PathBuf {
    let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "gravitation_android_bs_int_{}_{}_{}",
        std::process::id(),
        seq,
        name
    ));
    let _ = fs::create_dir_all(&dir);
    dir
}

#[test]
fn android_bug_smasher_executes_full_two_step_upload_over_loopback() {
    let server = MockAndroidBugSmasherServer::start();
    let internal_data_dir = make_temp_internal_data_dir("fire_hd10");
    let log_path = resolve_android_log_path(Some(internal_data_dir.clone()))
        .expect("resolved Android internal log path");

    fs::write(
        &log_path,
        "[3000] [INFO] Android NativeActivity started (Vulkan Mali-G52 MC2)\n\
         [3001] [WARN] Touch pinch jitter user=tablet_tester@example.com Authorization: Bearer android_secret_42\n",
    )
    .expect("write internal gravitation.log");

    let build_identity = BuildIdentity {
        app_version: "2.0.109".to_owned(),
        commit_sha: "fedcba9876543210fedcba9876543210fedcba98".to_owned(),
        run_id: "77889900".to_owned(),
        built_at: "2026-12-27T17:26:29Z".to_owned(),
    };

    let cfg = android_bug_smasher_config(
        &server.base_url,
        "bsk_android_loopback_key",
        Some(internal_data_dir.clone()),
        Some("Mali-G52 MC2 (Vulkan, IntegratedGpu)"),
    )
    .with_project_id(Some("proj_gravitation_android".to_owned()));

    let mut bs = cfg.into_bug_smasher(build_identity);
    assert!(bs.is_configured());
    assert_eq!(bs.platform(), BugPlatform::Android);
    assert!(bs.is_touch_friendly());
    bs.update_viewport(1920, 1200, 1.5);

    let mut session = AppSession::new(
        RenderQualitySettings::for_tier(NativeQualityTier::Balanced),
        None,
    );
    session.set_bug_smasher(bs);
    assert!(session.hud.state.bug_reporter_enabled);

    // Open capture modal via touch/HUD action (no F9 keyboard required on Android tablets).
    session.apply_hud_action(HudAction::OpenBugReport);
    assert!(session.bug_smasher.is_modal_open());
    assert!(session.bug_smasher.take_pending_screenshot());

    // Supply a captured RGBA framebuffer PNG.
    let rgba = vec![
        12, 34, 240, 255, 240, 180, 20, 255, 40, 220, 90, 255, 255, 255, 255, 255,
    ];
    let png_bytes = encode_rgba_to_png(2, 2, &rgba).expect("encode 2x2 RGBA PNG");
    session.bug_smasher.set_screenshot_png(png_bytes.clone());

    let client = session
        .bug_smasher
        .client()
        .expect("configured Android client")
        .clone();
    {
        let widget = session.bug_smasher.widget_mut();
        widget.set_title("Fire HD 10 Vulkan bloom ring seam");
        widget.set_description("Captured on Fire HD 10 landscape at 1920x1200 Balanced tier.");
        widget.set_severity(BugSeverity::Medium);
        assert_eq!(widget.trigger_submit(&client), WidgetAction::Submitted);
    }

    // Pump non-blocking frames until background upload finishes.
    let raw_idle = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 800.0),
        )),
        ..Default::default()
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        let (mut out, _) = session.step_frame(0.016, 1280, 800, raw_idle.clone());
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
            bug_id: "bug_android_int_001".to_owned(),
        }
    );

    // Inspect exact Step 1, Step 2, and Step 3 payloads received by the local loopback server.
    let recorded = server.state.lock().expect("lock state");
    assert_eq!(
        recorded.ingest_key_header.as_deref(),
        Some("bsk_android_loopback_key")
    );
    assert_eq!(
        recorded.finalize_key_header.as_deref(),
        Some("bsk_android_loopback_key")
    );

    let ingest = recorded
        .ingest_request
        .as_ref()
        .expect("Step 1 ingest request recorded");
    assert_eq!(
        ingest.project_id.as_deref(),
        Some("proj_gravitation_android")
    );
    assert_eq!(ingest.platform, BugPlatform::Android);
    assert_eq!(ingest.severity, BugSeverity::Medium);
    assert_eq!(ingest.environment.platform, BugPlatform::Android);
    assert_eq!(ingest.environment.app_version.as_deref(), Some("2.0.109"));
    assert_eq!(
        ingest.environment.gpu_renderer.as_deref(),
        Some("Mali-G52 MC2 (Vulkan, IntegratedGpu)")
    );
    assert_eq!(ingest.environment.viewport_width, Some(1920));
    assert_eq!(ingest.environment.viewport_height, Some(1200));

    let expected_abi = android_abi_for_arch(std::env::consts::ARCH);
    let tags = ingest.tags.as_deref().expect("ingest tags present");
    assert!(tags.contains(&"android".to_owned()));
    assert!(tags.contains(&format!("arch:{}", std::env::consts::ARCH)));
    assert!(tags.contains(&format!("abi:{expected_abi}")));
    assert!(tags.contains(&format!("min-sdk:{MIN_SDK_VERSION}")));
    assert!(tags.contains(&"gpu:vulkan".to_owned()));

    // Every manifest item must match an uploaded PUT with exact MIME type, size, and SHA-256.
    assert!(ingest.artifacts.len() >= 4);
    for item in &ingest.artifacts {
        let put = recorded
            .puts
            .get(&item.artifact_id)
            .unwrap_or_else(|| panic!("missing PUT for artifact '{}'", item.artifact_id));
        assert_eq!(put.content_type, item.mime_type.as_str());
        assert_eq!(put.bytes.len() as u64, item.size_bytes);
        assert_eq!(sha256_hex(&put.bytes), item.sha256);
    }

    // Verify PNG screenshot artifact bytes.
    let shot_put = recorded.puts.get("screenshot").expect("screenshot PUT");
    assert_eq!(shot_put.content_type, "image/png");
    assert_eq!(&shot_put.bytes[..8], &PNG_MAGIC);
    assert_eq!(shot_put.bytes, png_bytes);

    // Verify app-private internal gravitation.log tail arrived and had PII redacted.
    let log_put = recorded.puts.get("log_file_1").expect("log_file_1 PUT");
    assert_eq!(log_put.content_type, "text/plain");
    let log_text = String::from_utf8(log_put.bytes.clone()).expect("UTF-8 log");
    assert!(log_text.contains("Android NativeActivity started"));
    assert!(log_text.contains("[REDACTED]"));
    assert!(!log_text.contains("tablet_tester@example.com"));
    assert!(!log_text.contains("android_secret_42"));

    // Verify custom-state.json contains live simulation state + Android ABI & GPU metadata.
    let state_put = recorded.puts.get("custom_state").expect("custom_state PUT");
    assert_eq!(state_put.content_type, "application/json");
    let state_json: serde_json::Value =
        serde_json::from_slice(&state_put.bytes).expect("valid custom-state.json");
    assert!(state_json["body_count"].as_u64().unwrap_or(0) > 0);
    assert!(state_json["sim_time_days"].is_number());
    assert_eq!(state_json["camera_mode"], "Orbit");
    assert_eq!(state_json["quality_tier"], "Balanced (Tier 1)");
    assert_eq!(state_json["gpu_backend"], "Vulkan (Android)");
    assert_eq!(
        state_json["gpu_adapter"],
        "Mali-G52 MC2 (Vulkan, IntegratedGpu)"
    );
    assert_eq!(state_json["android_abi"], expected_abi);
    assert_eq!(state_json["android_min_sdk"], i64::from(MIN_SDK_VERSION));
    assert_eq!(state_json["touch_friendly"], true);
    assert_eq!(
        state_json["commitSha"],
        "fedcba9876543210fedcba9876543210fedcba98"
    );
    assert_eq!(state_json["buildRunId"], "77889900");

    // Verify Step 3 finalize request lists every uploaded artifact ID.
    let finalize = recorded
        .finalize_request
        .as_ref()
        .expect("Step 3 finalize request recorded");
    assert_eq!(finalize.bug_id, "bug_android_int_001");
    assert_eq!(finalize.uploaded_artifact_ids.len(), ingest.artifacts.len());
    for item in &ingest.artifacts {
        assert!(finalize.uploaded_artifact_ids.contains(&item.artifact_id));
    }

    drop(recorded);
    let _ = fs::remove_dir_all(&internal_data_dir);
}
