//! data.json 저장소. 기존 파이썬 앱과 같은 형식:
//! `{"font_size": 15, "list": [{"key": "...", "value": "..."}]}`

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Item {
    pub key: String,
    pub value: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Doc {
    // 파이썬 앱이 쓴 값을 그대로 보존한다 (지금은 쓰이지 않는 필드).
    #[serde(default = "default_font_size")]
    font_size: Value,
    #[serde(default)]
    list: Vec<Item>,
    // 모르는 최상위 필드도 저장할 때 그대로 남긴다.
    #[serde(flatten)]
    extra: Map<String, Value>,
}

fn default_font_size() -> Value {
    json!(15)
}

impl Default for Doc {
    fn default() -> Self {
        Doc {
            font_size: default_font_size(),
            list: Vec::new(),
            extra: Map::new(),
        }
    }
}

/// 임시 파일에 쓴 뒤 교체한다. 쓰는 도중 종료돼도 원본이 잘리지 않는다.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let result = (|| -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result.map_err(|e| e.to_string())
}

pub struct Store {
    path: PathBuf,
    doc: Doc,
    // 읽기에 실패하면 파일을 건드리지 않고 모든 변경을 막는다 (빈 값으로 덮어쓰기 방지).
    load_error: Option<String>,
}

impl Store {
    pub fn load(path: PathBuf) -> Self {
        let (doc, load_error) = match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Doc>(text.trim_start_matches('\u{feff}')) {
                Ok(doc) => (doc, None),
                Err(e) => (
                    Doc::default(),
                    Some(format!(
                        "data.json을 읽을 수 없어 변경을 막았습니다. 파일은 그대로 두었습니다. ({e})"
                    )),
                ),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Doc::default(), None),
            Err(e) => (
                Doc::default(),
                Some(format!("data.json을 열 수 없어 변경을 막았습니다. ({e})")),
            ),
        };
        Store { path, doc, load_error }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load_error(&self) -> Option<&str> {
        self.load_error.as_deref()
    }

    pub fn items(&self) -> &[Item] {
        &self.doc.list
    }

    pub fn value_at(&self, index: usize) -> Option<String> {
        self.doc.list.get(index).map(|i| i.value.clone())
    }

    fn save(&self) -> Result<(), String> {
        let json = serde_json::to_string_pretty(&self.doc).map_err(|e| e.to_string())?;
        atomic_write(&self.path, json.as_bytes()).map_err(|e| format!("저장할 수 없습니다. ({e})"))
    }

    /// 변경 후 저장. 저장에 실패하면 메모리 상태도 되돌린다.
    fn commit(&mut self, f: impl FnOnce(&mut Vec<Item>) -> Result<(), String>) -> Result<(), String> {
        if let Some(e) = &self.load_error {
            return Err(e.clone());
        }
        let backup = self.doc.list.clone();
        f(&mut self.doc.list)?;
        if let Err(e) = self.save() {
            self.doc.list = backup;
            return Err(e);
        }
        Ok(())
    }

    pub fn add(&mut self, key: String, value: String) -> Result<(), String> {
        let (key, value) = (key.trim().to_string(), value.trim().to_string());
        if key.is_empty() && value.is_empty() {
            return Err("이름이나 내용을 입력하세요.".into());
        }
        self.commit(|list| {
            list.push(Item { key, value });
            Ok(())
        })
    }

    pub fn update(&mut self, index: usize, key: String, value: String) -> Result<(), String> {
        let (key, value) = (key.trim().to_string(), value.trim().to_string());
        if key.is_empty() && value.is_empty() {
            return Err("이름이나 내용을 입력하세요.".into());
        }
        self.commit(|list| {
            *list.get_mut(index).ok_or("항목을 찾을 수 없습니다.")? = Item { key, value };
            Ok(())
        })
    }

    pub fn delete(&mut self, index: usize) -> Result<(), String> {
        self.commit(|list| {
            if index >= list.len() {
                return Err("항목을 찾을 수 없습니다.".into());
            }
            list.remove(index);
            Ok(())
        })
    }

