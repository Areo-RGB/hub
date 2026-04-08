#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::io::Cursor;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use tauri::{Manager, RunEvent};
use tauri_plugin_dialog::DialogExt;

const BACKEND_PORT: u16 = 3000;
const HEALTH_TIMEOUT_SECS: u64 = 60;
const HEALTH_RETRY_DELAY_MS: u64 = 1000;
const BACKEND_ENTRY_RELATIVE: &str = "dist/index.js";
const RUNTIME_DIR_NAME: &str = "desktop-runtime";
const DEFAULT_SETTINGS_NAME: &str = "mcp_settings.json";
const EXTRACTED_RUNTIME_DIR: &str = "runtime";
const RUNTIME_MARKER_FILE: &str = ".embedded-runtime-id";
const EMBEDDED_RUNTIME_ARCHIVE: &[u8] =
  include_bytes!(concat!(env!("OUT_DIR"), "/desktop-runtime.zip"));
const EMBEDDED_RUNTIME_ID: &str = env!("MCPHUB_EMBEDDED_RUNTIME_ID");

struct BackendState {
  child: Mutex<Option<Child>>,
}

fn main() {
  tauri::Builder::default()
    .plugin(tauri_plugin_dialog::init())
    .manage(BackendState {
      child: Mutex::new(None),
    })
    .setup(|app| {
      if let Err(error) = start_backend_and_open_window(app) {
        show_error_and_exit(app.handle(), "Failed to start MCPHub Desktop", &error);
      }
      Ok(())
    })
    .build(tauri::generate_context!())
    .expect("failed to build Tauri application")
    .run(|app_handle, event| match event {
      RunEvent::Exit | RunEvent::ExitRequested { .. } => {
        terminate_backend(app_handle);
      }
      _ => {}
    });
}

fn start_backend_and_open_window(app: &mut tauri::App) -> Result<(), String> {
  ensure_node_runtime(app)?;

  let runtime_dir = resolve_runtime_dir(app.handle())?;
  ensure_user_settings_file(app, &runtime_dir)?;

  let backend_entry = runtime_dir.join(BACKEND_ENTRY_RELATIVE);
  if !backend_entry.exists() {
    return Err(format!(
      "Missing backend entrypoint at {}",
      backend_entry.to_string_lossy()
    ));
  }

  let mut command = Command::new("node");
  command
    .arg(BACKEND_ENTRY_RELATIVE)
    .current_dir(&runtime_dir)
    .env("PORT", BACKEND_PORT.to_string())
    .env("BASE_PATH", "")
    .env("MCPHUB_PACKAGE_ROOT", &runtime_dir)
    .env(
      "MCPHUB_SETTING_PATH",
      app
        .path()
        .app_data_dir()
        .map_err(|error| format!("Failed to resolve app data directory: {error}"))?
        .join(DEFAULT_SETTINGS_NAME),
    )
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());

  let child = command
    .spawn()
    .map_err(|error| format!("Failed to spawn backend process: {error}"))?;

  {
    let state = app.state::<BackendState>();
    let mut guard = state
      .child
      .lock()
      .map_err(|_| "Failed to lock backend process state".to_string())?;
    *guard = Some(child);
  }

  let app_handle = app.handle().clone();
  thread::spawn(move || {
    if wait_for_health() {
      if let Some(window) = app_handle.get_webview_window("main") {
        let _ = window.eval("window.location.replace('http://127.0.0.1:3000');");
        let _ = window.show();
        let _ = window.set_focus();
      }
      return;
    }

    show_error_and_exit(
      &app_handle,
      "MCPHub backend did not become healthy",
      "The desktop shell could not connect to http://127.0.0.1:3000/health within the startup timeout.",
    );
  });

  Ok(())
}

fn ensure_node_runtime(app: &tauri::App) -> Result<(), String> {
  let output = Command::new("node")
    .arg("--version")
    .output()
    .map_err(|_| "Node.js was not found on PATH".to_string())?;

  if !output.status.success() {
    return Err("Node.js is installed but not executable".to_string());
  }

  let version_raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
  let major = parse_node_major(&version_raw)
    .ok_or_else(|| format!("Could not parse Node.js version output: {version_raw}"))?;

  if major < 20 {
    return Err(format!(
      "Detected Node.js {version_raw}. MCPHub Desktop requires Node.js 20 or newer."
    ));
  }

  if app.get_webview_window("main").is_none() {
    return Err("Main window is not available".to_string());
  }

  Ok(())
}

