# Copy & Paste

자주 쓰는 텍스트를 저장해 두고, 항목을 클릭하면 바로 클립보드에 복사하는 Windows 앱입니다. (Tauri 2 + TypeScript)

## 기존 파이썬 버전에서 옮기기

기존 `data.json`을 **exe와 같은 폴더**에 복사하면 그대로 쓸 수 있습니다. 형식은 같습니다.

```json
{ "font_size": 15, "list": [{ "key": "이름", "value": "복사할 내용" }] }
```

- 모르는 필드는 저장할 때 보존합니다.
- 파일이 깨졌으면 건드리지 않고, 화면에 안내를 띄운 뒤 변경을 막습니다. (빈 값으로 덮어쓰지 않습니다.)
- 외관 설정은 기존과 같은 `%APPDATA%/CopyAndPaste/appearance.json`을 읽습니다.

## 개발

필요한 것: Rust, Node.js, WebView2(Windows 11 기본 포함), VS Build Tools.

```
npm install
npm run tauri dev                      # 개발 실행
npm run tauri build -- --no-bundle     # src-tauri/target/release/copy-and-paste.exe
cd src-tauri && cargo test             # 데이터 계층 테스트
```

개발 중에는 `COPYANDPASTE_DATA=<경로>`로 다른 `data.json`을 쓸 수 있습니다. (기본값은 exe 옆 `data.json`이고, 개발 실행의 exe는 `src-tauri/target/debug`에 생깁니다.)

## 기능

- 클릭 한 번으로 복사, `⋯`로 수정·삭제, 왼쪽 핸들을 끌어 순서 변경
- 설정 화면에서 테마, 배경 효과(아크릴/마이카), 창 투명도, 패널 농도, 프로그램 폴더 열기
- 아이콘은 Phosphor Icons(MIT)를 빌드 때 포함합니다. 바꾸려면 [src/icons.ts](src/icons.ts)의 import를 수정하세요.
