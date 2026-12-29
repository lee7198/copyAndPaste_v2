mod appearance;
mod store;

use appearance::Appearance;
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};
use store::{Item, Store};
use tauri::{Manager, State, WebviewWindow, WindowEvent};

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

fn position_path() -> PathBuf {
    appearance::path().with_file_name("window.json")
}

/// 모니터 구성을 구분하는 키. 모니터 이름(DISPLAY1 등)은 다시 연결하면 바뀔 수 있어 배치와 해상도를 쓴다.
fn layout_key(mut rects: Vec<(i32, i32, u32, u32)>) -> String {
    rects.sort_unstable();
    rects.iter().map(|(x, y, w, h)| format!("{x},{y},{w}x{h}")).collect::<Vec<_>>().join(";")
}

fn monitor_key(monitors: &[tauri::Monitor]) -> String {
    layout_key(monitors.iter().map(|m| (m.position().x, m.position().y, m.size().width, m.size().height)).collect())
}

fn read_positions() -> Value {
    std::fs::read_to_string(position_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// 지금 구성의 위치와 마지막 위치(x, y)를 갱신하고, 다른 구성의 위치는 남겨 둔다.
fn remember(mut saved: Value, key: &str, x: i32, y: i32) -> Value {
    // 손상된 파일에 인덱스로 쓰면 패닉이 나므로 객체가 아니면 새로 만든다
    if !saved.is_object() {
        saved = json!({});
    }
    if !saved["layouts"].is_object() {
        saved["layouts"] = json!({});
    }
    saved["layouts"][key] = json!({ "x": x, "y": y });
    saved["x"] = x.into();
    saved["y"] = y.into();
    saved
}

/// 지금 구성에 저장된 위치. 처음 보는 구성이면 마지막 위치를 쓴다.
fn saved_position(saved: &Value, key: &str) -> Option<(i32, i32)> {
    let v = saved["layouts"].get(key).unwrap_or(saved);
    Some((v["x"].as_i64()? as i32, v["y"].as_i64()? as i32))
}

/// 종료할 때 창 위치를 저장한다. 최소화·최대화 상태의 좌표는 의미가 없어 건너뛴다.
fn save_position(window: &tauri::Window) {
    if window.is_minimized().unwrap_or(true) || window.is_maximized().unwrap_or(true) {
        return;
    }
    if let Ok(p) = window.outer_position() {
        let key = monitor_key(&window.available_monitors().unwrap_or_default());
        let json = remember(read_positions(), &key, p.x, p.y).to_string();
        let _ = store::atomic_write(&position_path(), json.as_bytes());
    }
}

/// 저장된 위치가 지금 연결된 모니터 안일 때만 복원한다 (화면 밖이면 기본 위치).
fn restore_position(window: &WebviewWindow) {
    let monitors = window.available_monitors().unwrap_or_default();
    let Some((x, y)) = saved_position(&read_positions(), &monitor_key(&monitors)) else { return };
    let visible = monitors.iter().any(|m| {
        let (p, s) = (m.position(), m.size());
        // 제목줄을 잡을 수 있도록 왼쪽 위 근처가 모니터 안에 있어야 한다
        x + 50 >= p.x && x + 50 < p.x + s.width as i32 && y >= p.y && y + 20 < p.y + s.height as i32
    });
    if visible {
        let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    }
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
        .setup(|app| {
            if let Some(w) = app.get_webview_window("main") {
                restore_position(&w);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::CloseRequested { .. }) {
                save_position(window);
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_are_kept_per_monitor_layout() {
        let laptop = layout_key(vec![(0, 0, 1920, 1080)]);
        let dual = layout_key(vec![(1920, 0, 2560, 1440), (0, 0, 1920, 1080)]);
        assert_eq!(dual, layout_key(vec![(0, 0, 1920, 1080), (1920, 0, 2560, 1440)]));

        let saved = remember(Value::Null, &dual, 3000, 100);
        assert_eq!(saved_position(&saved, &laptop), Some((3000, 100)));
        let saved = remember(saved, &laptop, 50, 60);
        assert_eq!(saved_position(&saved, &dual), Some((3000, 100)));
        assert_eq!(saved_position(&saved, &laptop), Some((50, 60)));

        // 이전 형식 파일과 손상된 파일
        assert_eq!(saved_position(&json!({ "x": 1, "y": 2 }), &dual), Some((1, 2)));
        for bad in [json!([1]), json!({ "layouts": "x" })] {
            assert_eq!(saved_position(&remember(bad, &dual, 1, 2), &dual), Some((1, 2)));
        }
    }
}
