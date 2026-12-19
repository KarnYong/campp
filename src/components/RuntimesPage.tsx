import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { detectPlatform } from "../utils/platform";
import { t } from "../i18n";
import { Icon } from "./icons";
import { showAlert } from "./Dialog";
import { openInVsCode } from "../utils/vscode";

export type Shell = "powershell" | "cmd" | "posix";
const SHELLS: { id: Shell; label: string }[] = [
  { id: "powershell", label: "PowerShell" },
  { id: "cmd", label: "cmd" },
  { id: "posix", label: "bash / zsh" },
];
const SHELL_KEY = "campp.shell";

interface NodeRuntime { version: string; dir: string; active: boolean }
interface CliPaths { bin: string | null; node: NodeRuntime[] }

/** One command that puts `dirs` first on PATH in the current terminal session only. */
export function pathCommand(shell: Shell, dirs: string[]): string {
  if (shell === "powershell") {
    const q = (s: string) => `'${s.replace(/'/g, "''")}'`;
    return `$env:Path = ${q(dirs.join(";") + ";")} + $env:Path`;
  }
  if (shell === "cmd") return `set "PATH=${dirs.join(";")};%PATH%"`;
  const q = (s: string) => `'${s.replace(/'/g, `'\\''`)}'`;
  return `export PATH=${dirs.map(q).join(":")}:"$PATH"`;
}

function initialShell(): Shell {
  const saved = localStorage.getItem(SHELL_KEY) as Shell | null;
  if (saved && SHELLS.some((s) => s.id === saved)) return saved;
  return detectPlatform() === "windows" ? "powershell" : "posix";
}

/** Runtimes page: installed command-line runtimes, each with a "copy PATH command"
 *  for the user's own terminal, plus switching the active Node.js. */
export function RuntimesPage({ php, composer }: { php?: string; composer?: string }) {
  const [paths, setPaths] = useState<CliPaths | null>(null);
  const [shell, setShell] = useState<Shell>(initialShell);
  const [copied, setCopied] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    invoke<CliPaths>("get_cli_paths").then(setPaths).catch((e) => setError(String(e)));
  }, []);
  useEffect(load, [load]);

  const copy = async (key: string, dirs: string[]) => {
    try {
      await navigator.clipboard.writeText(pathCommand(shell, dirs));
      setCopied(key);
      setTimeout(() => setCopied((c) => (c === key ? null : c)), 1500);
    } catch {
      setError(t("Couldn't use the clipboard."));
    }
  };

  const makeActive = async (version: string) => {
    try {
      await invoke<boolean>("switch_node", { id: `node-${version.split(".")[0]}` });
      load();
    } catch (e) {
      setError(String(e));
    }
  };

  const empty = !!paths && !paths.bin && paths.node.length === 0;
  const active = paths?.node.find((n) => n.active);
  const allDirs = [paths?.bin, active?.dir].filter((d): d is string => !!d);

  const copyButton = (key: string, dirs: string[]) => (
    <button
      type="button"
      className="btn-secondary btn-xs"
      onClick={() => copy(key, dirs)}
      title={pathCommand(shell, dirs)}
    >
      {copied === key ? t("Copied") : t("Copy")}
    </button>
  );

  return (
    <div className="page">
      <header className="main__header">
        <div>
          <h2>{t("Terminal & tools")}</h2>
          <p>{t("Copy a command, paste it into any terminal (VS Code, Windows Terminal…) to use that runtime there.")}</p>
        </div>
        <div className="main__actions">
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => invoke<string>("open_terminal").catch((e) => showAlert(t("Can't open terminal"), String(e)))}
            disabled={!php}
            title={php ? t("Terminal with CAMPP's php, composer and node on PATH") : t("Install PHP first")}
          >
            <Icon name="terminal" size={15} />
            {t("Open terminal")}
          </button>
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => openInVsCode("")}
            title={t("Open all projects in VS Code with CAMPP's php, composer and node in its terminal")}
          >
            <Icon name="code" size={15} />
            {t("Open in VS Code")}
          </button>
          <select
            className="input"
            style={{ width: "auto" }}
            aria-label={t("Shell")}
            title={t("Shell")}
            value={shell}
            onChange={(e) => {
              const next = e.target.value as Shell;
              setShell(next);
              localStorage.setItem(SHELL_KEY, next);
            }}
          >
            {SHELLS.map((s) => <option key={s.id} value={s.id}>{s.label}</option>)}
          </select>
        </div>
      </header>
      {empty && (
        <div className="warn-box">
          <span>{t("No command-line runtimes yet. Install PHP or Node.js in Install & update.")}</span>
        </div>
      )}
      {paths && !empty && (
      <div className="list-box">
        {allDirs.length > 1 && (
          <div className="list-row">
            <div className="list-row__main">
              <span>{t("All CAMPP tools")}</span>
              <span className="service-row__note">{t("php, composer and the active Node.js")}</span>
            </div>
            {copyButton("all", allDirs)}
          </div>
        )}
        {paths.bin && (
          <div className="list-row">
            <div className="list-row__main">
              <span>PHP {php ?? ""}{composer ? ` · Composer ${composer}` : ""}</span>
              <span className="mono">{paths.bin}</span>
            </div>
            {copyButton("php", [paths.bin])}
          </div>
        )}
        {paths.node.map((n) => (
          <div key={n.dir} className="list-row">
            <div className="list-row__main">
              <span>
                Node.js {n.version}
                {n.active && <span className="lan-badge">{t("active")}</span>}
              </span>
              <span className="mono">{n.dir}</span>
            </div>
            {!n.active && (
              <button
                type="button"
                className="btn-secondary btn-xs"
                onClick={() => makeActive(n.version)}
                title={t("Use this version in Open terminal and VS Code")}
              >
                {t("Make active")}
              </button>
            )}
            {copyButton(`node-${n.version}`, [n.dir])}
          </div>
        ))}
      </div>
      )}
      {error && <p className="list-row__warn wiz-small">{error}</p>}
    </div>
  );
}
