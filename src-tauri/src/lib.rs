mod appearance;
mod store;

use appearance::Appearance;
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};
use store::{Item, Store};
use tauri::{State, WebviewWindow};

struct AppState {
    store: Mutex<Store>,
    appearance: Mutex<Appearance>,
    appearance_path: PathBuf,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// data.json은 exe와 같은 폴더에 둔다 (파이썬 앱의 `./data.json`과 같은 위치).
/// 개발 중에는 COPYANDPASTE_DATA로 다른 경로를 쓸 수 있다.
fn data_path() -> PathBuf {
    if let Some(p) = std::env::var_os("COPYANDPASTE_DATA") {
        return p.into();
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("data.json")))
        .unwrap_or_else(|| "data.json".into())
}

#[derive(Serialize)]
struct Snapshot {
    items: Vec<Item>,
    error: Option<String>,
}

#[tauri::command]
fn get_state(state: State<AppState>) -> Snapshot {
    let s = lock(&state.store);
    Snapshot {
        items: s.items().to_vec(),
        error: s.load_error().map(str::to_string),
    }
}

#[tauri::command]
fn add_item(state: State<AppState>, key: String, value: String) -> Result<Vec<Item>, String> {
    let mut s = lock(&state.store);
    s.add(key, value)?;
    Ok(s.items().to_vec())
}

#[tauri::command]
fn update_item(state: State<AppState>, index: usize, key: String, value: String) -> Result<Vec<Item>, String> {
    let mut s = lock(&state.store);
    s.update(index, key, value)?;
    Ok(s.items().to_vec())
}

#[tauri::command]
fn delete_item(state: State<AppState>, index: usize) -> Result<Vec<Item>, String> {
    let mut s = lock(&state.store);
    s.delete(index)?;
    Ok(s.items().to_vec())
}

#[tauri::command]
fn reorder(state: State<AppState>, from: usize, to: usize) -> Result<Vec<Item>, String> {
    let mut s = lock(&state.store);
    s.reorder(from, to)?;
    Ok(s.items().to_vec())
}

#[tauri::command]
fn copy_item(state: State<AppState>, index: usize) -> Result<(), String> {
    let text = lock(&state.store).value_at(index).ok_or("항목을 찾을 수 없습니다.")?;
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(text))
        .map_err(|e| format!("클립보드에 복사할 수 없습니다. ({e})"))
}

#[tauri::command]
fn open_app_folder(state: State<AppState>) -> Result<(), String> {
    let dir = lock(&state.store)
        .path()
        .parent()
        .map(Path::to_path_buf)
        .ok_or("폴더를 찾을 수 없습니다.")?;
    std::process::Command::new("explorer")
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("폴더를 열 수 없습니다. ({e})"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Applied {
    appearance: Appearance,
    /// 요청한 블러가 실제로 적용됐는지. false면 화면은 불투명하게 그린다.
    backdrop_active: bool,
}

/// 블러는 선택 기능이다. 실패해도 앱은 불투명 창으로 정상 동작한다.
#[cfg(windows)]
fn apply_backdrop(window: &WebviewWindow, mode: &str) -> bool {
    use window_vibrancy::{apply_acrylic, apply_mica, clear_acrylic, clear_mica};
    let _ = clear_acrylic(window);
    let _ = clear_mica(window);
    // 틴트의 실제 색과 투명도는 CSS가 그린다. 아크릴은 알파가 0이 아니어야 한다.
    let tint = Some((18, 18, 20, 1));
    match mode {
        "acrylic" => apply_acrylic(window, tint).is_ok(),
        "mica" => apply_mica(window, None).is_ok(),
        _ => false,
    }
}

#[cfg(not(windows))]
fn apply_backdrop(_window: &WebviewWindow, _mode: &str) -> bool {
    false
}

#[tauri::command]
fn get_appearance(state: State<AppState>) -> Appearance {
    lock(&state.appearance).clone()
}

#[tauri::command]
fn set_appearance(
    window: WebviewWindow,
    state: State<AppState>,
    values: serde_json::Value,
) -> Result<Applied, String> {
    let a = appearance::normalize(&values);
    appearance::save(&state.appearance_path, &a)?;
    *lock(&state.appearance) = a.clone();
    let backdrop_active = apply_backdrop(&window, &a.backdrop);
    Ok(Applied { appearance: a, backdrop_active })
}

/// 첫 화면이 그려진 뒤 창을 보여준다 (흰 화면 깜빡임 방지).
#[tauri::command]
fn ready(window: WebviewWindow, state: State<AppState>) -> Applied {
    let a = lock(&state.appearance).clone();
    let backdrop_active = apply_backdrop(&window, &a.backdrop);
    let _ = window.show();
    let _ = window.set_focus();
    Applied { appearance: a, backdrop_active }
}

pub fn run() {
    let appearance_path = appearance::path();
    let appearance = appearance::load(&appearance_path);
    tauri::Builder::default()
        .manage(AppState {
            store: Mutex::new(Store::load(data_path())),
            appearance: Mutex::new(appearance),
            appearance_path,
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            add_item,
            update_item,
            delete_item,
            reorder,
            copy_item,
            open_app_folder,
            get_appearance,
            set_appearance,
            ready,
        ])
        .run(tauri::generate_context!())
        .expect("앱을 시작할 수 없습니다");
}
