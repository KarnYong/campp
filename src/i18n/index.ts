/**
 * UI language (English + Thai for now). Strings are keyed by their English text:
 * `t("Start all")` shows the Thai entry when Thai is on and one exists, else the English.
 * Thai entries live in i18n/th/<Component>.json (one file per component, merged here).
 * Switching language reloads the window, so t() can be a plain function.
 */
export type UiLang = "en" | "th";

export const UI_LANGS: { code: UiLang; label: string; name: string }[] = [
  { code: "en", label: "EN", name: "English" },
  { code: "th", label: "ไทย", name: "ภาษาไทย" },
];

const KEY = "campp.uiLang";
const files = import.meta.glob<Record<string, string>>("./th/*.json", { eager: true, import: "default" });
const TH: Record<string, string> = Object.assign({}, ...Object.values(files));

function initial(): UiLang {
  const saved = typeof localStorage !== "undefined" ? localStorage.getItem(KEY) : null;
  if (saved === "en" || saved === "th") return saved;
  return typeof navigator !== "undefined" && navigator.language?.toLowerCase().startsWith("th") ? "th" : "en";
}

let lang: UiLang = initial();
if (typeof document !== "undefined") document.documentElement.lang = lang;

/** Tell the backend, so the tray menu uses the same language. Call once at startup. */
export function syncUiLangToBackend(invoke: (cmd: string, args: Record<string, unknown>) => Promise<unknown>) {
  invoke("set_ui_language", { lang }).catch(() => {});
}

export const uiLang = () => lang;

let switching = false;
/** True while the window reloads for a language switch (services must keep running). */
export const isSwitchingLang = () => switching;

export function setUiLang(next: UiLang) {
  localStorage.setItem(KEY, next);
  switching = true;
  location.reload();
}

/** Translate `en`; `{name}` placeholders are filled from `vars`. */
export function t(en: string, vars?: Record<string, string | number>): string {
  const s = (lang === "th" && TH[en]) || en;
  return vars ? s.replace(/\{(\w+)\}/g, (m, k: string) => (k in vars ? String(vars[k]) : m)) : s;
}

/** Test hook: switch without reloading. */
export function _setLangForTest(next: UiLang) {
  lang = next;
}