fn parse_node_major(version: &str) -> Option<u64> {
  let normalized = version.trim().trim_start_matches('v');
  normalized.split('.').next()?.parse::<u64>().ok()
}

fn resolve_runtime_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
  if let Ok(path) = ensure_embedded_runtime(app) {
    return Ok(path);
  }

  let mut attempted_paths: Vec<PathBuf> = Vec::new();

  if let Ok(custom_path) = std::env::var("MCPHUB_DESKTOP_RUNTIME_DIR") {
    let path = PathBuf::from(custom_path);
    attempted_paths.push(path.clone());
    if runtime_dir_is_valid(&path) {
      return Ok(path);
    }
  }

  if let Ok(resource_dir) = app.path().resource_dir() {
    let runtime_path = resource_dir.join(RUNTIME_DIR_NAME);
    attempted_paths.push(runtime_path.clone());
    if runtime_dir_is_valid(&runtime_path) {
      return Ok(runtime_path);
    }
    attempted_paths.push(resource_dir.clone());
    if runtime_dir_is_valid(&resource_dir) {
      return Ok(resource_dir);
    }
  }

  let fallback = std::env::current_dir()
    .map_err(|error| format!("Failed to resolve current directory: {error}"))?
    .join(RUNTIME_DIR_NAME);
  attempted_paths.push(fallback.clone());
  if runtime_dir_is_valid(&fallback) {
    return Ok(fallback);
  }

  Err(format!(
    "Could not find runtime directory. Checked: {}",
    attempted_paths
      .iter()
      .map(|path| path.to_string_lossy().to_string())
      .collect::<Vec<String>>()
      .join(", ")
  ))
}

fn ensure_embedded_runtime(app: &tauri::AppHandle) -> Result<PathBuf, String> {
  let app_data_dir = app
    .path()
    .app_data_dir()
    .map_err(|error| format!("Failed to resolve app data directory: {error}"))?;
  fs::create_dir_all(&app_data_dir)
    .map_err(|error| format!("Failed to create app data directory: {error}"))?;

  let runtime_dir = app_data_dir.join(EXTRACTED_RUNTIME_DIR);
  let marker_path = runtime_dir.join(RUNTIME_MARKER_FILE);

  if runtime_dir_is_valid(&runtime_dir) && marker_matches(&marker_path)? {
    return Ok(runtime_dir);
  }

  if runtime_dir.exists() {
    fs::remove_dir_all(&runtime_dir)
      .map_err(|error| format!("Failed to clear previous embedded runtime: {error}"))?;
  }
  fs::create_dir_all(&runtime_dir)
    .map_err(|error| format!("Failed to create embedded runtime directory: {error}"))?;

  extract_embedded_runtime_archive(&runtime_dir)?;
  fs::write(&marker_path, EMBEDDED_RUNTIME_ID)
    .map_err(|error| format!("Failed to write runtime marker: {error}"))?;

  Ok(runtime_dir)
}

fn marker_matches(marker_path: &Path) -> Result<bool, String> {
  if !marker_path.exists() {
    return Ok(false);
  }
  let value = fs::read_to_string(marker_path)
    .map_err(|error| format!("Failed to read runtime marker: {error}"))?;
  Ok(value.trim() == EMBEDDED_RUNTIME_ID)
}

fn extract_embedded_runtime_archive(target_dir: &Path) -> Result<(), String> {
  let cursor = Cursor::new(EMBEDDED_RUNTIME_ARCHIVE);
  let mut archive =
    zip::ZipArchive::new(cursor).map_err(|error| format!("Failed to open embedded runtime archive: {error}"))?;

  for index in 0..archive.len() {
    let mut file = archive
      .by_index(index)
      .map_err(|error| format!("Failed to read runtime archive entry: {error}"))?;

    let Some(relative_path) = file.enclosed_name().map(|path| path.to_path_buf()) else {
      continue;
    };
    let output_path = target_dir.join(relative_path);

    if file.is_dir() {
      fs::create_dir_all(&output_path).map_err(|error| {
        format!(
          "Failed to create runtime directory {}: {error}",
          output_path.to_string_lossy()
        )
      })?;
      continue;
    }

    if let Some(parent_dir) = output_path.parent() {
      fs::create_dir_all(parent_dir).map_err(|error| {
        format!(
          "Failed to create runtime parent directory {}: {error}",
          parent_dir.to_string_lossy()
        )
      })?;
    }

    let mut output_file = fs::File::create(&output_path)
      .map_err(|error| format!("Failed to create runtime file {}: {error}", output_path.to_string_lossy()))?;
    std::io::copy(&mut file, &mut output_file).map_err(|error| {
      format!(
        "Failed to write runtime file {}: {error}",
        output_path.to_string_lossy()
      )
    })?;
  }

  Ok(())
}

