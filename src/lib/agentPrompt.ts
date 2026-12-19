/**
 * Starter prompt for an AI coding agent (Claude Code etc.): CAMPP's real environment
 * facts, then a task from the signed prompt list (`agent-prompts.json`, see
 * src-tauri/src/agent_prompts.rs). The user edits it before copying. It carries the real
 * local DB passwords from CAMPP's settings (the user's own agent, local-only databases);
 * the dialog says so before copying.
 */
import bundled from "../../src-tauri/agent-prompts.json";

export type DbChoice = "mysql" | "postgresql";

export interface PromptTemplate {
  id: string;
  group?: string;
  label: string;
  /** CAMPP components the task needs: "php" | "composer" | "node" | "postgresql". */
  requires?: string[];
  /** Databases the task can use; empty/absent = none. */
  databases?: DbChoice[];
  /** Lines with {{placeholders}} (name, db, url, webPort, dbName, dbPort, password, describe)
   *  and {{db:mysql text|postgresql text}} for the chosen database. */
  task: string[];
  /** Optional translations of `task`, by language code (same placeholders, same commands). */
  tasks?: Record<string, string[]>;
}

export interface Language {
  code: string; // BCP 47, e.g. "th", "zh-TW"
  name: string; // how the agent should read it, e.g. "Thai (ภาษาไทย)"
  line?: string; // the same request written in this language, shown first
  /** This language's version of the prompt's fixed sentences (keys of `FRAME`). */
  frame?: Record<string, string>;
}

export interface PromptList {
  version: number;
  prompts: PromptTemplate[];
  /** Optional: replace the built-in LANGUAGES / LANGUAGE_LINE below. */
  languages?: Language[];
  /** One line with {{language}}, added when a language other than English is picked. */
  language_line?: string;
  /** The prompt's fixed English sentences, with {{placeholders}}. */
  frame?: Record<string, string>;
}

/** The parts of a list the prompt builder needs besides the template itself. */
export type PromptText = Pick<PromptList, "languages" | "language_line" | "frame">;

export interface AgentEnv {
  os: string;
  projectsDir: string;
  webPort: number;
  dbName: string; // "MySQL" / "MariaDB"
  dbPort: number;
  phpPort: number;
  pgPort: number;
  php?: string;
  composer?: string;
  node?: string;
  postgresql?: string;
  /** Root passwords from CAMPP's settings ("" = none set). */
  mysqlPassword?: string;
  pgPassword?: string;
}

/** The prompt's fixed English sentences (built-in list; the online list's `frame` wins). */
export const FRAME: Record<string, string> = (bundled as PromptList).frame ?? {};
export const DESCRIBE = FRAME.describe ?? "<describe what the app should do>";

/** Built-in fallback for the list's `languages` / `language_line`: the list built into the
 *  app (the online list wins). The prompt stays in English, which agents follow best; its first
 *  lines ask, in the chosen language and in English, for replies and app text in that language. */
export const LANGUAGES: Language[] = (bundled as PromptList).languages ?? [{ code: "en", name: "English" }];
export const LANGUAGE_LINE = (bundled as PromptList).language_line ?? "Talk to me in {{language}}.";

/** Best match for the OS/browser language among `langs`, else English. */
export function defaultLanguage(tags: readonly string[] = navigator.languages ?? [], langs: Language[] = LANGUAGES): string {
  const by = (code: string) => langs.find((l) => l.code.toLowerCase() === code.toLowerCase());
  for (const tag of tags) {
    const t = tag.toLowerCase();
    const hit = by(t) ??
      (t.startsWith("zh") ? by(/tw|hk|hant/.test(t) ? "zh-TW" : "zh-CN") : undefined) ??
      langs.find((l) => l.code.split("-")[0].toLowerCase() === t.split("-")[0]);
    if (hit) return hit.code;
  }
  return "en";
}
/** The real password, `""` when none is set, or a placeholder when it's unknown. */
function password(env: AgentEnv, db: DbChoice, frame: Record<string, string>): string {
  const pw = db === "postgresql" ? env.pgPassword : env.mysqlPassword;
  if (pw === undefined) return db === "postgresql" ? frame.passwordPg : frame.passwordMysql;
  return pw === "" ? '""' : pw;
}
const TOOLS: Record<string, { name: string; key: "php" | "composer" | "node" | "postgresql"; extra?: string }> = {
  php: { name: "PHP", key: "php" },
  composer: { name: "Composer", key: "composer" },
  node: { name: "Node.js", key: "node", extra: " (node, npm, npx)" },
  postgresql: { name: "PostgreSQL", key: "postgresql" },
};

