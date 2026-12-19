import { invoke } from "@tauri-apps/api/core";
import { showAlert, showConfirm } from "./Dialog";
import { useState, useEffect, useCallback } from "react";
import { DbEngine, MySQLPackage, PackageSelection, PackagesConfig, dbKeyFor, getDatabaseDisplayName, setActiveDbEngine } from "../types/services";
import { detectPlatform } from "../utils/platform";
import { NgrokAntivirusNotice } from "./NgrokAntivirusNotice";
import { ReinstallDialog } from "./ReinstallDialog";
import { LOGOS } from "../assets/logos";
import { t } from "../i18n";

interface ComponentInfo {
  key: string;
  displayName: string;
  installed: boolean;
  version: string | null;
}

const PLATFORM = detectPlatform();

// Windows can hold both engines side by side; macOS/Linux have one fixed engine.
const DB_ROWS: { key: string; getDisplayName: () => string }[] =
  PLATFORM === "windows"
    ? [
        { key: "mysql", getDisplayName: () => "MySQL" },
        { key: "mariadb", getDisplayName: () => "MariaDB" },
      ]
    : [{ key: dbKeyFor(PLATFORM), getDisplayName: () => getDatabaseDisplayName(PLATFORM) }];

const COMPONENT_ORDER: { key: string; getDisplayName: () => string }[] = [
  { key: "caddy", getDisplayName: () => "Caddy" },
  { key: "php", getDisplayName: () => "PHP" },
  ...DB_ROWS,
  { key: "phpmyadmin", getDisplayName: () => "phpMyAdmin" },
  { key: "postgresql", getDisplayName: () => "PostgreSQL" },
  { key: "adminer", getDisplayName: () => "Adminer" },
  { key: "composer", getDisplayName: () => "Composer" },
  { key: "node", getDisplayName: () => "Node.js" },
  { key: "ngrok", getDisplayName: () => "ngrok" },
];

// Node.js is rendered by its own section (one row per version).
const GROUPS: { title: () => string; keys: string[] }[] = [
  { title: () => t("Web server & PHP"), keys: ["caddy", "php", "composer"] },
  { title: () => "Node.js", keys: ["node"] },
  { title: () => t("Databases"), keys: [...DB_ROWS.map((d) => d.key), "postgresql", "phpmyadmin", "adminer"] },
  { title: () => t("Sharing"), keys: ["ngrok"] },
];

