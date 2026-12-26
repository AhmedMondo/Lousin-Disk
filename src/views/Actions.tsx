import { createPortal } from "react-dom";
import { useEffect, useRef, useState } from "react";
import {
  Trash2,
  FolderSearch,
  Search,
  FolderOpen,
  RefreshCw,
  X,
} from "lucide-react";
import { invoke, type Props } from "../api";
import { listen } from "@tauri-apps/api/event";
import type { Row } from "./data";
import { words } from "./Common";

export function Recycle({
  p,
  items,
  done,
}: {
  p: Props;
  items: Row[];
  done: () => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const [pending, setPending] = useState(false),
    [error, setError] = useState("");
  const t = words(p.ar);
  if (
    !p.scan ||
    items.some((r) => r.change === "Deleted" || r.id <= 1 || !r.id)
  )
    return null;
  async function submit() {
    setPending(true);
    setError("");
    try {
      await invoke("recycle", {
        scan: p.scan!.id,
        ids: items.map((r) => r.id),
        ar: p.ar,
      });
      ref.current?.close();
      done();
      p.toast(
        t(
          "Windows finished. Rescan for current sizes.",
          "اكتملت العملية. أعد الفحص لتحديث الأحجام.",
        ),
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setPending(false);
    }
  }
  return (
    <>
      <button
        className="recycle"
        disabled={p.busy || pending || p.scan.status !== "Complete"}
        onClick={() => {
          setError("");
          ref.current?.showModal();
        }}
      >
        <Trash2 size={15} />
        {t("Delete", "حذف")}
      </button>
      {createPortal(
        <dialog
          className="ld-dialog"
          ref={ref}
          onCancel={(e) => {
            if (pending) e.preventDefault();
          }}
        >
          <div>
            <h2>{t("Review before deleting", "المراجعة قبل الحذف")}</h2>
            <p>
              {t(
                "Includes everything inside selected folders. Changed or protected items block the operation. Cancel any Windows prompt offering permanent deletion. Recycled files still occupy disk space.",
                "يشمل الحذف محتويات المجلدات. العناصر المحمية أو التي تغيرت تمنع العملية. ألغِ أي طلب حذف نهائي من ويندوز. تظل الملفات في السلة تشغل مساحة.",
              )}
            </p>
            <div className="ld-preview">
              {items.map((r) => (
                <div key={r.id} dir="ltr" style={{ overflowWrap: "anywhere" }}>
                  {r.path} · {p.fmt(r.bytes)}
                </div>
              ))}
            </div>
            {error && (
              <p role="alert" style={{ color: "var(--red)" }}>
                {error}
              </p>
            )}
            <div className="ld-wrap">
              <button disabled={pending} onClick={() => ref.current?.close()}>
                {t("Cancel", "إلغاء")}
              </button>
              <button className="recycle" disabled={pending} onClick={submit}>
                {pending
                  ? t("Checking…", "جارٍ الفحص…")
                  : t("Move to Recycle Bin", "نقل إلى سلة المحذوفات")}{" "}
                ({items.length})
              </button>
            </div>
          </div>
        </dialog>,
        document.body,
      )}
    </>
  );
}

export function TempLocations({ p }: { p: Props }) {
  const [paths, set] = useState<string[]>([]),
    t = words(p.ar);
  useEffect(() => {
    invoke<string[]>("temporary_locations")
      .then(set)
      .catch((e) => p.toast(String(e)));
  }, [p.toast]);
  return (
    <div className="ld-card">
      <h3>{t("Temporary folders", "المجلدات المؤقتة")}</h3>
      <p className="ld-muted">
        {t(
          "Scan either location. Select items below to review and delete. Close active apps first. Windows may deny access to locked or system files.",
          "افحص أحد المجلدين ثم حدد الملفات وراجعها قبل حذفها. أغلق التطبيقات أولًا. قد يرفض ويندوز الوصول إلى ملفات النظام أو الملفات المستخدمة.",
        )}
      </p>
      {paths.map((path, i) => (
        <div className="ld-row" key={i}>
          <bdi className="ld-clip" title={path}>
            {path}
          </bdi>
          <button
            disabled={p.busy}
            onClick={() => p.start(path, "Temporary Files")}
          >
            <FolderSearch size={16} />
            {t("Scan", "فحص")} {i ? "Windows Temp" : "%TEMP%"}
          </button>
        </div>
      ))}
    </div>
  );
}

type Stats = { count: number; root: string; elapsed: number; errors: number };
type Result = {
  rows: { path: string; id: number; dir: boolean }[];
  more: boolean;
  ms: number;
};
export function QuickFind({ p }: { p: Props }) {
  const ref = useRef<HTMLDialogElement>(null),
    t = words(p.ar);
  const [q, query] = useState(""),
    [stats, set] = useState<Stats>(),
    [result, show] = useState<Result>(),
    [busy, working] = useState(false),
    [error, fail] = useState(""),
    [count, update] = useState(0),
    [rev, bump] = useState(0);
  useEffect(() => {
    const sub = listen<number>("indexed", (e) => update(e.payload));
    return () => {
      sub.then((fn) => fn());
    };
  }, []);
  useEffect(() => {
    let ignore = false;
    const timer = setTimeout(
      () =>
        invoke<{ stats: Stats; result: Result }>("find_names", { q })
          .then((v) => {
            if (!ignore) {
              set(v.stats);
              show(v.result);
            }
          })
          .catch((e) => fail(String(e))),
      40,
    );
    return () => {
      ignore = true;
      clearTimeout(timer);
    };
  }, [rev, q]);
  async function build(root?: string) {
    try {
      fail("");
      const path = root || (await invoke<string | null>("pick"));
      if (!path) return;
      working(true);
      update(0);
      await invoke("index_names", { root: path, options: p.settings });
      bump((n) => n + 1);
    } catch (e) {
      fail(String(e));
    } finally {
      working(false);
    }
  }
  return (
    <>
      <button
        onClick={() => ref.current?.showModal()}
        title={t(
          "Find by name without a disk scan",
          "بحث بالاسم دون تحليل القرص",
        )}
      >
        <FolderSearch size={17} />
        {t("Quick Find", "بحث سريع")}
      </button>
      <dialog className="ld-dialog finder" ref={ref}>
        <div>
          <div className="ld-row">
            <h2>{t("Quick Find", "بحث سريع")}</h2>
            <button onClick={() => ref.current?.close()}>
              <X size={16} />
            </button>
          </div>
          <p>
            {t(
              "Index names once, then search as you type. Refresh after changes. This in-memory list lasts until you exit.",
              "افهرس الأسماء مرة واحدة ثم ابحث أثناء الكتابة. حدّث الفهرس بعد التغييرات. يبقى الفهرس في الذاكرة حتى الخروج.",
            )}
          </p>
          <div className="ld-wrap">
            {p.drives.map((d) => (
              <button
                key={d.root}
                dir="ltr"
                disabled={busy}
                onClick={() => build(d.root)}
              >
                {d.root}
              </button>
            ))}
            <button disabled={busy} onClick={() => build()}>
              {t("Choose folder", "اختر مجلدًا")}
            </button>
            {stats?.root && (
              <button disabled={busy} onClick={() => build(stats.root)}>
                <RefreshCw size={14} />
                {t("Refresh", "تحديث")}
              </button>
            )}
            {busy && (
              <button onClick={() => invoke("cancel_find")}>
                {t("Cancel", "إلغاء")}
              </button>
            )}
          </div>
          {busy ? (
            <p>
              {t("Indexing…", "جارٍ الفهرسة…")} {count.toLocaleString()}
            </p>
          ) : (
            stats?.root && (
              <p className="ld-mini">
                <bdi>{stats.root}</bdi> · {stats.count.toLocaleString()}{" "}
                {t("names", "اسم")} · {(stats.elapsed / 1000).toFixed(2)}s ·{" "}
                {stats.errors} {t("skipped / errors", "أخطاء أو تخطي")}
              </p>
            )
          )}
          {error && <p role="alert">{error}</p>}
          <label className="ld-wrap">
            <Search size={16} />
            <input
              className="ld-grow"
              aria-label="Quick Find query"
              placeholder={t(
                "Type part of a file or folder name",
                "اكتب جزءًا من الاسم",
              )}
              value={q}
              onChange={(e) => query(e.target.value)}
            />
          </label>
          {q && stats?.root && result && (
            <>
              <p className="ld-mini">
                {result.rows.length}
                {result.more ? "+" : ""} {t("matches", "نتيجة")} ·{" "}
                {result.ms.toFixed(2)} ms
              </p>
              <div className="find-list">
                {result.rows.map((r) => (
                  <button
                    key={r.id}
                    title={t("Reveal in Explorer", "إظهار في المستكشف")}
                    onClick={() =>
                      invoke("reveal_name", {
                        id: r.id,
                        expected: r.path,
                      }).catch((e) => fail(String(e)))
                    }
                  >
                    <FolderOpen size={16} />
                    <bdi dir="ltr">{r.path}</bdi>
                  </button>
                ))}
              </div>
            </>
          )}
        </div>
      </dialog>
    </>
  );
}
