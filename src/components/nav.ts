import type { IconName } from "./icons";
import { t } from "../i18n";

export type View = "services" | "sites" | "runtimes" | "components" | "settings" | "backup" | "debug";

export interface NavItem {
  label: string;
  icon: IconName;
  /** Page to show; exactly one of `view` / `action` is set. */
  view?: View;
  /** Dialog to open instead of a page. */
  action?: "prompt";
  className?: string;
}

export interface NavGroup {
  id: "run" | "develop" | "manage";
  label: string;
  items: NavItem[];
}

/** Sidebar groups, top to bottom (spec 008). Labels are translated at call time. */
export function navGroups(): NavGroup[] {
  return [
    {
      id: "run",
      label: t("Run"),
      items: [
        { label: t("Services"), icon: "layers", view: "services" },
        { label: t("Sites"), icon: "globe", view: "sites" },
      ],
    },
    {
      id: "develop",
      label: t("Develop"),
      items: [
        { label: t("Terminal & tools"), icon: "terminal", view: "runtimes" },
        { label: t("AI prompt"), icon: "sparkles", action: "prompt", className: "nav-item--ai" },
      ],
    },
    {
      id: "manage",
      label: t("Manage"),
      items: [
        { label: t("Install & update"), icon: "package", view: "components" },
        { label: t("Backup"), icon: "archive", view: "backup" },
        { label: t("Settings"), icon: "sliders", view: "settings" },
      ],
    },
  ];
}

/** Footer entries that sit below the groups. */
export const FOOTER_ICONS: Record<"debug" | "manual", IconName> = { debug: "wrench", manual: "help" };
