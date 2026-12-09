import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import Sortable from "sortablejs";
import { hydrate, icons } from "./icons";
import "./style.css";

type Item = { key: string; value: string };
type Appearance = { theme: string; backdrop: string; panel_density: number; window_opacity: number; pin_enabled: boolean; pin_seconds: number };
type Applied = { appearance: Appearance; backdropActive: boolean };
type Snapshot = { items: Item[]; error: string | null };

const DEFAULTS: Appearance = { theme: "system", backdrop: "off", panel_density: 80, window_opacity: 65, pin_enabled: false, pin_seconds: 5 };
const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

const win = getCurrentWindow();
const list = $("list");
const editor = $("editor");
const keyEl = $<HTMLInputElement>("key");
const valueEl = $<HTMLTextAreaElement>("value");
const deleteBtn = $<HTMLButtonElement>("delete");
const toggleBtn = $<HTMLButtonElement>("toggle");
const statusEl = $("status");

let items: Item[] = [];
let editing: number | null = null; // 편집 중인 항목 (null이면 새 항목)
let appearance: Appearance = { ...DEFAULTS };
let backdropActive = false;
let statusTimer: number | undefined;
let pinTimer: number | undefined;

// 복사 후 pin_seconds초 동안 창을 맨 위에 고정한다. 다시 복사하면 시간을 새로 센다.
function pinTemporarily() {
  clearTimeout(pinTimer);
  if (!appearance.pin_enabled) return void win.setAlwaysOnTop(false);
  win.setAlwaysOnTop(true);
  pinTimer = window.setTimeout(() => win.setAlwaysOnTop(false), appearance.pin_seconds * 1000);
}

// ---------- 상태 메시지 ----------
function say(text: string, kind: "" | "ok" | "error" = "") {
  clearTimeout(statusTimer);
  statusEl.textContent = text;
  statusEl.className = `status muted ${kind}`;
  statusTimer = window.setTimeout(() => (statusEl.textContent = ""), kind === "error" ? 5000 : 2000);
}

// ---------- 목록 ----------
function span(className: string, text: string) {
  const el = document.createElement("span");
  el.className = className;
  el.textContent = text; // textContent: 사용자 텍스트를 HTML로 해석하지 않는다
  return el;
}

function row(item: Item, index: number) {
  const li = document.createElement("li");
  li.className = "item";

  const handle = span("handle", "");
  handle.innerHTML = icons["dots-six-vertical"];
  handle.title = "끌어서 순서 바꾸기";

  const body = document.createElement("button");
  body.className = "body";
  body.title = item.value;
  body.append(span("t", item.key), span("v", item.value.replace(/\s*\n\s*/g, " ")));
  body.onclick = () => copy(index);

  const menu = document.createElement("button");
  menu.className = "menu";
  menu.innerHTML = icons["dots-three"];
  menu.title = "수정·삭제";
  menu.setAttribute("aria-label", `${item.key} 항목 관리`);
  menu.onclick = () => openEditor(index);

  li.append(handle, body, menu);
  return li;
}

function render() {
  list.replaceChildren(...items.map(row));
  $("empty").hidden = items.length > 0;
}

async function copy(index: number) {
  try {
    await invoke("copy_item", { index });
    say("✓ 복사했습니다", "ok");
    pinTemporarily();
  } catch (e) {
    say(String(e), "error");
  }
}

new Sortable(list, {
  handle: ".handle",
  animation: 150,
  ghostClass: "ghost",
  onEnd: async ({ oldIndex, newIndex }) => {
    if (oldIndex == null || newIndex == null || oldIndex === newIndex) return;
    closeEditor();
    try {
      items = await invoke<Item[]>("reorder", { from: oldIndex, to: newIndex });
    } catch (e) {
      say(String(e), "error");
      items = (await invoke<Snapshot>("get_state")).items;
    }
    render();
  },
});

