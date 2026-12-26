import { useState } from "react";
import { Maximize, Minimize } from "lucide-react";
import { type Props } from "../api";
import { Chart, palette } from "./Chart";
import { type Row, label } from "./data";
import { words } from "./Common";

export function MapChart({
  p,
  rows,
  open,
  inspect,
}: {
  p: Props;
  rows: Row[];
  open: (r: Row) => void;
  inspect: (r: Row) => void;
}) {
  const { ar, fmt } = p,
    t = words(ar);
  const [mode, setMode] = useState("treemap"),
    [color, setColor] = useState(
      rows.every((r) => r.category === "Other") ? "item" : "category",
    ),
    [filter, set] = useState(""),
    [full, expand] = useState(false);
  const now = Date.now() / 1000;
  function group(r: Row) {
    const days = (now - r.modified) / 86400;
    switch (color) {
      case "item":
        return r.name;
      case "ext":
        return r.dir ? t("Folders", "مجلدات") : r.ext || "—";
      case "age":
        return !r.modified
          ? "—"
          : days < 30
            ? "<30d"
            : days < 365
              ? "30–365d"
              : ">365d";
      case "date":
        return r.modified
          ? new Date(r.modified * 1000).getFullYear().toString()
          : "—";
      case "size":
        return r.bytes < 1e6
          ? "<1 MB"
          : r.bytes < 1e9
            ? "1 MB – 1 GB"
            : r.bytes < 1e10
              ? "1–10 GB"
              : ">10 GB";
      default:
        return label(r.category, ar);
    }
  }
  const keys = [...new Set(rows.map(group))];
  const visible = rows
    .filter((r) => !filter || filter === group(r))
    .filter((r) => r.bytes > 0);
  const current = mode === "bar" ? visible.slice(0, 15).reverse() : visible;
  const data = current.map((r) => ({
    name: r.name,
    value: r.bytes,
    itemStyle: { color: palette[keys.indexOf(group(r)) % palette.length] },
  }));
  const sections = keys
    .filter((k) => current.some((r) => group(r) === k))
    .map((k) => ({
      name: k,
      children: data.filter((_, i) => group(current[i]) === k),
    }));
  const index: (Row | undefined)[] = [undefined];
  for (const section of sections)
    index.push(undefined, ...current.filter((r) => group(r) === section.name));
  function row(i: number) {
    return mode === "sunburst"
      ? index[i]
      : mode === "treemap"
        ? current[i - 1]
        : current[i];
  }
  const option =
    mode === "treemap"
      ? {
          series: [
            {
              type: "treemap",
              data,
              breadcrumb: { show: false },
              nodeClick: false,
              roam: false,
              left: 0,
              top: 0,
              width: "100%",
              height: "100%",
              visibleMin: 0,
              itemStyle: {
                borderWidth: 1,
                borderColor: "#0b0d12",
                gapWidth: 2,
              },
              label: {
                show: true,
                formatter: (x: { name: string; value: number }) =>
                  x.name + "\n" + fmt(x.value),
                fontWeight: 600,
                color: "#0b0d12",
              },
            },
          ],
        }
      : mode === "bar"
        ? {
            grid: {
              left: 4,
              right: 100,
              top: 2,
              bottom: 2,
              containLabel: true,
            },
            xAxis: { type: "value", show: false },
            yAxis: {
              type: "category",
              data: current.map((r) => r.name),
              axisLabel: { width: 160, overflow: "truncate", color: "#94a3b8" },
            },
            series: [
              {
                type: "bar",
                barMaxWidth: 20,
                data,
                label: {
                  show: true,
                  position: "right",
                  color: "#94a3b8",
                  formatter: (x: { value: number }) => fmt(x.value),
                },
              },
            ],
          }
        : mode === "sunburst"
          ? {
              series: [
                {
                  type: mode,
                  data: sections,
                  nodeClick: false,
                  sort: null,
                  radius: ["18%", "96%"],
                  label: { minAngle: 12, overflow: "truncate", width: 82 },
                  itemStyle: { borderColor: "#10131a" },
                },
              ],
            }
          : {
              series: [
                {
                  type: "pie",
                  radius: ["48%", "89%"],
                  data,
                  label: { show: false },
                },
              ],
            };
  return (
    <section className={"ld-card ld-map " + (full ? "expanded" : "")}>
      <div className="ld-wrap">
        <select
          aria-label={t("View", "العرض")}
          value={mode}
          onChange={(e) => setMode(e.target.value)}
        >
          {Object.entries({
            treemap: t("Treemap", "خريطة شجرية"),
            sunburst: t("Sunburst", "حلقي متدرج"),
            pie: t("Donut", "دائري"),
            bar: t("Bars • 15", "أعمدة • 15"),
          }).map(([k, v]) => (
            <option key={k} value={k}>
              {v}
            </option>
          ))}
        </select>
        <select
          aria-label={t("Color by", "اللون حسب")}
          value={color}
          onChange={(e) => {
            setColor(e.target.value);
            set("");
          }}
        >
          {Object.entries({
            item: t("Item", "العنصر"),
            category: t("Category", "الفئة"),
            ext: t("Extension", "الامتداد"),
            age: t("Age", "العمر"),
            size: t("Size", "الحجم"),
            date: t("Year modified", "سنة التعديل"),
          }).map(([k, v]) => (
            <option key={k} value={k}>
              {v}
            </option>
          ))}
        </select>
        <span className="ld-mini ld-grow">
          {t(
            "Current page • select a folder to zoom in",
            "الصفحة الحالية • اختر مجلدًا للتكبير",
          )}
        </span>
        <button
          title={t("Expand / restore", "تكبير / استعادة")}
          onClick={() => expand(!full)}
        >
          {full ? <Minimize /> : <Maximize />}
        </button>
      </div>
      <Chart
        height={full ? "calc(100vh - 180px)" : 360}
        label={t("Storage map", "خريطة التخزين")}
        option={{ ...option, tooltip: { valueFormatter: fmt } }}
        onPick={(i) => {
          const r = row(i);
          if (r) open(r);
        }}
        onMenu={(i) => {
          const r = row(i);
          if (r) inspect(r);
        }}
      />
      <div className="ld-wrap ld-legend">
        {keys.map((k, i) => (
          <button
            key={k}
            aria-pressed={k === filter}
            onClick={() => set(filter === k ? "" : k)}
          >
            <i style={{ background: palette[i % palette.length] }} />
            {k}
          </button>
        ))}
      </div>
    </section>
  );
}
