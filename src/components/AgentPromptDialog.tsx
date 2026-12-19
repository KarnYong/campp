import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AppSettings, SitesResponse } from "../types/services";
import { getDatabaseDisplayName } from "../types/services";
import { detectPlatform } from "../utils/platform";
import { t as tr } from "../i18n";
import { AgentEnv, DbChoice, PromptList, PromptText, PromptTemplate, buildAgentPrompt, dbChoices, defaultLanguage, LANGUAGES } from "../lib/agentPrompt";

const OS_NAME: Record<string, string> = { windows: "Windows", darwin: "macOS", linux: "Linux" };

/** Editable starter prompt for an AI coding agent, filled with CAMPP's real setup.
 *  Templates come from the signed prompt list; "Reload list" fetches the latest. */
export function AgentPromptDialog({ onClose }: { onClose: () => void }) {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const [env, setEnv] = useState<AgentEnv | null>(null);
  const [templates, setTemplates] = useState<PromptTemplate[]>([]);
  const [langList, setLangList] = useState<PromptText>({});
  const [templateId, setTemplateId] = useState("");
  const [db, setDb] = useState<DbChoice>("mysql");
  const [lang, setLang] = useState(() => localStorage.getItem("campp.agentPromptLang") ?? defaultLanguage());
  const [name, setName] = useState("my-app");
  const [prompt, setPrompt] = useState("");
  const [copied, setCopied] = useState<"idle" | "copied" | "failed">("idle");
  const [reload, setReload] = useState<{ busy: boolean; message: string; error: boolean }>({ busy: false, message: "", error: false });

  const applyList = (list: PromptList) => {
    setTemplates(list.prompts);
    setLangList({ languages: list.languages, language_line: list.language_line, frame: list.frame });
    // Keep the current choice if the new list still has it.
    setTemplateId((id) => (list.prompts.some((p) => p.id === id) ? id : list.prompts[0]?.id ?? ""));
  };

  useEffect(() => {
    dialogRef.current?.showModal();
    Promise.all([
      invoke<AppSettings>("get_settings"),
      invoke<Record<string, string>>("check_existing_components"),
      invoke<PromptList>("get_agent_prompts"),
      invoke<SitesResponse>("list_sites"),
    ]).then(([s, v, list, sites]) => {
      const platform = detectPlatform();
      setEnv({
        os: OS_NAME[platform] ?? platform,
        projectsDir: sites.projects_dir,
        webPort: sites.web_port,
        dbName: getDatabaseDisplayName(platform),
        dbPort: s.mysql_port,
        phpPort: s.php_port,
        pgPort: s.postgres_port,
        php: v.php,
        composer: v.composer,
        node: v.node,
        postgresql: v.postgresql,
        mysqlPassword: s.mysql_root_password ?? "",
        pgPassword: s.postgres_root_password ?? "",
      });
      applyList(list);
    }).catch((e) => setReload({ busy: false, message: tr("Failed to load: {error}", { error: String(e) }), error: true }));
  }, []);

  const template = templates.find((t) => t.id === templateId);
  const dbs = template && env ? dbChoices(template, env) : [];

  // Picking a template, database or name regenerates the prompt; edits after that are kept.
  useEffect(() => {
    if (env && template) setPrompt(buildAgentPrompt(template, name, env, db, lang, langList));
    setCopied("idle");
  }, [env, template, name, db, lang, langList]);
  const languages = langList.languages ?? LANGUAGES;

  // Category -> its templates, in list order. Two linked pickers keep each list short.
  const groups = useMemo(() => {
    const m = new Map<string, PromptTemplate[]>();
    for (const t of templates) m.set(t.group ?? "Other", [...(m.get(t.group ?? "Other") ?? []), t]);
    return m;
  }, [templates]);
  const group = template?.group ?? "Other";
  const pickGroup = (g: string) => setTemplateId(groups.get(g)?.[0]?.id ?? "");

  const reloadList = async () => {
    setReload({ busy: true, message: "", error: false });
    try {
      const list = await invoke<PromptList>("reload_agent_prompts");
      applyList(list);
      setReload({ busy: false, message: tr("Up to date: {count} templates.", { count: list.prompts.length }), error: false });
    } catch (e) {
      setReload({ busy: false, message: String(e), error: true });
    }
  };

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(prompt);
      setCopied("copied");
    } catch {
      setCopied("failed");
    }
  };

  const close = () => {
    dialogRef.current?.close();
    onClose();
  };

  const ready = !!env && !!template;
  return (
    <dialog
      ref={dialogRef}
      className="modal modal--wide"
      aria-labelledby="agent-prompt-title"
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
    >
      <header className="modal__head">
        <div>
          <h3 id="agent-prompt-title">{tr("Prompt for an AI agent")}</h3>
          <p>{tr("Edit it, copy it, then paste it into Claude Code (or another agent) in Open terminal.")}</p>
        </div>
        <button type="button" className="modal__close" onClick={close} aria-label={tr("Close")} title={tr("Close")}>
          ×
        </button>
      </header>

      <div className="modal__body">
        <div className="agent-prompt__row">
          <div className="field">
            <label htmlFor="agent-group">{tr("Category")}</label>
            <select id="agent-group" className="input" value={group} disabled={!templates.length} onChange={(e) => pickGroup(e.target.value)}>
              {[...groups.keys()].map((g) => (
                <option key={g} value={g}>{g === "Other" ? tr("Other") : g} ({groups.get(g)!.length})</option>
              ))}
            </select>
          </div>
          <div className="field">
            <label htmlFor="agent-template">{tr("Project")}</label>
            <select id="agent-template" className="input" value={templateId} disabled={!templates.length} onChange={(e) => setTemplateId(e.target.value)}>
              {(groups.get(group) ?? []).map((t) => (
                <option key={t.id} value={t.id}>{t.label}</option>
              ))}
            </select>
          </div>
          <div className="field">
            <label htmlFor="agent-name">{tr("Folder name")}</label>
            <input id="agent-name" className="input" value={name} onChange={(e) => setName(e.target.value)} spellCheck={false} />
          </div>
          {dbs.length > 0 && env ? (
            <div className="field">
              <label htmlFor="agent-db">{tr("Database")}</label>
              <select
                id="agent-db"
                className="input"
                value={dbs.includes(db) ? db : dbs[0]}
                disabled={dbs.length < 2}
                onChange={(e) => setDb(e.target.value as DbChoice)}
              >
                {dbs.map((d) => (
                  <option key={d} value={d}>{d === "postgresql" ? "PostgreSQL" : env.dbName}</option>
                ))}
              </select>
              {dbs.length < 2 && (
                <span className="wiz-muted wiz-small">
                  {template?.databases?.length === 1 ? tr("Only option for this project.") : tr("Install {name} to choose it.", { name: "PostgreSQL" })}
                </span>
              )}
            </div>
          ) : (
            <div className="field">
              <label htmlFor="agent-db">{tr("Database")}</label>
              <select id="agent-db" className="input" disabled><option>{tr("None needed")}</option></select>
            </div>
          )}
          <div className="field">
            <label htmlFor="agent-lang">{tr("Prompt language")}</label>
            <select
              id="agent-lang"
              className="input"
              value={languages.some((l) => l.code === lang) ? lang : "en"}
              onChange={(e) => {
                setLang(e.target.value);
                localStorage.setItem("campp.agentPromptLang", e.target.value);
              }}
            >
              {languages.map((l) => (
                <option key={l.code} value={l.code}>{l.name}</option>
              ))}
            </select>
          </div>
          <div className="field agent-prompt__reload">
            <label aria-hidden="true">&nbsp;</label>
            <button type="button" className="btn-secondary btn-sm" onClick={reloadList} disabled={reload.busy} title={tr("Get the latest templates")}>
              {reload.busy ? tr("Checking…") : tr("Reload list")}
            </button>
            {reload.message && (
              <span className={`wiz-small ${reload.error ? "list-row__warn" : "service-row__note"}`} role="status" title={reload.message}>{reload.message}</span>
            )}
          </div>
        </div>
        <div className="field agent-prompt__field">
          <label htmlFor="agent-prompt">{tr("Prompt")}</label>
          <textarea
            id="agent-prompt"
            className="input mono agent-prompt__text"
            value={ready ? prompt : tr("Loading…")}
            disabled={!ready}
            onChange={(e) => setPrompt(e.target.value)}
          />
        </div>
        {copied === "failed" && (
          <div className="error-box"><p className="error-box-text">{tr("Couldn't use the clipboard. Select the prompt and copy it.")}</p></div>
        )}
      </div>

      <footer className="modal__foot">
        <span className="wiz-muted wiz-small agent-prompt__hint">
          {tr("Replace {placeholder}. Includes your local DB password; remove it if you'd rather not share it.", { placeholder: "<describe what the app should do>" })}
        </span>
        {copied === "copied" && <span className="service-row__note" role="status">{tr("Copied")}</span>}
        <button type="button" className="btn-secondary btn-sm" onClick={close}>{tr("Close")}</button>
        <button type="button" className="btn-primary btn-sm" onClick={copy} disabled={!ready}>{tr("Copy prompt")}</button>
      </footer>
    </dialog>
  );
}
