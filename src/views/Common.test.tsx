// @vitest-environment jsdom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, fireEvent, cleanup } from "@testing-library/react";
import { Volumes, series, pct } from "./Common";
import { formatter, defaults, type Props, type Scan } from "../api";

afterEach(cleanup);

function props(): Props {
  return {
    ar: false,
    page: "My Drives",
    settings: defaults,
    drives: [
      {
        root: "X:\\",
        label: "Test volume",
        fs: "NTFS",
        total: 2000,
        free: 110,
      },
    ],
    scans: [],
    scan: undefined,
    busy: false,
    start: vi.fn(),
    go: vi.fn(),
    select: vi.fn(),
    save: vi.fn(),
    toast: vi.fn(),
    fmt: formatter(false),
    refresh: 0,
    search: "",
    setSearch: vi.fn(),
  };
}

describe("Volume browser", () => {
  it("passes the actual drive root when selected", () => {
    const p = props();
    const { getByRole } = render(<Volumes p={p} />);
    fireEvent.click(getByRole("button", { name: "Scan drive" }));
    expect(p.start).toHaveBeenCalledWith("X:\\");
  });
  it("blocks duplicate scan starts in Arabic", () => {
    const p = { ...props(), ar: true, busy: true };
    const { getByRole } = render(<Volumes p={p} />);
    fireEvent.click(getByRole("button", { name: "فحص القرص" }));
    expect(p.start).not.toHaveBeenCalled();
  });
  it("handles unknown capacities", () => expect(pct(0, 0)).toBe("—"));
  it("compares only completed snapshots of the same location in chronological order", () => {
    const p = props();
    const s: Scan = {
      id: 1,
      root: "X:\\",
      started: 5,
      status: "Complete",
      files: 2,
      folders: 1,
      bytes: 5,
      errors: 0,
      total: 100,
      free: 45,
    };
    p.scan = s;
    p.scans = [
      s,
      { ...s, id: 2, started: 3 },
      { ...s, id: 3, status: "Partial" },
      { ...s, id: 4, root: "Z:\\" },
    ];
    expect(series(p).map((x) => x.id)).toEqual([2, 1]);
  });
});
