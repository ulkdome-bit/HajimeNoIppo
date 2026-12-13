#![windows_subsystem = "windows"]

#[link(name = "advapi32")]
extern "C" {}

use std::fs;
use std::path::{Path, PathBuf};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Fullscreen, WindowBuilder};
use wry::http::{header::CONTENT_TYPE, Response, StatusCode};
use wry::WebViewBuilder;

#[derive(Debug)]
enum UserEvent {
    SetDisplayMode(String),
    Minimize,
    Exit,
}

fn resolve_web_root() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));

    let bundled = exe_dir.join("web");
    if bundled.join("index.html").is_file() {
        return bundled;
    }
    if exe_dir.join("index.html").is_file() {
        return exe_dir;
    }
    let mut cur = exe_dir.as_path();
    while let Some(parent) = cur.parent() {
        if parent.join("index.html").is_file() {
            return parent.to_path_buf();
        }
        cur = parent;
    }
    exe_dir
}

fn mime_for_path(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        _ => "application/octet-stream",
    }
}

fn main() -> wry::Result<()> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("HAJIME NO IPPO — Korakuen Hall Boxing")
        .with_inner_size(LogicalSize::new(1220.0, 740.0))
        .with_min_inner_size(LogicalSize::new(920.0, 560.0))
        .build(&event_loop)
        .expect("Failed to create application window");

    let web_root = resolve_web_root();

    let _webview = WebViewBuilder::new()
        .with_custom_protocol("ippo".into(), move |_id, request| {
            let mut req_path = request.uri().path().trim_start_matches('/').to_string();
            if req_path.is_empty() {
                req_path = "index.html".to_string();
            }
            // Prevent path traversal
            if req_path.contains("..") {
                return Response::builder()
                    .status(StatusCode::FORBIDDEN)
                    .body(Vec::new().into())
                    .unwrap();
            }
            let file_path = web_root.join(&req_path);
            match fs::read(&file_path) {
                Ok(bytes) => Response::builder()
                    .status(StatusCode::OK)
                    .header(CONTENT_TYPE, mime_for_path(&file_path))
                    .body(bytes.into())
                    .unwrap(),
                Err(_) => Response::builder()
                    .status(StatusCode::NOT_FOUND)
                    .body(b"Not Found".to_vec().into())
                    .unwrap(),
            }
        })
        .with_ipc_handler(move |req| {
            let body = req.body();
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
                if let Some(cmd) = val.get("cmd").and_then(|v| v.as_str()) {
                    match cmd {
                        "setDisplayMode" => {
                            let mode = val
                                .get("mode")
                                .and_then(|v| v.as_str())
                                .unwrap_or("windowed")
                                .to_string();
                            let _ = proxy.send_event(UserEvent::SetDisplayMode(mode));
                        }
                        "minimize" => {
                            let _ = proxy.send_event(UserEvent::Minimize);
                        }
                        "exit" => {
                            let _ = proxy.send_event(UserEvent::Exit);
                        }
                        _ => {}
                    }
                }
            }
        })
        .with_url("http://ippo.localhost/index.html")
        .build(&window)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(user_event) => match user_event {
                UserEvent::SetDisplayMode(mode) => {
                    if mode == "fullscreen" {
                        window.set_fullscreen(Some(Fullscreen::Borderless(None)));
                    } else {
                        window.set_fullscreen(None);
                    }
                }
                UserEvent::Minimize => {
                    window.set_minimized(true);
                }
                UserEvent::Exit => {
                    *control_flow = ControlFlow::Exit;
                }
            },
            _ => {}
        }
    });
}
