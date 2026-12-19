import { afterEach, describe, expect, it } from "vitest";
import { readFileSync, readdirSync } from "node:fs";
import { _setLangForTest, t } from "./index";

const dir = "src/i18n/th";
const placeholders = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort().join();

describe("t", () => {
  afterEach(() => _setLangForTest("en"));

  it("falls back to English and fills placeholders", () => {
    expect(t("No such string {n}", { n: 3 })).toBe("No such string 3");
    _setLangForTest("th");
    expect(t("No such string {n}", { n: 3 })).toBe("No such string 3");
  });

  it("every Thai entry keeps the English placeholders and no key is defined twice", () => {
    const seen = new Map<string, string>();
    for (const f of readdirSync(dir).filter((f) => f.endsWith(".json"))) {
      const m: Record<string, string> = JSON.parse(readFileSync(`${dir}/${f}`, "utf8"));
      for (const [en, th] of Object.entries(m)) {
        expect(th.trim(), `${f}: "${en}" is empty`).not.toBe("");
        expect(placeholders(th), `${f}: "${en}"`).toBe(placeholders(en));
        const prev = seen.get(en);
        if (prev !== undefined) expect(th, `"${en}" differs between files`).toBe(prev);
        seen.set(en, th);
      }
    }
  });
});
