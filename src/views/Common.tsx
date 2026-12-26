import { Trend } from "./Trend";
import {
  ArrowUpRight,
  CircleAlert,
  Database,
  Download,
  HardDrive,
  History,
  Search,
  ScanLine,
  Check,
  TriangleAlert,
} from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import type { Props, Scan } from "../api";
import type { ReactNode } from "react";
import { Chart } from "./Chart";

export function words(ar: boolean) {
  return (en: string, arabic: string) => (ar ? arabic : en);
}
export function date(seconds: number, ar: boolean, withTime = false) {
  return seconds
    ? new Date(seconds * 1000).toLocaleString(ar ? "ar-EG" : "en-GB", {
        dateStyle: "medium",
        timeStyle: withTime ? "short" : undefined,
      })
    : "—";
}
export function pct(value: number, total: number) {
  return total > 0
    ? ((value * 100) / total).toLocaleString("en", {
        maximumFractionDigits: 1,
      }) + "%"
    : "—";
}
export function Card({
  title,
  action,
  children,
  extra = "",
}: {
  title: ReactNode;
  action?: ReactNode;
  children: ReactNode;
  extra?: string;
}) {
  return (
    <section className={"ld-card " + extra}>
      <header>
        <h3>{title}</h3>
        {action}
      </header>
      {children}
    </section>
  );
}

export function Empty({
  ar,
  error,
  children,
}: {
  ar: boolean;
  error?: string;
  children?: ReactNode;
}) {
  const t = words(ar);
  return (
    <div className="ld-empty">
      {error ? <CircleAlert size={24} /> : <Search size={24} />}
      {error ||
        children ||
        t("No results in this snapshot", "لا توجد نتائج في هذا الفحص")}
    </div>
  );
}

export function Loading() {
  return (
    <div className="ld-loading" aria-busy>
      {Array.from({ length: 5 }, (_, i) => (
        <div key={i} />
      ))}
    </div>
  );
}
export function Volumes({
  p,
  compact = false,
}: {
  p: Props;
  compact?: boolean;
}) {
  const { ar, drives, busy, start, fmt, go } = p,
    t = words(ar);
  if (!drives.length)
    return (
      <Empty ar={ar}>
        {t(
          "No drives detected. Select a folder to scan.",
          "لم يتم العثور على أقراص. اختر مجلدًا للفحص.",
        )}
      </Empty>
    );
  return (
    <div className={compact ? "ld-volumes" : "ld-drives"}>
      {drives.map((d) => {
        const used = d.total - d.free,
          low = d.total > 0 && d.free < (d.total * p.settings.alert) / 100;
        return (
          <div key={d.root} className={"ld-volume " + (low ? "low" : "")}>
            <span className="ld-ico">
              <HardDrive size={19} />
            </span>
            <div className="ld-grow">
              <div className="ld-row">
                <bdi className="ld-clip">
                  {d.label || t("Volume", "قرص")} ({d.root})
                </bdi>
                <span className="ld-muted">
                  {compact ? pct(used, d.total) : d.fs}
                </span>
              </div>
              <div className="ld-meter">
                <i style={{ width: pct(used, d.total) }} />
              </div>
              <div className="ld-row ld-mini">
                <span>
                  {low && <TriangleAlert size={13} />} {fmt(d.free)}{" "}
                  {t("free", "متاحة")}
                </span>
                <span>{fmt(d.total)}</span>
              </div>
            </div>
            {!compact && (
              <div className="ld-row ld-break">
                <span>
                  {fmt(used)} · {pct(used, d.total)} {t("used", "مستخدمة")}
                </span>
                <button
                  disabled={busy}
                  className="ld-secondary"
                  onClick={() => start(d.root)}
                >
                  <ScanLine />
                  {t("Scan drive", "فحص القرص")}
                </button>
              </div>
            )}
            {compact && (
              <button
                className="ld-icon"
                title={t("Scan drive", "فحص القرص")}
                disabled={busy}
                onClick={() => start(d.root)}
              >
                <ScanLine />
              </button>
            )}
          </div>
        );
      })}
      {compact && (
        <button className="ld-link" onClick={() => go("My Drives")}>
          {t("View drives", "عرض الأقراص")} <ArrowUpRight />
        </button>
      )}
    </div>
  );
}

export function NoScan({ p }: { p: Props }) {
  const t = words(p.ar);
  return (
    <section className="ld-card ld-start">
      <div className="ld-ico">
        <Database size={25} />
      </div>
      <div className="ld-grow">
        <h3>{t("Understand your storage.", "افهم مساحة التخزين لديك.")}</h3>
        <div className="ld-muted">
          {t(
            "Choose a folder or scan a drive. Analysis stays on this device.",
            "اختر مجلدًا أو افحص قرصًا. يبقى التحليل على هذا الجهاز.",
          )}
        </div>
      </div>
      <button
        className="ld-primary"
        disabled={p.busy}
        onClick={() => p.start()}
      >
        <ScanLine />
        {t("Choose folder", "اختيار مجلد")}
      </button>
    </section>
  );
}