fn runtime_dir_is_valid(path: &Path) -> bool {
  path.join(BACKEND_ENTRY_RELATIVE).exists()
    && path.join(DEFAULT_SETTINGS_NAME).exists()
    && path.join("frontend").join("dist").join("index.html").exists()
}

fn ensure_user_settings_file(app: &tauri::App, runtime_dir: &Path) -> Result<(), String> {
  let app_data_dir = app
    .path()
    .app_data_dir()
    .map_err(|error| format!("Failed to resolve app data directory: {error}"))?;
  fs::create_dir_all(&app_data_dir)
    .map_err(|error| format!("Failed to create app data directory: {error}"))?;

  let user_settings_path = app_data_dir.join(DEFAULT_SETTINGS_NAME);
  if user_settings_path.exists() {
    return Ok(());
  }

  let default_settings_path = runtime_dir.join(DEFAULT_SETTINGS_NAME);
  if !default_settings_path.exists() {
    return Err(format!(
      "Default settings file not found at {}",
      default_settings_path.to_string_lossy()
    ));
  }

  fs::copy(&default_settings_path, &user_settings_path).map_err(|error| {
    format!(
      "Failed to seed settings from {} to {}: {error}",
      default_settings_path.to_string_lossy(),
      user_settings_path.to_string_lossy()
    )
  })?;

  Ok(())
}

fn wait_for_health() -> bool {
  let addr = SocketAddr::from(([127, 0, 0, 1], BACKEND_PORT));
  let timeout = Duration::from_secs(HEALTH_TIMEOUT_SECS);
  let started = Instant::now();

  while started.elapsed() < timeout {
    if check_health(addr) {
      return true;
    }
    thread::sleep(Duration::from_millis(HEALTH_RETRY_DELAY_MS));
  }

  false
}

fn check_health(addr: SocketAddr) -> bool {
  let connect_timeout = Duration::from_millis(500);
  let read_timeout = Duration::from_millis(800);

  let mut stream = match TcpStream::connect_timeout(&addr, connect_timeout) {
    Ok(stream) => stream,
    Err(_) => return false,
  };

  let _ = stream.set_read_timeout(Some(read_timeout));
  let _ = stream.set_write_timeout(Some(read_timeout));

  let request = format!(
    "GET /health HTTP/1.1\r\nHost: 127.0.0.1:{BACKEND_PORT}\r\nConnection: close\r\n\r\n"
  );

  if stream.write_all(request.as_bytes()).is_err() {
    return false;
  }

  let mut response = String::new();
  if stream.read_to_string(&mut response).is_err() {
    return false;
  }

  response.starts_with("HTTP/1.1 200") || response.starts_with("HTTP/1.0 200")
}

fn show_error_and_exit(app: &tauri::AppHandle, title: &str, body: &str) {
  app
    .dialog()
    .message(body)
    .title(title)
    .kind(tauri_plugin_dialog::MessageDialogKind::Error)
    .blocking_show();
  terminate_backend(app);
  app.exit(1);
}

fn terminate_backend(app: &tauri::AppHandle) {
  let state = app.state::<BackendState>();
  let mut guard = match state.child.lock() {
    Ok(guard) => guard,
    Err(_) => return,
  };

  let Some(mut child) = guard.take() else {
    return;
  };

  let pid = child.id();

  #[cfg(target_os = "windows")]
  {
    let _ = Command::new("taskkill")
      .arg("/PID")
      .arg(pid.to_string())
      .arg("/T")
      .arg("/F")
      .status();
  }

  #[cfg(not(target_os = "windows"))]
  {
    let _ = child.kill();
  }

  let _ = child.wait();
}
