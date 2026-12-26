import { useState } from "react";
import {
  ArrowUpRight,
  ChevronRight,
  Files,
  Folder,
  Layers3,
  ShieldCheck,
  TriangleAlert,
} from "lucide-react";
import { type Props } from "../api";
import { title } from "../nav";
import {
  Card,
  Empty,
  Loading,
  NoScan,
  Timeline,
  Volumes,
  date,
  pct,
  words,
} from "./Common";
import { Chart, palette } from "./Chart";
import { label, reveal, useData, type Request } from "./data";

function Distribution({ p }: { p: Props }) {
  const { fmt, ar, scan } = p,
    t = words(ar);
  const [types, setTypes] = useState(false);
  const { rows, data, error } = useData(p, {
    view: "groups",
    group: types ? "kind" : "category",
    limit: 200,
  });
  const [focus, focusNow] = useState(-1);
  function open(i: number) {
    const name = rows[i]?.name;
    if (!name) return;
    p.setSearch(
      (types ? "kind:" : "category:") + '"' + name.replaceAll('"', "") + '"',
    );
    p.go("File Explorer");
  }
  return (
    <Card
      title={
        <>
          <Layers3 />
          {t("Space by", "المساحة حسب")}
        </>
      }
      action={
        <div className="ld-switch">
          <button
            aria-pressed={!types}
            onClick={() => {
              setTypes(false);
              focusNow(-1);
            }}
          >
            {t("Ownership", "الملكية")}
          </button>
          <button
            aria-pressed={types}
            onClick={() => {
              setTypes(true);
              focusNow(-1);
            }}
          >
            {t("File type", "النوع")}
          </button>
        </div>
      }
    >
      {error ? (
        <Empty ar={ar} error={error} />
      ) : !data ? (
        <Loading />
      ) : !rows.length ? (
        <Empty ar={ar} />
      ) : (
        <div className="ld-dist">
          <div className="ld-ring">
            <Chart
              height={228}
              label={t("Storage distribution", "توزيع التخزين")}
              onPick={open}
              option={{
                tooltip: { valueFormatter: fmt },
                series: [
                  {
                    type: "pie",
                    radius: ["66%", "87%"],
                    padAngle: 1.8,
                    avoidLabelOverlap: false,
                    itemStyle: { borderRadius: 3 },
                    label: { show: false },
                    data: rows.map((r, i) => ({
                      name: label(r.name, ar),
                      value: r.bytes,
                      itemStyle: {
                        opacity: focus < 0 || focus === i ? 1 : 0.28,
                      },
                    })),
                  },
                ],
              }}
            />
            <div>
              <bdi>{fmt(rows[focus]?.bytes ?? scan!.bytes)}</bdi>
              <span>
                {focus < 0
                  ? t("Analyzed", "تم تحليله")
                  : label(rows[focus]?.name, ar)}
              </span>
            </div>
          </div>
          <div className="ld-key">
            {rows.map((r, i) => (
              <button
                key={i}
                onMouseEnter={() => focusNow(i)}
                onMouseLeave={() => focusNow(-1)}
                onClick={() => open(i)}
              >
                <i style={{ background: palette[i % palette.length] }} />
                <span className="ld-clip">{label(r.name, ar)}</span>
                <bdi>{fmt(r.bytes)}</bdi>
                <small>{pct(r.bytes, scan!.bytes)}</small>
              </button>
            ))}
          </div>
        </div>
      )}
    </Card>
  );
}