/** Folder names CAMPP can serve at <name>.localhost: lowercase letters, digits, hyphens. */
export function siteName(raw: string): string {
  return raw.toLowerCase().replace(/[^a-z0-9-]+/g, "-").replace(/^-+|-+$/g, "") || "my-app";
}

/** Databases to offer for a template: PostgreSQL only when installed, unless it's the
 *  template's only option (then the prompt asks the user to install it). */
export function dbChoices(t: PromptTemplate, env: AgentEnv): DbChoice[] {
  const dbs = t.databases ?? [];
  return dbs.length === 1 ? dbs : dbs.filter((d) => d === "mysql" || !!env.postgresql);
}

export function buildAgentPrompt(template: PromptTemplate, rawName: string, env: AgentEnv, chosen?: DbChoice, lang = "en", list?: PromptText): string {
  const name = siteName(rawName);
  const choices = dbChoices(template, env);
  const db: DbChoice | undefined = chosen && choices.includes(chosen) ? chosen : choices[0];
  const pg = db === "postgresql";

  // Whole prompt in the chosen language when this template has a translation; else English
  // plus a line asking for replies in that language.
  const language = (list?.languages ?? LANGUAGES).find((l) => l.code === lang);
  const translated = lang !== "en" ? template.tasks?.[lang] : undefined;
  const frame = { ...FRAME, ...list?.frame, ...(translated ? language?.frame : undefined) };
  const say = (key: string, vars: Record<string, string | number>) =>
    (frame[key] ?? key).replace(/\{\{(\w+)\}\}/g, (m, k: string) => (k in vars ? String(vars[k]) : m));

  const values: Record<string, string> = {
    name,
    db: name.replace(/-/g, "_"),
    url: `http://${name}.localhost:${env.webPort}`,
    webPort: String(env.webPort),
    dbName: pg ? "PostgreSQL" : env.dbName,
    dbPort: String(pg ? env.pgPort : env.dbPort),
    pgPort: String(env.pgPort),
    password: password(env, db ?? "mysql", frame),
    describe: frame.describe,
  };
  // {{db:a|b}} picks by database; unknown placeholders (from a newer list) stay for the user.
  const fill = (line: string) =>
    line
      .replace(/\{\{db:([^|}]*)\|([^}]*)\}\}/g, (_, my: string, pgText: string) => (pg ? pgText : my))
      .replace(/\{\{(\w+)\}\}/g, (m, k: string) => values[k] ?? m);

  const facts = [say("intro", { os: env.os }), say("projects", { projectsDir: env.projectsDir, webPort: env.webPort })];
  const req = (template.requires ?? []).filter((r) => r !== "postgresql");
  const tools = req.map((r) => TOOLS[r]).filter((t) => t && env[t.key]).map((t) => `${t.name} ${env[t.key]}${t.extra ?? ""}`);
  if (tools.length) facts.push(say("path", { tools: tools.join(", ") }));
  if (db === "mysql") {
    facts.push(say("mysql", { dbName: env.dbName, dbPort: env.dbPort, password: password(env, "mysql", frame) }));
  } else if (pg) {
    facts.push(say("pgsql", { pgVersion: env.postgresql ? ` ${env.postgresql}` : "", pgPort: env.pgPort, password: password(env, "postgresql", frame) }));
  }
  facts.push(say("ports", { ports: [env.webPort, env.phpPort, env.dbPort, ...(env.postgresql ? [env.pgPort] : [])].join(", ") }));
  const needed = [...(template.requires ?? []), ...(pg ? ["postgresql"] : [])];
  for (const r of new Set(needed)) {
    const tool = TOOLS[r];
    if (tool && !env[tool.key]) facts.push(say("missing", { tool: tool.name }));
  }

  const intro = translated ? (language?.line ? [language.line] : []) : languageLines(lang, list);
  return [
    ...intro,
    ...(intro.length ? [""] : []),
    ...facts,
    "",
    ...(translated ?? template.task).map(fill),
    "",
    say("outro", { name }),
  ].join("\n");
}

/** The request in the chosen language (so the user sees it) and in English (so no agent misreads it). */
function languageLines(code: string, list?: PromptText): string[] {
  const l = (list?.languages ?? LANGUAGES).find((x) => x.code === code);
  if (!l || code === "en") return [];
  const english = (list?.language_line ?? LANGUAGE_LINE).replace(/\{\{language\}\}/g, l.name);
  return l.line ? [l.line, english] : [english];
}