/** Install, reinstall (switch version) or uninstall runtime components. */
export function ComponentsPage({ servicesActive, onChanged }: { servicesActive: boolean; onChanged?: () => void }) {
  const [components, setComponents] = useState<ComponentInfo[]>([]);
  const [componentAction, setComponentAction] = useState<string | null>(null);
  // Last uninstall error (install errors are shown inside ReinstallDialog).
  const [componentError, setComponentError] = useState<string | null>(null);
  const [installTarget, setInstallTarget] = useState<ComponentInfo | null>(null);
  const [engine, setEngine] = useState<DbEngine>(dbKeyFor(PLATFORM));
  // Node.js: several versions side by side; the active one is on the terminal's PATH.
  const [nodeOptions, setNodeOptions] = useState<MySQLPackage[]>([]);
  const [nodeInstalled, setNodeInstalled] = useState<string[]>([]);
  const [nodeActive, setNodeActive] = useState("");
  // Version to preselect when switching to a Node.js version that isn't installed yet.
  const [nodeInstallId, setNodeInstallId] = useState<string | undefined>();
  // Version chosen in the "Install another version" picker.
  const [nodePickRaw, setNodePickRaw] = useState("");

  const loadComponents = useCallback(async () => {
    try {
      const [versions, pkgs, sel, nodes] = await Promise.all([
        invoke<Record<string, string>>("check_existing_components"),
        invoke<PackagesConfig>("get_available_packages_cmd"),
        invoke<PackageSelection>("get_package_selection"),
        invoke<string[]>("get_node_versions"),
      ]);
      setNodeOptions(pkgs.node ?? []);
      setNodeActive(sel.node);
      setNodeInstalled(nodes);
      if (sel.db_engine) setEngine(sel.db_engine);
      setComponents(COMPONENT_ORDER.map(({ key, getDisplayName }) => ({
        key,
        displayName: getDisplayName(),
        installed: !!versions[key],
        version: versions[key] || null,
      })));
    } catch (e) {
      console.error("Failed to load components:", e);
    }
  }, []);

  useEffect(() => {
    loadComponents();
  }, [loadComponents]);

  const [update, setUpdate] = useState<{ busy: boolean; message: string; error: boolean }>({ busy: false, message: "", error: false });
  const checkUpdates = async () => {
    setUpdate({ busy: true, message: "", error: false });
    try {
      await invoke("check_runtime_updates");
      await loadComponents();
      setUpdate({ busy: false, message: t("Runtime list is up to date."), error: false });
    } catch (e) {
      setUpdate({ busy: false, message: String(e), error: true });
    }
  };

  const refreshComponents = async () => {
    await loadComponents();
    onChanged?.();
  };

  // Clear a stale error when a new action starts.
  const clearComponentError = () => setComponentError(null);

  // Windows: switch which engine fills the database slot. The backend stops the
  // running database; each engine keeps its own data folder.
  const handleEngineChange = async (next: DbEngine) => {
    clearComponentError();
    setComponentAction("engine");
    try {
      const sel = await invoke<PackageSelection>("get_package_selection");
      await invoke("update_package_selection", { packageSelection: { ...sel, db_engine: next } });
      setActiveDbEngine(next);
      setEngine(next);
      onChanged?.();
      const target = components.find((c) => c.key === next);
      if (target && !target.installed) setInstallTarget(target);
    } catch (e) {
      setComponentError(t("Failed to switch database engine: {error}", { error: String(e) }));
    } finally {
      setComponentAction(null);
    }
  };

  const major = (v: string) => v.split(".")[0];
  const nodeIsInstalled = (pkg: MySQLPackage) => nodeInstalled.some((v) => major(v) === major(pkg.version));

  // Switching to an installed Node.js is instant; a missing one is downloaded first
  // (the install makes it active).
  const handleNodeSwitch = async (id: string) => {
    clearComponentError();
    const pkg = nodeOptions.find((p) => p.id === id);
    if (pkg && !nodeIsInstalled(pkg) && servicesActive) {
      setComponentError(t("Stop all services to download {name}.", { name: pkg.display_name }));
      return;
    }
    setComponentAction("node-switch");
    try {
      if (await invoke<boolean>("switch_node", { id })) {
        await refreshComponents();
      } else {
        setNodeInstallId(id);
        setInstallTarget(components.find((c) => c.key === "node") ?? null);
      }
    } catch (e) {
      setComponentError(t("Failed to switch Node.js: {error}", { error: String(e) }));
    } finally {
      setComponentAction(null);
    }
  };

  const handleNodeRemove = async (version: string) => {
    clearComponentError();
    if (!(await showConfirm(t("Remove Node.js {version}?", { version }), t("Global npm packages installed with this version are removed too."), t("Remove"), true))) return;
    setComponentAction(`node-remove-${version}`);
    try {
      await invoke("uninstall_node_version", { version });
      await refreshComponents();
    } catch (e) {
      setComponentError(String(e));
    } finally {
      setComponentAction(null);
    }
  };

  const handleUninstall = async (componentKey: string) => {
    clearComponentError();
    if (componentKey === "php" || componentKey === "mysql" || componentKey === "mariadb") {
      const dbName = components.find((c) => c.key === componentKey)?.displayName ?? getDatabaseDisplayName();
      const name = componentKey === "php" ? "PHP" : dbName;
      const msg = componentKey === "php"
        ? t("PHP is required by Caddy for serving PHP files and phpMyAdmin. Uninstall anyway?")
        : t("{name} is required by phpMyAdmin. Uninstall anyway? Its databases are kept.", { name: dbName });
      if (!(await showConfirm(t("Uninstall {name}?", { name }), msg, t("Uninstall"), true))) return;
    }

    // Prevent uninstalling last component
    if (components.filter((c) => c.installed).length <= 1) {
      await showAlert(t("Can't uninstall"), t("At least one component must remain installed."));
      return;
    }

    setComponentAction(`uninstall-${componentKey}`);
    try {
      await invoke("uninstall_component", { component: componentKey });
      await refreshComponents();
    } catch (e) {
      setComponentError(t("Failed to uninstall: {error}", { error: String(e) }));
    } finally {
      setComponentAction(null);
    }
  };

  // Install/reinstall happen in ReinstallDialog (version picker + progress).
  const openInstallDialog = (componentKey: string) => {
    clearComponentError();
    setNodeInstallId(undefined);
    setInstallTarget(components.find((c) => c.key === componentKey) ?? null);
  };

  const nodeRows = [
    ...nodeOptions.map((pkg) => ({
      id: pkg.id,
      label: pkg.display_name,
      installed: nodeInstalled.find((v) => major(v) === major(pkg.version)),
    })),
    ...nodeInstalled
      .filter((v) => !nodeOptions.some((p) => major(p.version) === major(v)))
      .map((v) => ({ id: `node-${major(v)}`, label: `Node.js ${major(v)}`, installed: v as string | undefined })),
  ].map((r) => ({ ...r, active: !!r.installed && `node-${major(r.installed)}` === nodeActive }));

  // Installed first (newest line on top); everything else goes into one picker.
  const installedNodeRows = nodeRows
    .filter((r) => r.installed)
    .sort((x, y) => Number(major(y.installed!)) - Number(major(x.installed!)));
  const availableNodeRows = nodeRows.filter((r) => !r.installed);
  const nodePick = availableNodeRows.some((r) => r.id === nodePickRaw) ? nodePickRaw : availableNodeRows[0]?.id ?? "";

  const busy = !!componentAction || servicesActive;
  const busyTitle = servicesActive ? t("Stop all services first") : undefined;

  const nodeSection = (
      <section key="node" className="card-section" aria-label="Node.js">
      <div className="card-section__head">
        <h3>Node.js</h3>
        <p>{t("Install several versions side by side; the active one is used by Open terminal, VS Code and Terminal & tools.")}</p>
      </div>
      <div className="list-box">
        {installedNodeRows.map((row) => {
          const onlyOne = installedNodeRows.length === 1;
          return (
            <div key={row.id} className="list-row">
              <span className="logo-tile logo-tile--sm"><img src={LOGOS.node} alt="" /></span>
              <div className="list-row__main">
                <span>
                  {row.label}
                  {row.active && <span className="lan-badge">{t("Active")}</span>}
                </span>
                <span className="mono">v{row.installed}</span>
              </div>
              {componentAction === `node-remove-${row.installed}` && (
                <span className="list-row__busy"><span className="btn-spinner" aria-hidden="true" />{t("Working…")}</span>
              )}
              {!row.active && (
                <button type="button" className="btn-secondary btn-xs" disabled={!!componentAction} onClick={() => handleNodeSwitch(row.id)}>
                  {t("Use")}
                </button>
              )}
              <button
                type="button"
                className="btn-secondary btn-xs btn-danger"
                disabled={!!componentAction || (row.active && !onlyOne)}
                title={row.active && !onlyOne ? t("Switch to another version first") : undefined}
                onClick={() => handleNodeRemove(row.installed!)}
              >
                {t("Remove")}
              </button>
            </div>
          );
        })}
        {availableNodeRows.length > 0 && (
          // Every not-installed version in one picker, so a long catalog stays one row.
          <div className="list-row">
            {installedNodeRows.length === 0 && (
              <span className="logo-tile logo-tile--sm"><img src={LOGOS.node} alt="" /></span>
            )}
            <div className="list-row__main">
              <label htmlFor="node-add">
                {installedNodeRows.length ? t("Install another version") : t("Not installed")}
              </label>
              <span className="service-row__note">
                {availableNodeRows.length === 1
                  ? t("1 version available")
                  : t("{count} versions available", { count: availableNodeRows.length })}
              </span>
            </div>
            <select
              id="node-add"
              className="input db-engine-select node-add-select"
              value={nodePick}
              disabled={busy}
              onChange={(e) => setNodePickRaw(e.target.value)}
            >
              {availableNodeRows.map((r) => <option key={r.id} value={r.id}>{r.label}</option>)}
            </select>
            <button
              type="button"
              className="btn-primary btn-xs"
              disabled={busy}
              title={busyTitle}
              onClick={() => handleNodeSwitch(nodePick)}
            >
              {t("Install")}
            </button>
          </div>
        )}
      </div>
    </section>
  );

  return (
    <div className="page">
      <header className="main__header">
        <div>
          <h2>{t("Install & update")}</h2>
          <p>{t("Install, reinstall or remove the software CAMPP runs.")}</p>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          {update.message && (
            <span className={`wiz-small ${update.error ? "list-row__warn" : "service-row__note"}`} role="status">{update.message}</span>
          )}
          <button type="button" className="btn-secondary btn-sm" onClick={checkUpdates} disabled={update.busy} title={t("Get the latest runtime versions")}>
            {update.busy ? t("Checking…") : t("Check for updates")}
          </button>
        </div>
      </header>

      {servicesActive && (
        <div className="warn-box">
          <span>{t("Stop all services to install, reinstall or remove components.")}</span>
        </div>
      )}

      {componentError && (
          <div className="error-box">
            <p className="error-box-text" style={{ whiteSpace: "pre-wrap", wordBreak: "break-word", marginBottom: "0.5rem" }}>
              {componentError}
            </p>
            <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap" }}>
              <button type="button" onClick={clearComponentError} className="btn-secondary btn-xs btn-danger">
                {t("Dismiss")}
              </button>
            </div>
          </div>
      )}

      {GROUPS.map((g) => g.keys[0] === "node" ? nodeSection : (
        <section key={g.keys[0]} className="card-section" aria-label={g.title()}>
          <div className="card-section__head">
            <h3>{g.title()}</h3>
            {g.keys.includes("mysql") && PLATFORM === "windows" && (
              <p>{t("MySQL and MariaDB can both be installed; one is active. Switching stops the database; each keeps its own databases.")}</p>
            )}
          </div>
          <div className="list-box">
            {g.keys.map((key) => {
              const comp = components.find((c) => c.key === key);
              if (!comp) return null;
              const isEngine = PLATFORM === "windows" && (key === "mysql" || key === "mariadb");
              return (
                <ComponentRow
                  key={key}
                  comp={comp}
                  busy={busy}
                  busyTitle={busyTitle}
                  acting={componentAction === `uninstall-${key}`}
                  canUninstall={comp.installed && components.filter((c) => c.installed).length > 1}
                  active={isEngine ? engine === key : undefined}
                  onUse={isEngine ? () => handleEngineChange(key as DbEngine) : undefined}
                  onInstall={() => openInstallDialog(key)}
                  onUninstall={() => handleUninstall(key)}
                />
              );
            })}
          </div>
          {g.keys.includes("ngrok") && PLATFORM === "windows" && <NgrokAntivirusNotice />}
        </section>
      ))}

      {installTarget && (
        <ReinstallDialog
          componentKey={installTarget.key}
          displayName={installTarget.displayName}
          // Switching to a new Node.js version installs it alongside: not a reinstall.
          currentVersion={installTarget.installed && !(installTarget.key === "node" && nodeInstallId) ? installTarget.version : null}
          initialId={installTarget.key === "node" ? nodeInstallId : undefined}
          onClose={(changed) => {
            setInstallTarget(null);
            setNodeInstallId(undefined);
            if (changed) refreshComponents();
          }}
        />
      )}
    </div>
  );
}

