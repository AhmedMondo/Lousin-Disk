import { createPortal } from "react-dom";
import { Recycle } from "./Actions";
import { useEffect, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  ArrowDown,
  ArrowUp,
  ChevronLeft,
  ChevronRight,
  Copy,
  File,
  Folder,
  FolderOpen,
  MoreHorizontal,
  X,
  ScanLine,
  Ban,
} from "lucide-react";
import type { Props } from "../api";
import { Empty, words, date, Loading, pct } from "./Common";
import { type Request, type Row, useData, copy, reveal, label } from "./data";
import { MapChart } from "./MapChart";

export function Inspect({
  p,
  r,
  close,
}: {
  p: Props;
  r: Row;
  close: () => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const { ar, fmt, settings, save, toast } = p,
    t = words(ar);
  const [category, setCategory] = useState(r.category);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return createPortal(
    <dialog
      ref={ref}
      className="ld-dialog"
      onClose={close}
      onClick={(e) => {
        if (e.target === e.currentTarget) close();
      }}
    >
      <div>
        <div className="ld-row">
          <h3 className="ld-clip">{r.name}</h3>
          <button className="ld-icon" onClick={close}>
            <X />
          </button>
        </div>
        <p dir="ltr">{r.path}</p>
        <div className="ld-wrap">
          <Recycle p={p} items={[r]} done={close} />
          <button onClick={() => copy(p, r.path)}>
            <Copy />
            {t("Path", "المسار")}
          </button>
          <button onClick={() => copy(p, r.name)}>
            <Copy />
            {t("Name", "الاسم")}
          </button>
          {r.change !== "Deleted" && (
            <button onClick={() => reveal(p, r)}>
              <FolderOpen />
              {t("Reveal in Explorer", "عرض في المستكشف")}
            </button>
          )}
          {Boolean(r.dir) && (
            <button
              disabled={p.busy}
              onClick={() => {
                p.start(r.path);
                close();
              }}
            >
              <ScanLine />
              {t("Rescan", "فحص")}
            </button>
          )}
          <button
            onClick={() => {
              save({
                exclusions: (settings.exclusions + "\n" + r.path).trim(),
              });
              toast(
                t("Excluded from future scans", "مستبعد من الفحوصات المقبلة"),
              );
              close();
            }}
          >
            <Ban />
            {t("Exclude", "استبعاد")}
          </button>
        </div>
        <dl>
          {[
            [t("Logical size", "الحجم المنطقي"), fmt(r.bytes)],
            [
              t("On disk", "على القرص"),
              r.allocated == null ? "—" : fmt(r.allocated),
            ],
            [t("Owner", "المالك"), r.owner],
            [t("Category", "التصنيف"), label(r.category, ar)],
            [t("Type", "النوع"), label(r.kind, ar)],
            [t("Component", "المكوّن"), label(r.part, ar)],
            [t("Modified", "معدّل"), date(r.modified, ar, true)],
            [t("Created", "تاريخ الإنشاء"), date(r.created, ar, true)],
            [t("Attributes", "السمات"), "0x" + (r.attrs ?? 0).toString(16)],
            [t("Confidence", "الثقة"), r.confidence + "%"],
            [t("Evidence", "الدليل"), r.reason],
            [t("Risk", "المخاطر"), label(r.risk, ar)],
            [t("Guidance", "الإرشادات"), r.advice],
            ["BLAKE3", r.hash],
          ]
            .filter(([, v]) => v)
            .map(([k, v]) => (
              <div key={k}>
                <dt>{k}</dt>
                <dd>{v}</dd>
              </div>
            ))}
        </dl>
        <div className="ld-wrap">
          <input
            value={category || ""}
            onChange={(e) => setCategory(e.target.value)}
            aria-label={t("Category", "الفئة")}
          />
          <button
            disabled={!category?.trim() || /[=\r\n]/.test(category)}
            onClick={() => {
              save({
                rules: (
                  r.path +
                  "=" +
                  category.trim() +
                  "\n" +
                  settings.rules
                ).trim(),
              });
              toast(t("Rule saved for next scan", "تم الحفظ للفحص التالي"));
              close();
            }}
          >
            {t("Reclassify on next scan", "تعديل التصنيف للفحص التالي")}
          </button>
        </div>
      </div>
    </dialog>,
    document.body,
  );
}

export function Table({
  p,
  req,
  drill,
  map = false,
  review = false,
}: {
  p: Props;
  req: Request;
  drill: (r: Row) => void;
  map?: boolean;
  review?: boolean;
}) {
  const { ar, fmt, scan: s } = p,
    t = words(ar);
  const [offset, page] = useState(0),
    [sort, order] = useState(req.sort || "bytes"),
    [asc, direction] = useState(false);
  const [selected, pick] = useState<Row[]>([]),
    [inspect, show] = useState<Row>(),
    [preview, confirm] = useState(false);
  const group = req.view === "groups",
    dup = req.view === "duplicates",
    issues = req.view === "errors",
    delta = ["growth", "changes"].includes(req.view);
  const limit = 250;
  const { data, rows, error } = useData(p, {
    ...req,
    sort,
    asc,
    offset,
    limit,
  });
  const el = useRef<HTMLDivElement>(null);
  const virtual = useVirtualizer({
    count: rows.length,
    getScrollElement: () => el.current,
    estimateSize: () => 53,
    overscan: 6,
  });
  const jump = (n: number) => {
    page(n);
    pick([]);
    if (el.current) el.current.scrollTop = 0;
  };
  const active = (r: Row) => selected.some((v) => v.id === r.id);
  function choose(r: Row) {
    if (
      req.hash &&
      !active(r) &&
      selected.length >= rows.length - 1 &&
      !data?.more &&
      !offset
    ) {
      p.toast(t("Keep at least one copy", "احتفظ بنسخة واحدة"));
      return;
    }
    pick(active(r) ? selected.filter((v) => v.id !== r.id) : [...selected, r]);
  }
  function open(r: Row) {
    if (group || dup || (!delta && r.dir)) drill(r);
    else show(r);
  }
  const columns = [
    ["name", t("Name", "الاسم")],
    ["bytes", dup ? t("Potential", "المحتمل") : t("Logical", "المنطقي")],
    ...(delta
      ? [["delta", t("Change", "الفرق")]]
      : group || dup
        ? [["count", t("Files", "الملفات")]]
        : [["allocated", t("On disk", "على القرص")]]),
    ["category", review ? t("Risk", "المخاطر") : t("Category", "التصنيف")],
    ["modified", t("Modified", "آخر تعديل")],
  ];
  if (error) return <Empty ar={ar} error={error} />;
  if (!data) return <Loading />;
  if (!rows.length && !offset) return <Empty ar={ar} />;
  return (
    <>
      {map && <MapChart p={p} rows={rows} open={open} inspect={show} />}
      <section className="ld-card ld-results">
        {p.page === "Temporary Files" && (
          <div className="ld-wrap ld-pad">
            <button
              disabled={p.busy}
              onClick={() =>
                pick(
                  rows.filter(
                    (r) =>
                      r.modified > 0 &&
                      r.modified < Date.now() / 1000 - 7 * 86400 &&
                      r.change !== "Deleted" &&
                      !r.dir &&
                      /\.(tmp|temp|log|cache)$/i.test(r.name),
                  ),
                )
              }
            >
              {t(
                "Select temp files older than 7 days on this page",
                "حدد المؤقتات الأقدم من ٧ أيام في الصفحة",
              )}
            </button>
          </div>
        )}
        {!!selected.length && (
          <div className="ld-wrap ld-pad">
            <strong>
              {selected.length} ·{" "}
              {fmt(selected.reduce((n, r) => n + r.bytes, 0))}
            </strong>
            <button
              onClick={() => copy(p, selected.map((r) => r.path).join("\r\n"))}
            >
              <Copy />
              {t("Copy list", "نسخ القائمة")}
            </button>
            <Recycle
              p={p}
              items={selected}
              done={() => {
                pick([]);
                confirm(false);
              }}
            />
            <button onClick={() => confirm(!preview)}>
              {t("Dry run", "معاينة")}
            </button>
            <button
              onClick={() => {
                pick([]);
                confirm(false);
              }}
            >
              <X />
              {t("Clear", "إلغاء")}
            </button>
          </div>
        )}
        {!!selected.length && preview && (
          <div className="ld-preview">
            <b>
              {t(
                "This preview makes no changes. Check each path before choosing Delete. Nested totals may overlap.",
                "لن تتغير الملفات. قد تتداخل أحجام المجلدات. راجع كل عنصر في المستكشف.",
              )}
            </b>
            {selected.map((r) => (
              <button key={r.path} onClick={() => show(r)}>
                <bdi>{r.path}</bdi> · {label(r.risk, ar)} · {r.advice}
              </button>
            ))}
          </div>
        )}
        {req.hash && rows.length > 1 && (
          <div className="ld-wrap ld-pad">
            <span>{t("Compare • keep", "مقارنة • الاحتفاظ بـ")}</span>
            {[t("Newest", "الأحدث"), t("Oldest", "الأقدم")].map((text, i) => (
              <button
                key={text}
                disabled={data.more || !!offset}
                onClick={() => {
                  const keep = rows.reduce((a, b) =>
                    (i ? a.modified < b.modified : a.modified > b.modified)
                      ? a
                      : b,
                  );
                  pick(rows.filter((r) => r !== keep));
                  confirm(true);
                }}
              >
                {text}
              </button>
            ))}
            <span className="ld-mini">
              {t(
                "Review only • no automatic deletion",
                "للمراجعة فقط • لا يوجد حذف تلقائي",
              )}
            </span>
          </div>
        )}
        <div className="ld-x">
          <div className="ld-min">
            {!issues && (
              <div className="ld-tr ld-th">
                {columns.map(([k, title]) => (
                  <button
                    key={k}
                    disabled={dup || (review && k === "category")}
                    onClick={() => {
                      jump(0);
                      order(k);
                      direction(k === sort ? !asc : k === "name");
                    }}
                  >
                    {title}
                    {sort === k && (asc ? <ArrowUp /> : <ArrowDown />)}
                  </button>
                ))}
              </div>
            )}
            <div
              ref={el}
              style={{
                height: Math.min(rows.length * 53, 510) + "px",
                overflowY: "auto",
                resize: rows.length > 2 ? "vertical" : "none",
                minHeight: rows.length ? 53 : 0,
              }}
            >
              <div
                style={{ height: virtual.getTotalSize(), position: "relative" }}
              >
                {virtual.getVirtualItems().map((v) => {
                  const r = rows[v.index],
                    style = {
                      position: "absolute" as const,
                      top: v.start,
                      width: "100%",
                      height: 53,
                    };
                  if (issues)
                    return (
                      <button
                        key={v.key}
                        style={style}
                        className="ld-issue"
                        onClick={() => copy(p, r.path)}
                      >
                        <span dir="ltr">{r.path}</span>
                        <small>{r.message}</small>
                      </button>
                    );
                  return (
                    <div
                      key={v.key}
                      style={style}
                      className={"ld-tr " + (active(r) ? "picked" : "")}
                      onContextMenu={(e) => {
                        e.preventDefault();
                        if (group || dup) open(r);
                        else show(r);
                      }}
                    >
                      <div>
                        {!group && !dup && r.change !== "Deleted" && (
                          <input
                            type="checkbox"
                            checked={active(r)}
                            aria-label={r.name}
                            onChange={() => choose(r)}
                          />
                        )}
                        <button
                          className="ld-item"
                          onClick={() => open(r)}
                          title={review ? r.advice : r.path}
                        >
                          {r.dir || group || dup ? <Folder /> : <File />}
                          <span>
                            <bdi className="ld-clip">
                              {dup
                                ? r.path?.split("\\").pop() || r.name
                                : group && req.group !== "owner"
                                  ? label(r.name, ar)
                                  : r.name}
                            </bdi>
                            <small className="ld-clip" dir="ltr">
                              {dup
                                ? "BLAKE3 • " + r.hash
                                : group
                                  ? r.reason
                                  : review
                                    ? r.advice
                                    : r.path}
                            </small>
                          </span>
                        </button>
                      </div>
                      <div>
                        <bdi>{fmt(r.bytes)}</bdi>
                        <small>{pct(r.bytes, s!.bytes)}</small>
                      </div>
                      <div>
                        {delta ? (
                          <>
                            <bdi>
                              {(r.delta || 0) > 0 ? "+" : ""}
                              {fmt(r.delta || 0)}
                            </bdi>
                            <small>{label(r.change || "", ar)}</small>
                          </>
                        ) : group || dup ? (
                          r.count?.toLocaleString()
                        ) : (
                          <bdi>
                            {r.allocated == null ? "—" : fmt(r.allocated)}
                          </bdi>
                        )}
                      </div>
                      <div className={review ? "ld-risk " + r.risk : ""}>
                        <span className="ld-clip">
                          {review
                            ? label(r.risk, ar)
                            : dup
                              ? "BLAKE3"
                              : label(r.category, ar)}
                        </span>
                      </div>
                      <div>{date(r.modified, ar)}</div>
                      <button
                        className="ld-icon"
                        title={t("Details", "تفاصيل")}
                        onClick={() => (group || dup ? open(r) : show(r))}
                      >
                        {group || dup ? <ChevronRight /> : <MoreHorizontal />}
                      </button>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        </div>
        <footer className="ld-row">
          <span>
            {offset + 1} – {offset + rows.length}
            {data.more ? " +" : ""}
          </span>
          <div className="ld-wrap">
            <button disabled={!offset} onClick={() => jump(offset - limit)}>
              <ChevronLeft />
              {t("Previous", "السابق")}
            </button>
            <button disabled={!data.more} onClick={() => jump(offset + limit)}>
              {t("Next", "التالي")}
              <ChevronRight />
            </button>
          </div>
        </footer>
      </section>
      {inspect && <Inspect p={p} r={inspect} close={() => show(undefined)} />}
    </>
  );
}
