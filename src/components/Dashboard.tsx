import { invoke } from "@tauri-apps/api/core";
import { showAlert } from "./Dialog";
import { RuntimesPage } from "./RuntimesPage";
import { FOOTER_ICONS, navGroups, type View } from "./nav";
import { LOGOS } from "../assets/logos";
import { PasswordInput } from "./PasswordInput";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import { useState, useEffect, useCallback } from "react";
import { ServiceMap, ServiceType, ServiceState } from "../types/services";
import { ServiceCard } from "./ServiceCard";
import { StatusBar } from "./StatusBar";
import { SettingsPanel } from "./SettingsPanel";
import { DebugPage } from "./DebugPage";
import { BackupPage } from "./BackupPage";
import { SitesPage } from "./SitesPage";
import { AgentPromptDialog } from "./AgentPromptDialog";
import { ComponentsPage } from "./ComponentsPage";
import { ThemeSwitch } from "./ThemeSwitch";
import { LanguageSwitch } from "./LanguageSwitch";
import { Icon } from "./icons";
import { detectPlatform } from "../utils/platform";
import { t, uiLang } from "../i18n";
import logoUrl from "../assets/melivecode-logo.png";
import phpMyAdminLogo from "../assets/logos/phpmyadmin.svg";
import adminerLogo from "../assets/logos/adminer.svg";

