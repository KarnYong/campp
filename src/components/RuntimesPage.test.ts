import { describe, expect, it } from "vitest";
import { pathCommand } from "./RuntimesPage";

describe("pathCommand", () => {
  it("prepends folders for each shell, quoting safely", () => {
    expect(pathCommand("powershell", ["C:\\a b", "C:\\it's"])).toBe("$env:Path = 'C:\\a b;C:\\it''s;' + $env:Path");
    expect(pathCommand("cmd", ["C:\\a b"])).toBe('set "PATH=C:\\a b;%PATH%"');
    expect(pathCommand("posix", ["/x y", "/it's"])).toBe(`export PATH='/x y':'/it'\\''s':"$PATH"`);
  });
});