/** One component: version, "Active" + "Use" for side-by-side engines, install/reinstall/uninstall. */
function ComponentRow(props: {
  comp: ComponentInfo;
  busy: boolean;
  busyTitle?: string;
  acting: boolean;
  canUninstall: boolean;
  active?: boolean;
  onUse?: () => void;
  onInstall: () => void;
  onUninstall: () => void;
}) {
  const { comp, busy, busyTitle, acting, canUninstall, active, onUse, onInstall, onUninstall } = props;
  return (
    <div className="list-row">
      <span className="logo-tile logo-tile--sm"><img src={LOGOS[comp.key]} alt="" /></span>
      <div className="list-row__main">
        <span>
          {comp.displayName}
          {active && <span className="lan-badge">{t("Active")}</span>}
        </span>
        {comp.installed && comp.version ? (
          <span className="mono">v{comp.version}</span>
        ) : (
          <span className="list-row__warn">{t("Not installed")}</span>
        )}
      </div>
      {acting && (
        <span className="list-row__busy">
          <span className="btn-spinner" aria-hidden="true" />
          {t("Working…")}
        </span>
      )}
      {onUse && active === false && comp.installed && (
        <button type="button" onClick={onUse} disabled={busy} title={busyTitle} className="btn-secondary btn-xs">
          {t("Use")}
        </button>
      )}
      {comp.installed ? (
        <>
          <button type="button" onClick={onInstall} disabled={busy} title={busyTitle} className="btn-secondary btn-xs">
            {t("Reinstall")}
          </button>
          <button
            type="button"
            onClick={onUninstall}
            disabled={busy || !canUninstall}
            className="btn-secondary btn-xs btn-danger"
            title={busyTitle ?? (!canUninstall ? t("At least one component must remain installed") : undefined)}
          >
            {t("Uninstall")}
          </button>
        </>
      ) : (
        <button type="button" onClick={onInstall} disabled={busy} title={busyTitle} className="btn-primary btn-xs">
          {t("Install")}
        </button>
      )}
    </div>
  );
}
