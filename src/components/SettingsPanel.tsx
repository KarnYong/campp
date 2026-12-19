import { invoke } from "@tauri-apps/api/core";
import { showConfirm } from "./Dialog";
import { PasswordInput } from "./PasswordInput";
import { BusyDialog } from "./BusyDialog";
import { isWeakPassword } from "../utils/password";
import { useState, useEffect, useCallback } from "react";
import { AppSettings, dbKeyFor, getDatabaseDisplayName } from "../types/services";
import { detectPlatform } from "../utils/platform";
import { LOGOS } from "../assets/logos";
import { t } from "../i18n";

interface SettingsPanelProps {
  onClose: () => void;
  onSettingsChanged?: () => void;
  /** Any service running: settings are read-only until everything is stopped. */
  servicesActive?: boolean;
  [key: string]: any; // Allow additional props like data-testid
}

export function SettingsPanel({ onClose, onSettingsChanged, servicesActive = false, ...props }: SettingsPanelProps) {
  const dbComponentKey = dbKeyFor(detectPlatform());
  const [settings, setSettings] = useState<AppSettings>({
    web_port: 8080,
    php_port: 9000,
    mysql_port: 3307,
    postgres_port: 5433,
    project_root: "",
    mysql_root_password: "",
    postgres_root_password: "",
    listen_all_interfaces: false,
    ngrok_authtoken: "",
  });
  const [saving, setSaving] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);
  const [confirmingWipe, setConfirmingWipe] = useState(false);
  const [wiping, setWiping] = useState(false);
  // New passwords only. The current ones are never shown; empty = keep current.
  const [newMysqlPw, setNewMysqlPw] = useState("");
  const [newPgPw, setNewPgPw] = useState("");
  // Installed component -> version; ports/passwords only show for installed ones.
  const [installed, setInstalled] = useState<Record<string, string>>({});

  const loadSettings = useCallback(async () => {
    try {
      const loaded = await invoke<AppSettings>("get_settings");
      setSettings(loaded);
    } catch (e) {
      setError(t("Failed to load settings: {error}", { error: String(e) }));
    } finally {
      setLoading(false);
    }
  }, []);

  const loadComponents = useCallback(async () => {
    try {
      setInstalled(await invoke<Record<string, string>>("check_existing_components"));
    } catch (e) {
      console.error("Failed to load components:", e);
    }
  }, []);

  useEffect(() => {
    loadSettings();
    loadComponents();
  }, [loadSettings, loadComponents]);

  const handlePortChange = (field: keyof AppSettings, value: string) => {
    const numValue = parseInt(value, 10);
    if (isNaN(numValue) || numValue < 1 || numValue > 65535) return;
    setSettings({ ...settings, [field]: numValue });
  };

  const isInstalled = (key: string) => !!installed[key];

  const handleDeleteAll = async () => {
    setWiping(true);
    setError(null);
    setSuccess(null);
    try {
      await invoke("delete_all_data");
      setSuccess(t("All projects and databases deleted. The databases start empty next time."));
      setConfirmingWipe(false);
      onSettingsChanged?.();
    } catch (e) {
      setError(t("Delete failed: {error}", { error: String(e) }));
    } finally {
      setWiping(false);
    }
  };

  // Password that will be in effect after saving.
  const mysqlPw = newMysqlPw.trim() ? newMysqlPw : settings.mysql_root_password || "";
  const pgPw = newPgPw.trim() ? newPgPw : settings.postgres_root_password || "";
  const weakDbPassword =
    (isInstalled(dbComponentKey) && isWeakPassword(mysqlPw)) || (isInstalled("postgresql") && isWeakPassword(pgPw));

  const handleSave = async () => {
    // A blank root password would silently open the database to anyone with access.
    if (isInstalled(dbComponentKey) && !mysqlPw.trim()) {
      setError(t("{name} root password can't be empty.", { name: getDatabaseDisplayName() }));
      return;
    }
    if (isInstalled("postgresql") && !pgPw.trim()) {
      setError(t("{name} root password can't be empty.", { name: "PostgreSQL" }));
      return;
    }
    setSaving(true);
    setError(null);
    setSuccess(null);

    const toSave = { ...settings, mysql_root_password: mysqlPw, postgres_root_password: pgPw };
    try {
      await invoke("save_settings", { settings: toSave });
      setSettings(toSave);
      setNewMysqlPw("");
      setNewPgPw("");
      setSuccess(t("Settings saved successfully!"));
      onSettingsChanged?.();
    } catch (e) {
      setError(t("Failed to save settings: {error}", { error: String(e) }));
    } finally {
      setSaving(false);
    }
  };

  if (loading) {
    return <p className="page-loading">{t("Loading settings…")}</p>;
  }

  const ports: { id: string; field: keyof AppSettings; label: string; hint: string; key: string }[] = [
    { id: "web-port", field: "web_port", label: t("Web server"), hint: "Caddy", key: "caddy" },
    { id: "php-port", field: "php_port", label: "PHP-FPM", hint: t("Internal FastCGI"), key: "php" },
    { id: "mysql-port", field: "mysql_port", label: getDatabaseDisplayName(), hint: t("Database"), key: dbComponentKey },
    { id: "postgres-port", field: "postgres_port", label: "PostgreSQL", hint: t("Database"), key: "postgresql" },
  ];

  return (
    <div className="page" {...props}>
      {wiping && (
        <BusyDialog title={t("Deleting projects and databases")} detail={t("Removing your projects and all database data.")} />
      )}
      <header className="main__header">
        <div>
          <h2>{t("Settings")}</h2>
          <p>{t("Changes apply the next time services start.")}</p>
        </div>
        <div className="main__actions">
          <button type="button" className="btn-secondary btn-sm" onClick={onClose} disabled={saving}>
            {t("Cancel")}
          </button>
          <button
            type="button"
            className="btn-primary btn-sm"
            onClick={handleSave}
            disabled={saving || servicesActive}
            title={servicesActive ? t("Stop all services first") : undefined}
          >
            {saving ? t("Saving…") : t("Save changes")}
          </button>
        </div>
      </header>

      {error && (
        <div className="error-box">
          <p className="error-box-text">{error}</p>
        </div>
      )}
      {success && (
        <div className="success-box">
          <p className="success-box-text">{success}</p>
        </div>
      )}

      {servicesActive && (
        <div className="warn-box">
          <span>{t("Stop all services to change settings. Ports, network and passwords can't be changed while services are running.")}</span>
        </div>
      )}

      {/* Read-only while services run: disabling the fieldset disables every control inside. */}
      <fieldset className="fieldset-plain" disabled={servicesActive}>
      {/* Network */}
      <section className="card-section" aria-labelledby="s-network">
        <div className="card-section--row">
          <div className="card-section__head">
            <h3 id="s-network">{t("Network")}</h3>
            <p>
              {settings.listen_all_interfaces
                ? t("Reachable from other devices on your network")
                : t("Reachable only from this computer")}
            </p>
          </div>
          <div className="seg" role="group" aria-label={t("Network mode")}>
            <button
              type="button"
              aria-pressed={!settings.listen_all_interfaces}
              onClick={() => setSettings({ ...settings, listen_all_interfaces: false })}
            >
              {t("Local only")}
            </button>
            <button
              type="button"
              aria-pressed={!!settings.listen_all_interfaces}
              onClick={async () => {
                if (!settings.listen_all_interfaces && !(await showConfirm(
                  t("Enable LAN mode?"),
                  t("LAN mode exposes your development services to all devices on your network. Only use this on trusted, private networks."),
                  t("Enable LAN mode"),
                  true
                ))) {
                  return;
                }
                setSettings({ ...settings, listen_all_interfaces: true });
              }}
            >
              LAN
            </button>
          </div>
        </div>
        {settings.listen_all_interfaces && (
          <div className="warn-box">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <path d="M12 3l9.5 17H2.5z" />
              <path d="M12 10v4M12 17h.01" />
            </svg>
            <span>{t("LAN mode exposes your dev services to every device on this network. Use it only on trusted networks and check your firewall.")}</span>
          </div>
        )}
        {settings.listen_all_interfaces && weakDbPassword && (
          <div className="warn-box" role="alert">
            <span>
              {t("A database root password is weak (shorter than 8 characters or easy to guess). Other devices can try it against MySQL, PostgreSQL, phpMyAdmin and Adminer. Set a stronger one under Database passwords.")}
            </span>
          </div>
        )}
      </section>

      {/* Ports */}
      <section className="card-section" aria-labelledby="s-ports">
        <div className="card-section__head">
          <h3 id="s-ports">{t("Ports")}</h3>
          <p>{t("Non-default ports, so CAMPP runs without admin rights.")}</p>
        </div>
        <div className="tile-grid">
          {ports.map((p) => {
            const installed = isInstalled(p.key);
            return (
              <div key={p.id} className={`tile${installed ? "" : " tile--disabled"}`}>
                <span className="logo-tile logo-tile--sm"><img src={LOGOS[p.key]} alt="" /></span>
                <label htmlFor={p.id} className="tile__label">
                  <span>{p.label}</span>
                  <span>{installed ? p.hint : t("Not installed")}</span>
                </label>
                <input
                  id={p.id}
                  type="number"
                  className="input input--port mono"
                  value={settings[p.field] as number}
                  onChange={(e) => handlePortChange(p.field, e.target.value)}
                  min={1}
                  max={65535}
                  disabled={!installed}
                />
              </div>
            );
          })}
        </div>
      </section>

      {/* ngrok — only visible when ngrok is installed */}
      {isInstalled("ngrok") && (
        <section className="card-section card-section--row" aria-labelledby="s-ngrok">
          <div className="card-section__head">
            <h3 id="s-ngrok">{t("ngrok tunnel")}</h3>
            <p>
              {t("Share your local site publicly. Get a free token at")}{" "}
              <a className="link" href="https://dashboard.ngrok.com/signup" target="_blank" rel="noopener noreferrer">ngrok.com</a>.
            </p>
          </div>
          <div className="field">
            <label htmlFor="ngrok-token">{t("Authtoken")}</label>
            <PasswordInput
              id="ngrok-token"
              className="mono"
              value={settings.ngrok_authtoken || ""}
              onChange={(e) => setSettings({ ...settings, ngrok_authtoken: e.target.value })}
              placeholder={t("Paste your ngrok authtoken")}
            />
          </div>
        </section>
      )}

      {/* Database passwords: services are stopped while Settings is open, so the
          new password is applied on the next database start. */}
      {(isInstalled(dbComponentKey) || isInstalled("postgresql")) && (
        <section className="card-section" aria-labelledby="s-db-passwords">
          <div className="card-section__head">
            <h3 id="s-db-passwords">{t("Database passwords")}</h3>
            <p>{t("Set a new root password. Leave a field empty to keep the current one. Applied the next time the database starts.")}</p>
          </div>
          {isInstalled(dbComponentKey) && (
            <div className="field">
              <label htmlFor="mysql-password">{t("New {name} root password", { name: getDatabaseDisplayName() })}</label>
              <PasswordInput
                id="mysql-password"
                value={newMysqlPw}
                onChange={(e) => setNewMysqlPw(e.target.value)}
                placeholder={t("Leave empty to keep the current password")}
                autoComplete="new-password"
              />
            </div>
          )}
          {isInstalled("postgresql") && (
            <div className="field">
              <label htmlFor="postgres-password">{t("New {name} root password", { name: "PostgreSQL" })}</label>
              <PasswordInput
                id="postgres-password"
                value={newPgPw}
                onChange={(e) => setNewPgPw(e.target.value)}
                placeholder={t("Leave empty to keep the current password")}
                autoComplete="new-password"
              />
            </div>
          )}
        </section>
      )}

      {/* Danger zone */}
      <section className="card-section card-section--danger" aria-labelledby="s-danger">
        <div className="card-section--row">
          <div className="card-section__head">
            <h3 id="s-danger">{t("Delete all projects and databases")}</h3>
            <p>{t("Empties the projects folder and deletes every MySQL/MariaDB and PostgreSQL database. This can't be undone, so back up first on the Backup page.")}</p>
          </div>
          {!confirmingWipe && (
            <button type="button" className="btn-secondary btn-sm btn-danger" onClick={() => setConfirmingWipe(true)}>
              {t("Delete everything…")}
            </button>
          )}
        </div>
        {confirmingWipe && (
          <div className="danger-confirm">
            <span>{t("No backup is made. Anything not already in a backup is gone for good. Delete now?")}</span>
            <div className="main__actions">
              <button type="button" className="btn-secondary btn-xs" onClick={() => setConfirmingWipe(false)} disabled={wiping}>
                {t("Cancel")}
              </button>
              <button type="button" className="btn-danger-solid btn-xs" onClick={handleDeleteAll} disabled={wiping}>
                {wiping ? t("Deleting…") : t("Yes, delete everything")}
              </button>
            </div>
          </div>
        )}
      </section>
      </fieldset>

    </div>
  );
}