// ---------- 편집기 ----------
let returnFocus: HTMLElement | null = null;
let confirmDelete = false;

function setConfirm(on: boolean) {
  confirmDelete = on;
  deleteBtn.textContent = on ? "정말 삭제?" : "삭제";
}

function openEditor(index: number | null) {
  returnFocus = document.activeElement as HTMLElement | null;
  setConfirm(false);
  $("sheet-title").textContent = index === null ? "새 항목" : "항목 수정";
  editing = index;
  editor.classList.add("open");
  $("scrim").classList.add("open");
  keyEl.value = index === null ? "" : items[index].key;
  valueEl.value = index === null ? "" : items[index].value;
  deleteBtn.disabled = index === null;
  keyEl.focus();
}

function closeEditor() {
  editing = null;
  editor.classList.remove("open");
  $("scrim").classList.remove("open");
  setConfirm(false);
  // 포커스가 닫힌(visibility:hidden) 시트에 남지 않게 원래 자리로 돌려준다
  if (returnFocus?.isConnected && !returnFocus.hasAttribute("disabled")) returnFocus.focus();
  returnFocus = null;
}

async function save() {
  const key = keyEl.value.trim();
  const value = valueEl.value.trim();
  if (!key && !value) return;
  try {
    if (editing === null) {
      items = await invoke<Item[]>("add_item", { key, value });
      keyEl.value = valueEl.value = ""; // 연속으로 추가할 수 있게 열어 둔다
      keyEl.focus();
    } else {
      items = await invoke<Item[]>("update_item", { index: editing, key, value });
      closeEditor();
    }
    render();
    say("저장했습니다");
  } catch (e) {
    say(String(e), "error");
  }
}

async function remove() {
  if (editing === null) return;
  if (!confirmDelete) return setConfirm(true); // 한 번 더 눌러야 삭제
  try {
    items = await invoke<Item[]>("delete_item", { index: editing });
    closeEditor();
    render();
    say("삭제했습니다");
  } catch (e) {
    say(String(e), "error");
  }
}

toggleBtn.onclick = () => (editor.classList.contains("open") ? closeEditor() : openEditor(null));
$("scrim").onclick = closeEditor;
$("sheet-close").onclick = closeEditor;
deleteBtn.onblur = () => setConfirm(false);
$("save").onclick = save;
deleteBtn.onclick = remove;
// 한글 입력 중 Enter(조합 확정)는 무시한다.
keyEl.onkeydown = (e) => {
  if (e.key === "Enter" && !e.isComposing) {
    e.preventDefault();
    valueEl.focus();
  }
};
valueEl.onkeydown = (e) => {
  if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
    e.preventDefault();
    save();
  }
};

// ---------- 외관 ----------
const dark = matchMedia("(prefers-color-scheme: dark)");

function paint() {
  const isDark = appearance.theme === "dark" || (appearance.theme === "system" && dark.matches);
  const root = document.documentElement;
  root.dataset.theme = isDark ? "dark" : "light";
  // 배경 효과가 없으면 투명도를 무시하고 불투명하게 그린다 (뒤가 그대로 비치는 것 방지).
  root.style.setProperty("--win-alpha", String(backdropActive ? appearance.window_opacity / 100 : 1));
  root.style.setProperty("--panel", String(appearance.panel_density / 100));
}
dark.addEventListener("change", paint);

// ---------- 설정 화면 ----------
const radios = (name: string) => [...document.querySelectorAll<HTMLInputElement>(`input[name=${name}]`)];
const opacity = $<HTMLInputElement>("opacity");
const density = $<HTMLInputElement>("density");
const pinOn = $<HTMLInputElement>("pin-on");
const pinSec = $<HTMLInputElement>("pin-sec");

function readSettings(): Appearance {
  const pick = (name: string) => radios(name).find((r) => r.checked)?.value ?? "";
  return {
    theme: pick("theme"),
    backdrop: pick("backdrop"),
    panel_density: Number(density.value),
    window_opacity: Number(opacity.value),
    pin_enabled: pinOn.checked,
    pin_seconds: Number(pinSec.value),
  };
}