export function series(p: Props) {
  return p.scans
    .filter((s) => s.root === p.scan?.root && s.status === "Complete")
    .sort((a, b) => a.started - b.started);
}

export function Timeline({ p }: { p: Props }) {
  const { ar, fmt } = p,
    t = words(ar),
    data = series(p);
  return (
    <Card
      title={
        <>
          <History />
          {t("Storage history", "سجل التخزين")}
        </>
      }
      action={<bdi className="ld-clip ld-mini">{p.scan?.root}</bdi>}
    >
      <Trend p={p} data={data} />
      {data.length < 2 ? (
        <Empty ar={ar}>
          {t(
            "Complete two scans of this location to see changes.",
            "أكمل فحصين لهذا الموقع لعرض التغييرات.",
          )}
        </Empty>
      ) : (
        <Chart
          height={196}
          label={t("Storage over time", "التخزين بمرور الوقت")}
          option={{
            tooltip: { trigger: "axis", valueFormatter: (n: number) => fmt(n) },
            legend: {
              top: 0,
              textStyle: { color: "#94a3b8" },
              icon: "circle",
              itemWidth: 8,
              itemHeight: 8,
            },
            grid: {
              left: 4,
              right: 18,
              bottom: 4,
              top: 38,
              containLabel: true,
            },
            xAxis: {
              type: "category",
              data: data.map((s) => date(s.started, ar, true)),
              axisLabel: { color: "#94a3b8", hideOverlap: true },
              boundaryGap: false,
            },
            yAxis: {
              type: "value",
              axisLabel: { formatter: fmt, color: "#94a3b8" },
              splitNumber: 4,
              splitLine: { lineStyle: { color: "#94a3b827" } },
            },
            series: [
              {
                type: "line",
                name: t("Analyzed", "تم تحليله"),
                data: data.map((s) => s.bytes),
                areaStyle: { opacity: 0.12 },
              },
              {
                type: "line",
                name: t("Volume used", "المستخدم بالقرص"),
                data: data.map((s) => (s.total ? s.total - s.free : null)),
              },
            ],
          }}
          onPick={(i) => p.select(data[i].id)}
        />
      )}
    </Card>
  );
}
export function ScanList({
  p,
  reports = false,
}: {
  p: Props;
  reports?: boolean;
}) {
  const { ar, fmt, scans, scan, select, toast } = p,
    t = words(ar);
  async function exportCsv(s: Scan) {
    try {
      const result = await invoke<string | null>("report", { scan: s.id });
      toast(result || t("Report saved", "تم حفظ التقرير"));
    } catch (e) {
      toast(String(e));
    }
  }
  return (
    <>
      {scan && !reports && <Timeline p={p} />}
      <Card
        title={
          reports
            ? t("Export snapshot • CSV", "تصدير الفحص • CSV")
            : t("Local snapshots", "الفحوصات المحلية")
        }
        action={<span className="ld-mini">{scans.length}</span>}
      >
        {reports && (
          <p className="ld-muted">
            {t(
              "Reports contain local paths. Review them before sharing.",
              "تحتوي التقارير على مسارات محلية. راجعها قبل المشاركة.",
            )}
          </p>
        )}
        {!scans.length && <NoScan p={p} />}
        {scans.map((s) => (
          <div
            key={s.id}
            className={"ld-scan ld-row " + (scan?.id === s.id ? "picked" : "")}
          >
            <button
              className="ld-grow"
              onClick={() => {
                select(s.id);
                p.go("Dashboard");
              }}
            >
              <bdi dir="ltr" className="ld-clip">
                {s.root}
              </bdi>
              <span className="ld-mini">
                {date(s.started, ar, true)} · {s.status} ·{" "}
                {s.files.toLocaleString()} {t("files", "ملفات")} · {s.errors}{" "}
                {t("issues", "مشاكل")}
              </span>
            </button>
            <bdi>{fmt(s.bytes)}</bdi>
            {scan?.id === s.id && <Check size={15} />}
            <button className="ld-secondary" onClick={() => exportCsv(s)}>
              <Download />
              CSV
            </button>
            {!reports && (
              <button
                className="ld-icon"
                title={t("Scan again", "إعادة الفحص")}
                disabled={p.busy}
                onClick={() => p.start(s.root)}
              >
                <ScanLine />
              </button>
            )}
          </div>
        ))}
      </Card>
    </>
  );
}
