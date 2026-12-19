import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { buildAgentPrompt, dbChoices, defaultLanguage, siteName, DESCRIBE, PromptList, PromptTemplate } from "./agentPrompt";

const env = { os: "Windows", projectsDir: "C:\\CAMPP\\projects", webPort: 8080, dbName: "MySQL", dbPort: 3307, phpPort: 9000, pgPort: 5433, php: "8.5.13", composer: "2.11.4" };
const withPg = { ...env, postgresql: "18.7.0" };
// The list built into the app (same file the signed online list replaces).
const list: PromptList = JSON.parse(readFileSync("src-tauri/agent-prompts.json", "utf8"));
const tpl = (id: string): PromptTemplate => list.prompts.find((p) => p.id === id)!;

describe("buildAgentPrompt", () => {
  it("fills in CAMPP's real environment and keeps the user's parts as placeholders", () => {
    const p = buildAgentPrompt(tpl("laravel"), "My Shop", env);
    expect(p).toContain("composer create-project laravel/laravel my-shop");
    expect(p).toContain("http://my-shop.localhost:8080");
    expect(p).toContain("DB_CONNECTION=mysql, DB_HOST=127.0.0.1, DB_PORT=3307, DB_DATABASE=my_shop");
    expect(p).toContain("PHP 8.5.13, Composer 2.11.4");
    expect(p).toContain(DESCRIBE);
  });

  it("fills every placeholder of every built-in template, for each database it offers", () => {
    for (const t of list.prompts) {
      for (const db of dbChoices(t, withPg).concat(undefined as never)) {
        const p = buildAgentPrompt(t, "app", withPg, db);
        expect(p, `${t.id}/${db}`).not.toMatch(/\{\{[^}]*\}\}/);
        expect(p, `${t.id}/${db} single-brace leftover`).not.toMatch(/(?<!\{)\{[a-zA-Z]+\}(?!\})/);
      }
    }
  });

  it("switches the whole prompt to PostgreSQL when chosen", () => {
    const p = buildAgentPrompt(tpl("laravel"), "shop", withPg, "postgresql");
    expect(p).toContain("DB_CONNECTION=pgsql, DB_HOST=127.0.0.1, DB_PORT=5433");
    expect(p).toContain("Database: PostgreSQL 18.7.0 at 127.0.0.1:5433");
    expect(p).toContain("<my CAMPP PostgreSQL password>");
    expect(p).not.toContain("MySQL");
    expect(buildAgentPrompt(tpl("express-api"), "api", { ...withPg, node: "26.15.0" }, "postgresql")).toContain("npm install express pg");
  });

  it("fills in the real passwords from settings (and shows an empty one as \"\")", () => {
    const real = { ...withPg, mysqlPassword: "s3cret!", pgPassword: "" };
    const my = buildAgentPrompt(tpl("laravel"), "shop", real);
    expect(my).toContain("DB_PASSWORD=s3cret!");
    expect(my).toContain("user root, password s3cret!.");
    expect(my).not.toContain("<my CAMPP");
    expect(buildAgentPrompt(tpl("laravel"), "shop", real, "postgresql")).toContain('DB_PASSWORD="";');
  });

  it("offers PostgreSQL only when installed, and only for templates that support it", () => {
    expect(dbChoices(tpl("laravel"), env)).toEqual(["mysql"]);
    expect(dbChoices(tpl("laravel"), withPg)).toEqual(["mysql", "postgresql"]);
    expect(dbChoices(tpl("wordpress"), withPg)).toEqual(["mysql"]);
    expect(dbChoices(tpl("static"), withPg)).toEqual([]);
    // PostgreSQL-only template without PostgreSQL: still PostgreSQL, and the prompt asks to install it.
    expect(dbChoices(tpl("payload"), env)).toEqual(["postgresql"]);
    expect(buildAgentPrompt(tpl("payload"), "cms", env)).toContain("PostgreSQL isn't installed yet");
  });

  it("lists only what the template needs", () => {
    const p = buildAgentPrompt(tpl("static"), "site", env);
    expect(p).not.toContain("Database:");
    expect(p).not.toContain("On PATH");
    expect(buildAgentPrompt(tpl("nextjs"), "web", env)).toContain("Node.js isn't installed yet");
    expect(buildAgentPrompt(tpl("nextjs"), "web", { ...env, node: "26.15.0" })).not.toContain("isn't installed");
  });

  it("leaves unknown placeholders from a newer list for the user", () => {
    const p = buildAgentPrompt({ id: "x", label: "X", task: ["Port {{future}}"] }, "x", env);
    expect(p).toContain("Port {{future}}");
  });

  it("asks for replies in the chosen language, and picks a default from the OS", () => {
    expect(buildAgentPrompt(tpl("static"), "site", env)).not.toContain("Talk to me in");
    const untranslated = { ...tpl("laravel"), tasks: undefined };
    const th = buildAgentPrompt(untranslated, "shop", env, "mysql", "th");
    expect(th.split("\n")[0]).toContain("เป็นภาษาไทย"); // first, in Thai
    expect(th.split("\n")[1]).toContain("Talk to me in Thai (ภาษาไทย)"); // then in English
    expect(th).toContain("composer create-project laravel/laravel shop"); // commands stay as-is
    expect(defaultLanguage(["th-TH", "en-US"])).toBe("th");
    expect(defaultLanguage(["zh-HK"])).toBe("zh-TW");
    expect(defaultLanguage(["zh"])).toBe("zh-CN");
    expect(defaultLanguage(["pt-PT"])).toBe("pt-BR");
    expect(defaultLanguage(["sw"])).toBe("en");
    // The list's own languages and wording win over the built-in ones.
    expect(list.languages?.some((l) => l.code === "th")).toBe(true);
    const custom = { languages: [{ code: "sw", name: "Swahili" }], language_line: "Reply in {{language}}." };
    expect(buildAgentPrompt(tpl("static"), "s", env, undefined, "sw", custom)).toMatch(/^Reply in Swahili\.\n/);
    expect(defaultLanguage(["sw-KE"], custom.languages)).toBe("sw");
  });

  it("writes the whole prompt in the chosen language when the template is translated", () => {
    const t: PromptTemplate = { ...tpl("laravel"), tasks: { th: ["สร้างแอป Laravel ในโฟลเดอร์ \"{{name}}\":", "1. composer create-project laravel/laravel {{name}}", "2. DB_PORT={{dbPort}} DB_PASSWORD={{password}}", "3. สร้าง: {{describe}}"] } };
    const text = {
      languages: [{ code: "th", name: "Thai", line: "ตอบเป็นภาษาไทย", frame: { intro: "ฉันใช้ CAMPP บน {{os}}:", outro: "แก้ไฟล์ใน {{name}}/ เท่านั้น", describe: "<อธิบายแอป>", passwordMysql: "<รหัสผ่าน>" } }],
    };
    const p = buildAgentPrompt(t, "shop", env, "mysql", "th", text);
    const lines = p.split("\n");
    expect(lines[0]).toBe("ตอบเป็นภาษาไทย"); // native line only, no English copy
    expect(p).toContain("ฉันใช้ CAMPP บน Windows:");
    expect(p).toContain("1. composer create-project laravel/laravel shop");
    expect(p).toContain("DB_PASSWORD=<รหัสผ่าน>");
    expect(p).toContain("3. สร้าง: <อธิบายแอป>");
    expect(lines.at(-1)).toBe("แก้ไฟล์ใน shop/ เท่านั้น");
    expect(p).toContain("- On PATH in this terminal"); // untranslated frame keys fall back to English
    // A template without a translation stays English, with the reply-language lines on top.
    const en = buildAgentPrompt({ ...tpl("laravel"), tasks: undefined }, "shop", env, "mysql", "th", text);
    expect(en).toContain("Create a new Laravel app");
    expect(en).not.toContain("ฉันใช้ CAMPP");
  });

  it("every built-in template is translated into every prompt language", () => {
    const codes = (list.languages ?? []).map((l) => l.code).filter((c) => c !== "en");
    expect(codes.length).toBeGreaterThanOrEqual(16);
    for (const t of list.prompts) for (const c of codes) expect(t.tasks?.[c]?.length, `${t.id}/${c}`).toBe(t.task.length);
    const th = buildAgentPrompt(tpl("laravel"), "my-shop", env, "mysql", "th", list);
    expect(th).toContain("1. composer create-project laravel/laravel my-shop");
    expect(th).not.toContain("Create a new Laravel app");
    expect(th).not.toContain("Talk to me in");
  });

  it("turns any name into a servable folder name", () => {
    expect(siteName("  Hello World!! ")).toBe("hello-world");
    expect(siteName("***")).toBe("my-app");
  });
});
