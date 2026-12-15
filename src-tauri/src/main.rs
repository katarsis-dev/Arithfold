#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod offline;
use arithfold_core::studio::Studio;
use serde_json::Value;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use tauri::Manager;

#[derive(Default)]
struct Cancellation(Arc<AtomicU64>);
#[tauri::command]
fn cancel(state: tauri::State<Cancellation>) {
    state.0.fetch_add(1, Ordering::SeqCst);
}

#[tauri::command]
async fn execute(
    app: tauri::AppHandle,
    state: tauri::State<'_, Cancellation>,
    request: Value,
) -> Result<Value, String> {
    dispatch(app, state, request, None).await
}
#[tauri::command]
async fn observed(
    app: tauri::AppHandle,
    state: tauri::State<'_, Cancellation>,
    request: Value,
    progress: tauri::ipc::Channel<Value>,
) -> Result<Value, String> {
    dispatch(app, state, request, Some(progress)).await
}
async fn dispatch(
    app: tauri::AppHandle,
    state: tauri::State<'_, Cancellation>,
    request: Value,
    progress: Option<tauri::ipc::Channel<Value>>,
) -> Result<Value, String> {
    let root = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("projects");
    let counter = state.0.clone();
    let ticket = counter.load(Ordering::SeqCst);
    let operation = request["op"].as_str().unwrap_or_default().trim();
    if matches!(operation, "app_info" | "verify_update") {
        return offline::handle(operation).await;
    }
    if operation == "save_report" {
        let format = match request["format"].as_str() {
            Some("csv") => "csv",
            Some("xlsx") => "xlsx",
            Some("pdf") => "pdf",
            _ => return Err("Choose a report format".into()),
        };
        let dialog = rfd::AsyncFileDialog::new()
            .add_filter(format.to_uppercase(), &[format])
            .set_file_name(format!("Arithfold-report.{format}"));
        let Some(file) = dialog.save_file().await else {
            return Ok(Value::Null);
        };
        let mut path = file.path().to_path_buf();
        if path.extension().is_none() {
            path.set_extension(format);
        }
        return tauri::async_runtime::spawn_blocking(move || {
            Studio::new(&root)
                .and_then(|studio| {
                    studio.save_report(&request, &path, || counter.load(Ordering::SeqCst) != ticket)
                })
                .map(|_| Value::Bool(true))
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?;
    }
    if matches!(operation, "backup" | "restore") {
        let restore = operation == "restore";
        let dialog = rfd::AsyncFileDialog::new().add_filter("Arithfold backup", &["afbackup"]);
        let selected = if restore {
            dialog.pick_file().await
        } else {
            dialog.set_file_name("Arithfold.afbackup").save_file().await
        };
        let Some(file) = selected else {
            return Ok(Value::Null);
        };
        return tauri::async_runtime::spawn_blocking(move || {
            let cancelled = || counter.load(Ordering::SeqCst) != ticket;
            Studio::new(&root)
                .and_then(|studio| {
                    if restore {
                        studio.restore(file.path(), cancelled).map(Value::String)
                    } else {
                        studio.backup(
                            request["id"].as_str().ok_or("Choose project")?,
                            file.path(),
                            cancelled,
                        )?;
                        Ok(Value::Bool(true))
                    }
                })
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?;
    }
    tauri::async_runtime::spawn_blocking(move || {
        Studio::new(&root)
            .and_then(|s| {
                s.execute_observed(
                    request,
                    || counter.load(Ordering::SeqCst) != ticket,
                    |phase, count| {
                        if let Some(channel) = &progress {
                            let _ = channel.send(serde_json::json!({"phase":phase,"count":count}));
                        }
                    },
                )
            })
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[cfg(debug_assertions)]
#[tauri::command]
fn finish_smoke(app: tauri::AppHandle, result: String) {
    if std::env::var_os("ARITHFOLD_SMOKE").is_some() {
        if let Some(frame) = result.strip_prefix("FRAME:") {
            eprintln!("FRAME:{frame}");
            return;
        }
        eprintln!("Native bank journey: {result}");
        app.exit(if result == "OK" { 0 } else { 1 });
    }
}
fn main() {
    let builder = tauri::Builder::default().manage(Cancellation::default());
    #[cfg(debug_assertions)]
    let builder = builder
        .on_page_load(|window, event| {
            if std::env::var_os("ARITHFOLD_SMOKE").is_some()
                && matches!(event.event(), tauri::webview::PageLoadEvent::Finished)
            {
                if std::env::var_os("ARITHFOLD_FRAMES").is_some() {
                    window
                        .window()
                        .set_decorations(false)
                        .expect("test decorations");
                    let width = if std::env::var("ARITHFOLD_FRAMES").as_deref() == Ok("1920") {
                        1920
                    } else {
                        1280
                    };
                    window
                        .window()
                        .set_size(tauri::LogicalSize::new(width, width * 9 / 16))
                        .expect("test viewport");
                    let theme = if std::env::var("ARITHFOLD_SMOKE_THEME").as_deref() == Ok("Dark") {
                        "Dark"
                    } else {
                        "Light"
                    };
                    window
                        .eval(format!(
                            "window.frameWidth={width};window.qaTheme='{theme}'"
                        ))
                        .expect("visual test mode");
                }
                window
                    .eval(include_str!("../tests/smoke.js"))
                    .expect("inject test");
            }
        })
        .invoke_handler(tauri::generate_handler![
            execute,
            observed,
            cancel,
            finish_smoke
        ]);
    #[cfg(not(debug_assertions))]
    let builder = builder.invoke_handler(tauri::generate_handler![execute, observed, cancel]);
    builder
        .run(tauri::generate_context!())
        .expect("Arithfold desktop failed");
}
