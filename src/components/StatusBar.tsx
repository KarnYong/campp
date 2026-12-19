import { ServiceMap, ServiceType, SERVICE_DISPLAY_NAMES, getDatabaseDisplayName } from "../types/services";
import pkg from "../../package.json";
import { t } from "../i18n";

interface StatusBarProps {
  services: Partial<ServiceMap>;
  [key: string]: any; // Allow additional props like data-testid
}

function serviceName(s: ServiceType): string {
  return s === ServiceType.MySQL ? getDatabaseDisplayName() : SERVICE_DISPLAY_NAMES[s];
}

export function StatusBar({ services, ...props }: StatusBarProps) {
  const runningCount = Object.values(services).filter((s) => s?.state === "running").length;
  const totalCount = Object.keys(services).length;

  return (
    <div className="stack-card" {...props}>
      <div className="stack-card__head">
        <span>{t("Stack")}</span>
        <span className="mono">{t("{running}/{total} running", { running: runningCount, total: totalCount })}</span>
      </div>
      <div className="stack-card__bars">
        {(Object.keys(services) as ServiceType[]).map((s) => (
          <span
            key={s}
            className={`stack-card__bar stack-card__bar--${services[s]?.state ?? "stopped"}`}
            title={`${serviceName(s)}: ${t(services[s]?.state ?? "unknown")}`}
          />
        ))}
      </div>
      <span className="stack-card__version mono">CAMPP v{pkg.version}</span>
    </div>
  );
}
