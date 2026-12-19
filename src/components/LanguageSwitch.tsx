import { UI_LANGS, setUiLang, t, uiLang } from "../i18n";

/** Sidebar language switch (English / Thai). Reloads the window; never touches services. */
export function LanguageSwitch() {
  const current = uiLang();
  return (
    <div className="seg seg--block" role="group" aria-label={t("Language")}>
      {UI_LANGS.map((l) => (
        <button
          key={l.code}
          type="button"
          aria-pressed={current === l.code}
          title={l.name}
          onClick={() => current !== l.code && setUiLang(l.code)}
        >
          {l.label}
        </button>
      ))}
    </div>
  );
}