    /// `from` 위치의 항목을 `to` 위치로 옮긴다.
    pub fn reorder(&mut self, from: usize, to: usize) -> Result<(), String> {
        self.commit(|list| {
            if from >= list.len() || to >= list.len() {
                return Err("항목을 찾을 수 없습니다.".into());
            }
            let item = list.remove(from);
            list.insert(to, item);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cap-test-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("data.json")
    }

    // 파이썬 앱이 실제로 쓰는 모양 (indent=2, ensure_ascii=False).
    const PY_FILE: &str = "{\n  \"font_size\": 15,\n  \"list\": [\n    {\n      \"key\": \"이메일\",\n      \"value\": \"a@b.com\"\n    },\n    {\n      \"key\": \"주소\",\n      \"value\": \"서울\\n강남\"\n    }\n  ]\n}";

    #[test]
    fn reads_python_file_and_rewrites_identically() {
        let path = temp_path("roundtrip");
        fs::write(&path, PY_FILE).unwrap();
        let mut store = Store::load(path.clone());
        assert!(store.load_error().is_none());
        assert_eq!(store.items().len(), 2);
        assert_eq!(store.items()[1].value, "서울\n강남");
        // 항목을 바꿨다가 되돌리면 파일이 바이트 단위로 같아야 한다.
        store.add("x".into(), "y".into()).unwrap();
        store.delete(2).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), PY_FILE);
    }

    #[test]
    fn keeps_unknown_fields_and_tolerates_missing_ones() {
        let path = temp_path("extra");
        fs::write(&path, "{\"list\": [], \"memo\": {\"a\": 1}}").unwrap();
        let mut store = Store::load(path.clone());
        store.add("k".into(), "v".into()).unwrap();
        let saved: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["memo"]["a"], 1);
        assert_eq!(saved["font_size"], 15);
        assert_eq!(saved["list"][0]["key"], "k");
    }

    #[test]
    fn missing_file_starts_empty_and_is_created_on_first_save() {
        let path = temp_path("missing");
        let mut store = Store::load(path.clone());
        assert!(store.items().is_empty() && !path.exists());
        store.add("a".into(), "b".into()).unwrap();
        assert!(path.exists());
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn broken_file_is_left_untouched_and_blocks_changes() {
        let path = temp_path("broken");
        fs::write(&path, "{ not json").unwrap();
        let mut store = Store::load(path.clone());
        assert!(store.load_error().is_some());
        assert!(store.add("a".into(), "b".into()).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    }

    #[test]
    fn utf8_bom_is_accepted() {
        let path = temp_path("bom");
        fs::write(&path, format!("\u{feff}{PY_FILE}")).unwrap();
        assert_eq!(Store::load(path).items().len(), 2);
    }

    #[test]
    fn reorder_moves_item_and_persists() {
        let path = temp_path("reorder");
        fs::write(&path, PY_FILE).unwrap();
        let mut store = Store::load(path.clone());
        store.reorder(0, 1).unwrap();
        assert_eq!(Store::load(path).items()[0].key, "주소");
        assert!(store.reorder(0, 5).is_err());
    }

    #[test]
    fn failed_save_rolls_back_memory() {
        let path = temp_path("rollback");
        let mut store = Store::load(path.clone());
        // 파일이 있어야 할 자리를 디렉터리로 막아 저장을 실패시킨다.
        fs::create_dir_all(&path).unwrap();
        assert!(store.add("a".into(), "b".into()).is_err());
        assert!(store.items().is_empty());
    }

    #[test]
    fn rejects_empty_and_trims() {
        let path = temp_path("trim");
        let mut store = Store::load(path);
        assert!(store.add("  ".into(), "".into()).is_err());
        store.add(" k ".into(), " v\n".into()).unwrap();
        assert_eq!(store.items()[0], Item { key: "k".into(), value: "v".into() });
    }
}