export function Dashboard() {
  const [services, setServices] = useState<Partial<ServiceMap>>({});
  // Which action is in flight per service. start_service/stop_service block
  // until the backend finishes (holding the process lock, so the poll can't
  // observe the transient Starting/Stopping state) — track it here so the card
  // can show a spinner immediately on click.
  const [busy, setBusy] = useState<Partial<Record<ServiceType, "start" | "stop" | "restart">>>({});
  const [view, setView] = useState<View>("services");
  const [promptOpen, setPromptOpen] = useState(false);
  const [projectRoot, setProjectRoot] = useState<string>("");
  const [installDir, setInstallDir] = useState<string>("");
  const [installedVersions, setInstalledVersions] = useState<Record<string, string>>({});
  const [listenAllInterfaces, setListenAllInterfaces] = useState(false);
  const [ngrokUrl, setNgrokUrl] = useState<string | null>(null);
  const [showNgrokTokenModal, setShowNgrokTokenModal] = useState(false);
  const [ngrokTokenInput, setNgrokTokenInput] = useState("");
  const [ngrokTokenSaving, setNgrokTokenSaving] = useState(false);

  const currentPlatform = detectPlatform();

  // Get Caddy port from services
  const caddyPort = services[ServiceType.Caddy]?.port || 8080;
  const webServerUrl = `http://${listenAllInterfaces ? "localhost" : "127.0.0.1"}:${caddyPort}`;
  const phpMyAdminUrl = `${webServerUrl}/phpmyadmin`;
  const adminerUrl = `${webServerUrl}/adminer/`;

  // Check if Caddy is running
  const isCaddyRunning = services[ServiceType.Caddy]?.state === ServiceState.Running;

  // Settings (ports, passwords, project root) can't be changed safely while any
  // service is up or transitioning — gate the Settings button until all stopped.
  const anyServiceActive = Object.values(services).some(
    (s) =>
      s?.state === ServiceState.Running ||
      s?.state === ServiceState.Starting ||
      s?.state === ServiceState.Stopping
  );

  const refreshStatuses = useCallback(async () => {
    let currentStatuses: Partial<ServiceMap> = {};
    try {
      const statuses = await invoke<ServiceMap>("get_all_statuses");
      setServices(statuses);
      currentStatuses = statuses;
    } catch (error) {
      console.error("Failed to get service statuses:", error);
    }
    try {
      const s = await invoke<{ listen_all_interfaces?: boolean }>("get_settings");
      setListenAllInterfaces(s.listen_all_interfaces || false);
    } catch (_) {}
    // Poll ngrok public URL if running
    try {
      const ngrokRunning = currentStatuses[ServiceType.Ngrok]?.state === "running";
      if (ngrokRunning) {
        const url = await invoke<string | null>("get_ngrok_public_url");
        setNgrokUrl(url);
      } else {
        setNgrokUrl(null);
      }
    } catch (_) { setNgrokUrl(null); }
  }, []);

  const loadInstalledVersions = useCallback(async () => {
    try {
      const versions = await invoke<Record<string, string>>("get_installed_versions");
      setInstalledVersions(versions);
    } catch (error) {
      console.error("Failed to load installed versions:", error);
    }
  }, []);

  useEffect(() => {
    refreshStatuses();
    const interval = setInterval(refreshStatuses, 2000);
    return () => clearInterval(interval);
  }, [refreshStatuses]);

  useEffect(() => {
    const loadProjectRoot = async () => {
      try {
        const settings = await invoke<{ project_root: string }>("get_settings");
        setProjectRoot(settings.project_root);
      } catch (error) {
        console.error("Failed to load project root:", error);
      }
    };
    loadProjectRoot();

    // Load install directory (on Windows, this is where the exe is located)
    const loadInstallDir = async () => {
      try {
        const dir = await invoke<string>("get_install_dir");
        console.log("get_install_dir returned:", dir);
        setInstallDir(dir);
      } catch (error) {
        console.error("Failed to load install directory:", error);
      }
    };
    loadInstallDir();

    loadInstalledVersions();
  }, [loadInstalledVersions]);

  const clearBusy = (serviceType: ServiceType) =>
    setBusy((b) => {
      const next = { ...b };
      delete next[serviceType];
      return next;
    });

  const startService = async (serviceType: ServiceType) => {
    setBusy((b) => ({ ...b, [serviceType]: "start" }));
    try {
      await invoke("start_service", { service: serviceType });
      await refreshStatuses();
    } catch (error) {
      const errMsg = String(error);
      if (serviceType === ServiceType.Ngrok && errMsg.includes("authtoken")) {
        setNgrokTokenInput("");
        setShowNgrokTokenModal(true);
      } else {
        void showAlert(t("Failed to start {service}", { service: serviceType }), String(error));
      }
      await refreshStatuses();
    } finally {
      clearBusy(serviceType);
    }
  };

  // "Use port N" on a card whose port Windows reserved: save just that port, then start.
  const usePort = async (serviceType: ServiceType, port: number) => {
    const key = ({
      [ServiceType.Caddy]: "web_port",
      [ServiceType.PhpFpm]: "php_port",
      [ServiceType.MySQL]: "mysql_port",
      [ServiceType.PostgreSQL]: "postgres_port",
    } as Partial<Record<ServiceType, string>>)[serviceType];
    if (!key) return;
    try {
      const settings = await invoke<Record<string, unknown>>("get_settings");
      await invoke("save_settings", { settings: { ...settings, [key]: port } });
    } catch (error) {
      void showAlert(t("Failed to change the port"), String(error));
      return;
    }
    await startService(serviceType);
  };

  const saveNgrokTokenAndStart = async () => {
    if (!ngrokTokenInput.trim()) return;
    setNgrokTokenSaving(true);
    setBusy((b) => ({ ...b, [ServiceType.Ngrok]: "start" }));
    try {
      const settings = await invoke<any>("get_settings");
      settings.ngrok_authtoken = ngrokTokenInput.trim();
      await invoke("save_settings", { settings });
      setShowNgrokTokenModal(false);
      setNgrokTokenInput("");
      // Now start ngrok
      await invoke("start_service", { service: ServiceType.Ngrok });
      await refreshStatuses();
    } catch (error) {
      void showAlert(t("Failed to save authtoken"), String(error));
    } finally {
      setNgrokTokenSaving(false);
      clearBusy(ServiceType.Ngrok);
    }
  };

  const stopService = async (serviceType: ServiceType) => {
    setBusy((b) => ({ ...b, [serviceType]: "stop" }));
    try {
      await invoke("stop_service", { service: serviceType });
      await refreshStatuses();
    } catch (error) {
      console.error(`Failed to stop ${serviceType}:`, error);
      void showAlert(t("Failed to stop {service}", { service: serviceType }), String(error));
      await refreshStatuses();
    } finally {
      clearBusy(serviceType);
    }
  };

  const restartService = async (serviceType: ServiceType) => {
    setBusy((b) => ({ ...b, [serviceType]: "restart" }));
    try {
      await invoke("restart_service", { service: serviceType });
      await refreshStatuses();
    } catch (error) {
      console.error(`Failed to restart ${serviceType}:`, error);
      void showAlert(t("Failed to restart {service}", { service: serviceType }), String(error));
      await refreshStatuses();
    } finally {
      clearBusy(serviceType);
    }
  };

  const openWebServer = async () => {
    try {
      await openUrl(webServerUrl);
    } catch (error) {
      console.error("Failed to open web server URL:", error);
    }
  };

  // Terminal in the projects folder with CAMPP's php/composer/node on PATH (this window only).

  const openPhpMyAdmin = async () => {
    try {
      await openUrl(phpMyAdminUrl);
    } catch (error) {
      console.error("Failed to open phpMyAdmin URL:", error);
    }
  };

  const openProjectRoot = async () => {
    try {
      const pathToOpen = installDir || projectRoot;
      if (pathToOpen) {
        await revealItemInDir(pathToOpen);
      }
    } catch (error) {
      console.error("Failed to open directory:", error);
    }
  };

  const serviceOrder = [ServiceType.Caddy, ServiceType.PhpFpm, ServiceType.MySQL, ServiceType.PostgreSQL, ...(currentPlatform === "windows" ? [ServiceType.Ngrok] : [])];

  const isInstalled = (serviceType: ServiceType) =>
    serviceType === ServiceType.MySQL
      ? !!(installedVersions.mysql || installedVersions.mariadb)
      : !!installedVersions[serviceType === ServiceType.PhpFpm ? "php" : serviceType];

  const anyRunning = Object.values(services).some((s) => s?.state === ServiceState.Running);
  const anyBusy = Object.keys(busy).length > 0;

  // ngrok is left out of "Start all": it needs an authtoken and exposes the site publicly.
  const startAll = async () => {
    for (const s of serviceOrder) {
      if (s !== ServiceType.Ngrok && isInstalled(s) && services[s]?.state !== ServiceState.Running) {
        await startService(s);
      }
    }
  };

  const stopAll = async () => {
    for (const s of [...serviceOrder].reverse()) {
      if (services[s]?.state === ServiceState.Running) await stopService(s);
    }
  };

  return (
    <>
      <div className="app-shell" data-testid="dashboard">
        <aside className="sidebar">
          <div className="sidebar__brand">
            <img src={logoUrl} alt={t("meLiveCode logo")} />
            <div>
              <h1>CAMPP</h1>
              <span>{t("Local dev stack")}</span>
            </div>
          </div>

          <nav className="sidebar__nav" aria-label={t("Main")}>
            {navGroups().map((g) => (
              <div key={g.id} role="group" aria-labelledby={`nav-${g.id}`} className="nav-group">
                <span id={`nav-${g.id}`} className="nav-group__label">{g.label}</span>
                {g.items.map((item) => {
                  const current = !!item.view && view === item.view;
                  return (
                    <button
                      key={item.label}
                      type="button"
                      className={`nav-item${item.className ? ` ${item.className}` : ""}${current ? " nav-item--active" : ""}`}
                      aria-current={current ? "page" : undefined}
                      onClick={() => (item.view ? setView(item.view) : setPromptOpen(true))}
                      title={item.action === "prompt" ? t("Generate a ready-to-paste prompt for Claude Code or another AI agent") : undefined}
                    >
                      <Icon name={item.icon} size={16} />
                      {item.label}
                    </button>
                  );
                })}
              </div>
            ))}
          </nav>

          <div className="sidebar__footer">
            <StatusBar services={services} data-testid="status-bar" />
            <ThemeSwitch />
            <LanguageSwitch />
            <button
              type="button"
              className={`nav-item${view === "debug" ? " nav-item--active" : ""}`}
              aria-current={view === "debug" ? "page" : undefined}
              onClick={() => setView("debug")}
            >
              <Icon name={FOOTER_ICONS.debug} size={16} />
              {t("Troubleshoot")}
            </button>
            <button
              type="button"
              className="nav-item"
              // The website manual is current and localized (the bundled MANUAL.html is English-only).
              onClick={() =>
                openUrl(`https://campp.melivecode.com/${uiLang() === "th" ? "th/" : ""}manual`)
                  .catch((err) => showAlert(t("Can't open the user manual"), String(err)))
              }
              title={t("Read User Manual")}
            >
              <Icon name={FOOTER_ICONS.manual} size={16} />
              {t("User manual")}
            </button>
          </div>
        </aside>

        <main className="main">
          {view === "settings" ? (
            <SettingsPanel
              servicesActive={anyServiceActive}
              onClose={() => setView("services")}
              onSettingsChanged={async () => {
                await refreshStatuses();
                await loadInstalledVersions();
              }}
            />
          ) : view === "components" ? (
            <ComponentsPage
              servicesActive={anyServiceActive}
              onChanged={async () => {
                await refreshStatuses();
                await loadInstalledVersions();
              }}
            />
          ) : view === "sites" ? (
            <SitesPage webRunning={isCaddyRunning} />
          ) : view === "runtimes" ? (
            <RuntimesPage php={installedVersions.php} composer={installedVersions.composer} />
          ) : view === "backup" ? (
            <BackupPage servicesActive={anyServiceActive} />
          ) : view === "debug" ? (
            <DebugPage services={services} />
          ) : (<>
          <header className="main__header">
            <div>
              <h2>{t("Services")}</h2>
              <p>
                {listenAllInterfaces ? (
                  <>{t("Listening on all interfaces")} <span className="lan-badge">LAN</span></>
                ) : (
                  <>{t("Local stack on")} <span className="mono">127.0.0.1</span></>
                )}
              </p>
            </div>
            <div className="main__actions">
              <button
                type="button"
                className="btn-secondary btn-sm"
                onClick={openWebServer}
                disabled={!isCaddyRunning}
                title={isCaddyRunning ? t("Open {url}", { url: webServerUrl }) : t("Start Caddy to enable")}
              >
                <Icon name="globe" size={15} />
                {t("Open site")}
              </button>
              <button
                type="button"
                className="btn-primary btn-sm"
                onClick={anyRunning ? stopAll : startAll}
                disabled={anyBusy}
              >
                <svg width="13" height="13" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                  <path d={anyRunning ? "M6 6h12v12H6z" : "M7 4.5v15l13-7.5z"} />
                </svg>
                {anyRunning ? t("Stop all") : t("Start all")}
              </button>
            </div>
          </header>

          <section className="service-list" aria-label={t("Services")}>
            {serviceOrder.map((serviceType) => {
              const service = services[serviceType];
              if (!service) return null;
              const version = serviceType === ServiceType.MySQL
                ? installedVersions.mysql || installedVersions.mariadb
                : installedVersions[serviceType === ServiceType.PhpFpm ? "php" : serviceType];
              return (
                <ServiceCard
                  key={serviceType}
                  serviceType={serviceType}
                  state={service.state as ServiceState}
                  port={service.port}
                  error={service.error_message}
                  notInstalled={!isInstalled(serviceType)}
                  version={version}
                  busyAction={busy[serviceType]}
                  tunnelUrl={serviceType === ServiceType.Ngrok ? ngrokUrl : undefined}
                  onStart={() => startService(serviceType)}
                  onStop={() => stopService(serviceType)}
                  onRestart={() => restartService(serviceType)}
                  onUsePort={(port) => usePort(serviceType, port)}
                />
              );
            })}
          </section>

          <section className="quick-grid" aria-label={t("Quick open")}>
            <button
              type="button"
              className="quick-card"
              onClick={openWebServer}
              disabled={!isCaddyRunning}
              title={isCaddyRunning ? t("Open {url}", { url: webServerUrl }) : t("Start Caddy to enable")}
            >
              <span className="quick-card__icon"><Icon name="globe" size={16} /></span>
              <span className="quick-card__text">
                <span>{t("Website")}</span>
                <span className="mono">{webServerUrl.replace("http://", "")}</span>
              </span>
            </button>
            <button
              type="button"
              className="quick-card"
              onClick={openPhpMyAdmin}
              disabled={!isCaddyRunning || !installedVersions.phpmyadmin}
              title={!installedVersions.phpmyadmin ? t("phpMyAdmin not installed") : isCaddyRunning ? t("Open {url}", { url: phpMyAdminUrl }) : t("Start Caddy to enable")}
            >
              <span className="logo-tile logo-tile--sm"><img src={phpMyAdminLogo} alt="" /></span>
              <span className="quick-card__text">
                <span>phpMyAdmin</span>
                <span className="mono">/phpmyadmin</span>
              </span>
            </button>
            <button
              type="button"
              className="quick-card"
              onClick={async () => { try { await openUrl(adminerUrl); } catch (error) { console.error("Failed to open Adminer URL:", error); } }}
              disabled={!isCaddyRunning || !installedVersions.adminer}
              title={!installedVersions.adminer ? t("Adminer not installed") : isCaddyRunning ? t("Open {url}", { url: adminerUrl }) : t("Start Caddy to enable")}
            >
              <span className="logo-tile logo-tile--sm"><img src={adminerLogo} alt="" /></span>
              <span className="quick-card__text">
                <span>Adminer</span>
                <span className="mono">/adminer</span>
              </span>
            </button>
            <button
              type="button"
              className="quick-card"
              onClick={openProjectRoot}
              disabled={!installDir && !projectRoot}
              title={installDir || projectRoot ? t("Open {url}", { url: installDir || projectRoot }) : t("Directory not set")}
            >
              <span className="quick-card__icon"><Icon name="folder" size={16} /></span>
              <span className="quick-card__text">
                <span>{t("Projects folder")}</span>
                <span className="mono">{installDir || projectRoot || t("Not set")}</span>
              </span>
            </button>
          </section>
          </>)}
        </main>

        {/* Ngrok Authtoken Modal */}
        {showNgrokTokenModal && (
          <div className="modal-overlay" onClick={() => setShowNgrokTokenModal(false)}>
            <div
              className="modal"
              role="dialog"
              aria-modal="true"
              aria-labelledby="ngrok-token-title"
              onClick={(e) => e.stopPropagation()}
            >
              <header className="modal__head">
                <span className="logo-tile"><img src={LOGOS.ngrok} alt="" /></span>
                <div>
                  <h3 id="ngrok-token-title">{t("ngrok authtoken required")}</h3>
                  <p>{t("Needed once to share your local server.")}</p>
                </div>
              </header>
              <div className="modal__body">
                <p className="wiz-muted">
                  {t("Sign up free at")}{" "}
                  <a className="link" href="https://dashboard.ngrok.com/signup" target="_blank" rel="noopener noreferrer">
                    ngrok.com
                  </a>{" "}
                  {t("and copy your authtoken from the")}{" "}
                  <a
                    className="link"
                    href="https://dashboard.ngrok.com/get-started/your-authtoken"
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    {t("dashboard")}
                  </a>
                  .
                </p>
                <PasswordInput
                  className="mono"
                  aria-label={t("ngrok authtoken")}
                  value={ngrokTokenInput}
                  onChange={(e) => setNgrokTokenInput(e.target.value)}
                  placeholder={t("Paste your authtoken here")}
                  autoFocus
                  onKeyDown={(e) => {
                    if (e.key === "Enter") saveNgrokTokenAndStart();
                  }}
                />
              </div>
              <footer className="modal__foot">
                <button type="button" className="btn-secondary btn-sm" onClick={() => setShowNgrokTokenModal(false)}>
                  {t("Cancel")}
                </button>
                <button
                  type="button"
                  className="btn-primary btn-sm"
                  onClick={saveNgrokTokenAndStart}
                  disabled={!ngrokTokenInput.trim() || ngrokTokenSaving}
                >
                  {ngrokTokenSaving ? t("Saving...") : t("Save & Start ngrok")}
                </button>
              </footer>
            </div>
          </div>
        )}
      </div>
      {promptOpen && <AgentPromptDialog onClose={() => setPromptOpen(false)} />}
    </>
  );
}
