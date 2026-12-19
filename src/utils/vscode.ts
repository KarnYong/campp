import { invoke } from "@tauri-apps/api/core";
import { showAlert } from "../components/Dialog";
import { t } from "../i18n";

/** Write .vscode/settings.json (CAMPP's php/composer/node on its terminals' PATH), then
 *  open VS Code. `site` "" = the whole projects folder. Shared by Sites and Terminal & tools. */
export async function openInVsCode(site: string): Promise<void> {
  try {
    const snippet = await invoke<string | null>("open_in_vscode", { site });
    if (snippet) {
      await showAlert(
        t("Add this to .vscode/settings.json"),
        t("Your settings file has comments, so CAMPP left it unchanged. Add this so VS Code terminals use CAMPP's php, composer and node:") + "\n\n" + snippet,
      );
    }
  } catch (e) {
    await showAlert(t("Can't open VS Code"), String(e));
  }
}
