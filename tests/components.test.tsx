// @vitest-environment jsdom
import { describe, it, expect, vi } from "vitest";
import { render, fireEvent } from "@testing-library/react";
import { defaults, formatter, type Props } from "../src/api";
import Preferences from "../src/Preferences";
import { sections, title } from "../src/nav";
describe("desktop controls", () => {
  it("distinguishes SI from IEC", () => {
    expect(formatter(true)(1024 ** 3)).toBe("1 GiB");
    expect(formatter(false)(1e12)).toBe("1 TB");
    expect(formatter(true)(-1024)).toBe("-1 KiB");
  });
  it("has unique Arabic labels for all destinations", () => {
    const names = sections.flatMap((s) =>
      s[2].map(([key]) => title(key, true)),
    );
    expect(new Set(names).size).toBe(26);
    expect(names.every((n) => /[ء-ي]/.test(n))).toBe(true);
  });
  it("renders settings and applies hidden file toggle", () => {
    const save = vi.fn();
    const props = {
      settings: defaults,
      page: "Settings",
      drives: [],
      ar: false,
      save,
    } as unknown as Props;
    const view = render(<Preferences {...props} />);
    fireEvent.click(view.getByLabelText("Include hidden files"));
    expect(save).toHaveBeenCalledWith({ hidden: false });
    view.rerender(<Preferences {...props} ar />);
    expect(view.getByText("الإعدادات")).toBeTruthy();
  });
});
import { forecast } from "../src/views/Trend";
it("withholds forecasts until a sustained decline is observable", () => {
  const a = Array.from({ length: 5 }, (_, i) => ({
    root: "X",
    id: i,
    status: "Complete",
    free: 1000 - 40 * i,
    total: 4000,
    started: i * 4 * 86400,
    files: 0,
    folders: 0,
    errors: 0,
    bytes: 0,
  }));
  expect(forecast(a.slice(0, 4))).toBeUndefined();
  expect(forecast(a)?.daily).toBe(10);
  expect(forecast(a.map((s) => ({ ...s, free: 900 })))).toBeUndefined();
});
