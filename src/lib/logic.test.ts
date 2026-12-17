import { describe, expect, it } from "vitest";
import { THEMES, DEFAULT_SETTINGS, normalizeSettings, resolveTheme } from "./theme";
import { COMMANDS, tabName } from "./api";

describe("themes", () => {
  it("default is named Ember, never TekTribe Ember", () => {
    expect(THEMES.ember.label).toBe("Ember");
    expect(DEFAULT_SETTINGS.theme).toBe("ember");
    expect(normalizeSettings({ theme: "TekTribe Ember" as never }).theme).toBe("ember");
  });
  it("Jungle uses the Dec 15, 2026 colours", () => {
    const j = THEMES.jungle.vars;
    expect(THEMES.jungle.label).toBe("Jungle");
    expect([j.text, j.bg3, j.button, j.accent]).toEqual(["#ffffff", "#00aa00", "#00ff7f", "#55ff00"]);
  });
  it("custom colours override the preset", () => {
    const v = resolveTheme(normalizeSettings({ theme: "custom", custom: { text: "#123456", accent: "#ABCDEF", background: null, button: "#00ff00" } }));
    expect(v.text).toBe("#123456");
    expect(v.accent).toBe("#abcdef");
    expect(v.button).toBe("#00ff00");
  });
  it("tracker blocking stays on unless switched off", () => {
    expect(DEFAULT_SETTINGS.blockTrackers).toBe(true);
    expect(normalizeSettings({}).blockTrackers).toBe(true);
    expect(normalizeSettings({ blockTrackers: false }).blockTrackers).toBe(false);
  });
});

describe("frame", () => {
  it("lists each command once", () => {
    expect(new Set(COMMANDS).size).toBe(COMMANDS.length);
  });
  it("names tabs from title, then host", () => {
    expect(tabName({ title: "", url: "", startPage: true })).toBe("New tab");
    expect(tabName({ title: " Overseer ", url: "https://overseer.ae/", startPage: false })).toBe("Overseer");
    expect(tabName({ title: "", url: "https://overseer.ae/x", startPage: false })).toBe("overseer.ae");
  });
});