function syncSliders() {
  $("out-opacity").textContent = `${opacity.value}%`;
  $("out-density").textContent = `${density.value}%`;
  $("out-pin").textContent = `${pinSec.value}초`;
  pinSec.disabled = !pinOn.checked;
  const off = readSettings().backdrop === "off";
  opacity.disabled = off;
  $("hint").textContent = off ? "배경 효과를 켜면 창 투명도를 조절할 수 있습니다." : "";
}

function loadSettings(v: Appearance) {
  radios("theme").forEach((r) => (r.checked = r.value === v.theme));
  radios("backdrop").forEach((r) => (r.checked = r.value === v.backdrop));
  opacity.value = String(v.window_opacity);
  density.value = String(v.panel_density);
  pinOn.checked = v.pin_enabled;
  pinSec.value = String(v.pin_seconds);
  syncSliders();
}

[opacity, density, pinOn, pinSec, ...radios("backdrop")].forEach((el) => el.addEventListener("input", syncSliders));

function showPage(name: "main" | "settings") {
  $("page-main").hidden = name !== "main";
  $("page-settings").hidden = name !== "settings";
  if (name === "settings") loadSettings(appearance);
}

$("btn-settings").onclick = () => showPage($("page-settings").hidden ? "settings" : "main");
$("cancel").onclick = () => showPage("main");
$("reset").onclick = () => loadSettings(DEFAULTS);
$("open-folder").onclick = () =>
  invoke("open_app_folder").catch((e) => ($("hint").textContent = String(e)));

$("apply").onclick = async () => {
  const wanted = readSettings();
  try {
    const res = await invoke<Applied>("set_appearance", { values: wanted });
    appearance = res.appearance;
    if (!appearance.pin_enabled) pinTemporarily();
    backdropActive = res.backdropActive;
    paint();
    showPage("main");
    if (wanted.backdrop !== "off" && !res.backdropActive) {
      say("이 시스템에서는 배경 효과를 쓸 수 없어 불투명하게 표시합니다.", "error");
    } else {
      say("설정을 저장했습니다");
    }
  } catch (e) {
    $("hint").textContent = String(e);
  }
};

window.addEventListener("keydown", (e) => {
  if (e.key !== "Escape") return;
  if (!$("page-settings").hidden) showPage("main");
  else if (editor.classList.contains("open")) closeEditor();
});

// ---------- 창 제어 ----------
async function syncMaximize() {
  const max = await win.isMaximized();
  const btn = $("btn-max");
  btn.querySelector("i")!.innerHTML = icons[max ? "browsers" : "square"];
  const label = max ? "창 복원" : "최대화";
  btn.title = label;
  btn.setAttribute("aria-label", label);
}
$("btn-min").onclick = () => win.minimize();
$("btn-max").onclick = () => win.toggleMaximize();
$("btn-close").onclick = () => win.close();
win.onResized(syncMaximize);

// ---------- 시작 ----------
async function boot() {
  hydrate();
  const [snap, a] = await Promise.all([
    invoke<Snapshot>("get_state"),
    invoke<Appearance>("get_appearance"),
  ]);
  items = snap.items;
  appearance = a;
  backdropActive = a.backdrop !== "off"; // 첫 화면은 성공한다고 가정하고 그린다
  if (snap.error) {
    const banner = $("banner");
    banner.textContent = snap.error;
    banner.hidden = false;
    toggleBtn.disabled = true;
  }
  paint();
  render();
  // 첫 화면이 그려진 뒤 창을 보여준다.
  requestAnimationFrame(() =>
    requestAnimationFrame(async () => {
      const applied = await invoke<Applied>("ready");
      backdropActive = applied.backdropActive;
      paint();
    }),
  );
}
boot();
