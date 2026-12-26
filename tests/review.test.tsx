// @vitest-environment jsdom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, fireEvent, cleanup } from "@testing-library/react";
import { Recycle } from "../src/views/Actions";
import { type Props, formatter } from "../src/api";
import type { Row } from "../src/views/data";
afterEach(cleanup);
const p = {
  scan: { status: "Complete", id: 2 },
  fmt: formatter(true),
  ar: false,
} as Props;
const file = { id: 3, path: "D:\\scratch\\example.tmp", bytes: 128 } as Row;
describe("Recycle review", () => {
  it("shows exact selection before confirmation", () => {
    HTMLDialogElement.prototype.showModal = function () {
      this.setAttribute("open", "");
    };
    HTMLDialogElement.prototype.close = function () {
      this.removeAttribute("open");
    };
    const done = vi.fn();
    const view = render(<Recycle p={p} items={[file]} done={done} />);
    fireEvent.click(view.getByRole("button", { name: "Delete" }));
    expect(view.getByRole("dialog").textContent).toContain(file.path);
    fireEvent.click(view.getByRole("button", { name: "Cancel" }));
    expect(done).not.toHaveBeenCalled();
  });
  it("excludes roots, missing entries and unfinished scans", () => {
    const view = render(
      <Recycle p={p} items={[{ ...file, id: 1 }]} done={vi.fn()} />,
    );
    expect(view.queryByText("Delete")).toBeNull();
    view.rerender(
      <Recycle p={p} items={[{ ...file, change: "Deleted" }]} done={vi.fn()} />,
    );
    expect(view.queryByText("Delete")).toBeNull();
    view.rerender(
      <Recycle
        p={{ ...p, scan: { ...p.scan!, status: "Partial" } }}
        items={[file]}
        done={vi.fn()}
      />,
    );
    expect(
      view.getByRole("button", { name: "Delete" }).hasAttribute("disabled"),
    ).toBe(true);
  });
});