function Ranked({ p, page, req }: { p: Props; page: string; req: Request }) {
  const { ar, fmt, go } = p;
  const { data, error, rows } = useData(p, { ...req, limit: 10 });
  const list =
    req.view === "growth" ? rows.filter((r) => (r.delta || 0) > 0) : rows;
  const size = (i: number) => list[i]?.delta ?? list[i]?.bytes;
  return (
    <Card
      title={title(page, ar)}
      action={
        <button
          className="ld-icon"
          title={title(page, ar)}
          onClick={() => go(page)}
        >
          <ArrowUpRight />
        </button>
      }
    >
      {error ? (
        <Empty ar={ar} error={error} />
      ) : !data ? (
        <Loading />
      ) : !list.length ? (
        <Empty ar={ar} />
      ) : (
        <div className="ld-rank">
          {list.map((r, i) => (
            <button
              key={i}
              title={r.path}
              onClick={() => {
                if (req.group) {
                  p.setSearch('owner:"' + r.name.replaceAll('"', "") + '"');
                  go("File Explorer");
                } else reveal(p, r);
              }}
            >
              <span className="ld-clip">
                <bdi>{r.name}</bdi>
              </span>
              <span className="ld-meter">
                <i
                  style={{
                    width: pct(size(i), size(0)),
                    background:
                      palette[
                        req.category === "Games"
                          ? 1
                          : req.category === "Projects"
                            ? 2
                            : 0
                      ],
                  }}
                />
              </span>
              <bdi>
                {r.delta ? "+" : ""}
                {fmt(size(i))}
              </bdi>
            </button>
          ))}
        </div>
      )}
    </Card>
  );
}

export default function Dashboard({ p }: { p: Props }) {
  const { ar, fmt, drives, scan: s, go } = p,
    t = words(ar);
  const total = drives.reduce((n, d) => n + d.total, 0),
    free = drives.reduce((n, d) => n + d.free, 0);
  const { data, error } = useData(p, { view: "summary" });
  const previous = p.scans.find(
    (x) =>
      x.root === s?.root && x.started < s.started && x.status === "Complete",
  );
  return (
    <>
      <div className="ld-stats">
        {[
          [
            t("Total capacity", "السعة الإجمالية"),
            fmt(total),
            t("All detected drives", "كل الأقراص"),
          ],
          [t("Used", "المستخدمة"), fmt(total - free), pct(total - free, total)],
          [t("Available", "المتاحة"), fmt(free), pct(free, total)],
          [
            t("Cleanup review", "مراجعة التنظيف"),
            data ? fmt(data.potential ?? 0) : "—",
            error || t("Snapshot estimate", "تقدير الفحص"),
          ],
        ].map(([key, v, sub]) => (
          <div key={key}>
            <div className="ld-muted">{key}</div>
            <bdi>{v}</bdi>
            <small className="ld-clip" title={sub}>
              {sub}
            </small>
          </div>
        ))}
      </div>
      {!s ? (
        <>
          <NoScan p={p} />
          <Volumes p={p} />
        </>
      ) : (
        <>
          <div className="ld-row ld-summary">
            <bdi className="ld-clip" dir="ltr">
              {s.root}
            </bdi>
            <span>{date(s.started, ar, true)}</span>
            <span>
              <Files />
              {s.files.toLocaleString()}
            </span>
            <span>
              <Folder />
              {s.folders.toLocaleString()}
            </span>
            {!!s.errors && (
              <button className="ld-link" onClick={() => go("File Explorer")}>
                <TriangleAlert />
                {s.errors} {t("issues", "مشاكل")}
              </button>
            )}
          </div>
          <div className="ld-grid ld-top">
            <Distribution p={p} />
            <Card title={t("Drive utilization", "استخدام الأقراص")}>
              <Volumes p={p} compact />
            </Card>
          </div>
          <button
            className="ld-hint"
            onClick={() => go("Storage Recommendations")}
          >
            <ShieldCheck />
            <span className="ld-grow">
              {t(
                "Review potential savings, risk and file locations before taking action.",
                "راجع التوفير المحتمل والمخاطر ومواقع الملفات قبل اتخاذ أي إجراء.",
              )}
            </span>
            <ChevronRight />
          </button>
          <div className="ld-grid">
            <Ranked p={p} page="Largest Files" req={{ view: "files" }} />
            {["Games", "Programs", "Projects"].map((category, i) => (
              <Ranked
                key={category}
                p={p}
                page={
                  ["Games", "Installed Applications", "Developer Projects"][i]
                }
                req={{ view: "groups", group: "owner", category }}
              />
            ))}
            <Timeline p={p} />
            {previous && (
              <Ranked
                p={p}
                page="Storage Changes"
                req={{ view: "growth", before: previous.id, sort: "delta" }}
              />
            )}
          </div>
        </>
      )}
    </>
  );
}
