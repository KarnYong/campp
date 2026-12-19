import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import type { SiteInfo, SitesResponse } from "../types/services";
import { AgentPromptDialog } from "./AgentPromptDialog";
import { openInVsCode } from "../utils/vscode";
import { Icon } from "./icons";
import { t } from "../i18n";

/** Why a folder has no address (contracts/list-sites.md). */
function reason(site: SiteInfo, port: number): string {
  switch (site.status) {
    case "invalid_name":
      return t("Rename using letters, digits and hyphens to get an address. Still works at {url}", { url: `http://localhost:${port}/${site.name}/` });
    case "uppercase":
      return t("Rename to lowercase (Linux folder names are case-sensitive).");
    case "conflict":
      return t("Two folders differ only in capitals; rename one.");
    default:
      return "";
  }
}

/** Every project folder with its http://<name>.localhost:<port> address (spec 005 US2).
 *  Re-reads the folder when shown and whenever the window gets focus, so folders added
 *  in Explorer/Finder appear without a refresh button. */
export function SitesPage({ webRunning }: { webRunning: boolean }) {
  const [data, setData] = useState<SitesResponse | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [promptOpen, setPromptOpen] = useState(false);

  const load = useCallback(async () => {
    try {
      setData(await invoke<SitesResponse>("list_sites"));
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, [load]);

  const openFolder = () => {
    if (data) revealItemInDir(data.projects_dir).catch(console.error);
  };
  const port = data?.web_port ?? 8080;


  return (
    <div className="page">
      <header className="main__header">
        <div>
          <h2>{t("Sites")}</h2>
          <p>{t("Each project folder has its own address.")}</p>
        </div>
        <div className="main__actions">
          <button type="button" className="btn-primary btn-sm" onClick={() => setPromptOpen(true)}>
            <Icon name="sparkles" size={14} />
            {t("Generate AI prompt")}
          </button>
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => openInVsCode("")}
            title={t("Open all projects in VS Code with CAMPP's php, composer and node in its terminal")}
          >
            <Icon name="code" size={14} />
            {t("Open in VS Code")}
          </button>
          <button type="button" className="btn-secondary btn-sm" onClick={openFolder} disabled={!data}>
            {t("Open projects folder")}
          </button>
        </div>
      </header>

      {!webRunning && (
        <div className="warn-box">
          <span>{t("Start the web server to open sites.")}</span>
        </div>
      )}
      {error && (
        <div className="error-box">
          <p className="error-box-text">{error}</p>
        </div>
      )}

      <section className="card-section" aria-labelledby="s-sites">
        <div className="card-section__head">
          <h3 id="s-sites">{t("Projects")}</h3>
          <p>
            {t("Addresses work in Chrome, Edge and Firefox. If one doesn't open, use")}{" "}
            <span className="mono">http://localhost:{port}/&lt;{t("folder")}&gt;/</span>
          </p>
        </div>
        {data && data.sites.length === 0 ? (
          <div className="list-box">
            <div className="list-row">
              <div className="list-row__main">
                <span>{t("Put each project in its own folder in the projects folder.")}</span>
                <span className="mono">{data.projects_dir}</span>
              </div>
              <button type="button" className="btn-secondary btn-xs" onClick={openFolder}>
                {t("Open projects folder")}
              </button>
            </div>
          </div>
        ) : (
          <div className="list-box">
            {data?.sites.map((site) => (
              <div key={site.name} className="list-row">
                <div className="list-row__main">
                  <span>
                    {site.name}
                    {site.kind === "framework" && <span className="lan-badge">Laravel/Symfony</span>}
                  </span>
                  {site.url ? (
                    <span className="mono">{site.url}</span>
                  ) : (
                    <span className="service-row__note">{reason(site, port)}</span>
                  )}
                </div>
                <button
                  type="button"
                  className="btn-secondary btn-xs"
                  aria-label={t("Open {name} in VS Code", { name: site.name })}
                  title={t("Open in VS Code with CAMPP's php, composer and node in its terminal")}
                  onClick={() => openInVsCode(site.name)}
                >
                  <Icon name="code" size={13} />
                  {t("Open in VS Code")}
                </button>
                {site.url && (
                  <button
                    type="button"
                    className="btn-secondary btn-xs"
                    aria-label={t("Open {name}", { name: site.name })}
                    onClick={() => openUrl(site.url!).catch(console.error)}
                    disabled={!webRunning}
                    title={webRunning ? site.url : t("Start the web server first")}
                  >
                    {t("Open")}
                  </button>
                )}
              </div>
            ))}
          </div>
        )}
      </section>

      {promptOpen && <AgentPromptDialog onClose={() => setPromptOpen(false)} />}
    </div>
  );
}
