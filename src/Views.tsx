import { TempLocations } from "./views/Actions";
import { useEffect, useState } from "react";
import {
  ArrowLeft,
  ArrowRight,
  ChevronRight,
  SearchCheck,
  ShieldCheck,
  Trash2,
  TriangleAlert,
} from "lucide-react";
import { type Props, invoke } from "./api";
import { title } from "./nav";
import { type Row, type Request, system, useData } from "./views/data";
import {
  NoScan,
  ScanList,
  Volumes,
  words,
  date,
  pct,
  series,
} from "./views/Common";
import { Table } from "./views/Table";
import Dashboard from "./views/Dashboard";
import "./views.css";

const configs: Record<string, Request> = {
  "Storage Map": { view: "children", parent: 1 },
  "Largest Files": { view: "files" },
  "Largest Folders": { view: "folders" },
  "File Extensions": { view: "groups", group: "ext" },
  "Duplicate Finder": { view: "duplicates" },
  "Old & Forgotten Files": { view: "old" },
  Games: { view: "groups", group: "owner", category: "Games" },
  "Installed Applications": {
    view: "groups",
    group: "owner",
    category: "Programs",
  },
  "Developer Projects": {
    view: "groups",
    group: "owner",
    category: "Projects",
  },
  "Media Library": {
    view: "groups",
    group: "kind",
    q: "kind:Videos OR kind:Images OR kind:Audio",
  },
  "Cloud Storage": { view: "files", category: "Cloud" },
  "Virtual Machines": { view: "files", category: "Virtual Machines" },
  "System Storage": { view: "groups", group: "part", category: "System" },
  "Temporary Files": { view: "files", q: "part:Temp OR ext:tmp" },
  Downloads: { view: "files", q: "part:Downloads OR path:*\\Downloads\\*" },
  "Cleanup Center": { view: "cleanup" },
  "Storage Recommendations": { view: "cleanup", q: "modified:>30d" },
};

function HashForm({ p, done }: { p: Props; done: () => void }) {
  const { ar, settings: s } = p,
    t = words(ar);
  const [running, busy] = useState(false);
  async function run(f: FormData) {
    busy(true);
    try {
      const req = {
        min: Number(f.get("min")),
        max: Number(f.get("max")),
        path: f.get("path"),
        exclude: f.get("exclude"),
        q: f.get("q"),
        sameName: f.has("name"),
        verify: f.has("verify"),
      };
      await invoke("duplicates", { scan: p.scan?.id, req });
      p.toast(t("Comparison complete", "اكتملت المقارنة"));
      done();
    } catch (e) {
      p.toast(String(e));
    } finally {
      busy(false);
    }
  }
  return (
    <form
      className="ld-card ld-hash"
      onSubmit={(e) => {
        e.preventDefault();
        run(new FormData(e.currentTarget));
      }}
    >
      <h3>
        <SearchCheck />
        {t("Exact matches • BLAKE3", "تطابق تام • BLAKE3")}
      </h3>
      <p className="ld-muted">
        {t(
          "Reads matching candidates and replaces duplicate results for this snapshot. Savings depend on the copy retained.",
          "يقرأ الملفات المرشحة ويستبدل نتائج التكرار لهذا الفحص. يعتمد التوفير على النسخة المتبقية.",
        )}
      </p>
      <div className="ld-grid">
        <label>
          {t("Minimum bytes", "الحد الأدنى بالبايت")}
          <input name="min" type="number" min="1" defaultValue={s.min || 1} />
        </label>
        <label>
          {t("Maximum bytes • 0 unlimited", "الحد الأقصى بالبايت • 0 بلا حد")}
          <input name="max" type="number" min="0" defaultValue={s.max} />
        </label>
        <label>
          {t("Include folder", "تضمين مجلد")}
          <input name="path" placeholder={p.scan?.root} dir="ltr" />
        </label>
        <label>
          {t("Exclude folder", "استبعاد مجلد")}
          <input name="exclude" dir="ltr" />
        </label>
      </div>
      <input
        name="q"
        aria-label={t("Filter", "تصفية")}
        placeholder="category:Games AND ext:mp4"
        dir="ltr"
      />
      <div className="ld-wrap">
        <label>
          <input name="name" type="checkbox" />
          {t("Same name", "نفس الاسم")}
        </label>
        <label>
          <input name="verify" type="checkbox" defaultChecked />
          {t("Verify byte by byte", "تحقق بايت ببايت")}
        </label>
        <button
          className="ld-primary"
          disabled={running || p.busy || p.scan?.status === "Running"}
        >
          {t("Find duplicates", "البحث عن التكرارات")}
        </button>
      </div>
    </form>
  );
}

function Insights({ p }: { p: Props }) {
  const { fmt, ar } = p,
    t = words(ar);
  const { data, error } = useData(p, { view: "summary" });
  const { rows } = useData(p, { view: "groups", group: "category", limit: 1 });
  const main = rows[0];
  return (
    <section className="ld-card ld-insights">
      <h3>
        <ShieldCheck />
        {t("Review estimates", "تقديرات للمراجعة")}
      </h3>
      {main && (
        <p>
          <bdi>{main.category}</bdi> · {main.count?.toLocaleString()}{" "}
          {t("files", "ملفات")} · {fmt(main.bytes)} ·{" "}
          {pct(main.bytes, p.scan!.bytes)}{" "}
          {t("of analyzed bytes", "من إجمالي الفحص")}
        </p>
      )}
      {error ||
        (data && (
          <div className="ld-wrap">
            <button
              onClick={() => {
                p.setSearch(
                  "modified:>30d part:Cache OR modified:>30d part:Temp OR modified:>30d part:Logs",
                );
                p.go("File Explorer");
              }}
            >
              {t("Older cache, temp & logs", "ملفات قديمة ومؤقتة وسجلات")} ·{" "}
              {fmt(data.potential ?? 0)}
            </button>
            <button onClick={() => p.go("Duplicate Finder")}>
              {t("Verified matches", "المتطابقات")} ·{" "}
              {fmt(data.duplicates ?? 0)}
            </button>
          </div>
        ))}
      <p className="ld-muted">
        {t(
          "Estimates may overlap. Review age, ownership and backups. Use Windows or the owning app to remove files.",
          "قد تتداخل التقديرات. راجع العمر والملكية والنسخ الاحتياطية. استخدم ويندوز أو التطبيق المسؤول للإزالة.",
        )}
      </p>
    </section>
  );
}

type Step = { name: string; req: Request };
function Browser({ p }: { p: Props }) {
  const { page, ar, scan: s } = p,
    t = words(ar);
  const [trail, navigate] = useState<Step[]>([]);
  const [issues, toggle] = useState(false),
    [types, setTypes] = useState(false),
    [folders, byFolder] = useState(true);
  const [developer, clean] = useState(false);
  const [version, update] = useState(0);
  const baseline = series(p)
    .filter((x) => x.id !== s!.id)
    .reverse();
  const [before, compare] = useState(
    baseline.find((x) => x.started < s!.started)?.id ?? baseline[0]?.id,
  );
  const diff = page === "Storage Changes",
    explorer = page === "File Explorer",
    map = page === "Storage Map",
    category = page === "File Categories",
    dup = page === "Duplicate Finder";
  const [temps, setTemps] = useState<string[]>([]);
  useEffect(() => {
    if (page === "Temporary Files")
      invoke<string[]>("temporary_locations")
        .then(setTemps)
        .catch((e) => p.toast(String(e)));
  }, [page, p.toast]);
  const review =
    developer ||
    [
      "Temporary Files",
      "Downloads",
      "Cleanup Center",
      "Storage Recommendations",
    ].includes(page);
  const root: Request = issues
    ? { view: "errors" }
    : diff
      ? { view: folders ? "growth" : "changes", before, sort: "delta" }
      : explorer
        ? p.search.trim()
          ? { view: "all", q: p.search }
          : { view: "children", parent: 1 }
        : category
          ? { view: "groups", group: types ? "kind" : "category" }
          : developer
            ? {
                view: "cleanup",
                category: "Projects",
                q: "part:Dependencies OR part:Cache OR part:Build",
              }
            : page === "Temporary Files" &&
                (temps.includes(s!.root) ||
                  /[\\/](temp|tmp)[\\/]?$/i.test(s!.root))
              ? { view: "children", parent: 1 }
              : configs[page];
  const req = trail.at(-1)?.req ?? root;
  function drill(r: Row) {
    let next: Request = { view: "children", parent: r.id };
    if (req.view === "duplicates") next = { view: "files", hash: r.hash };
    if (req.view === "groups" && req.group) {
      const parts = req.group === "owner";
      next = {
        ...req,
        view: parts ? "groups" : "files",
        group: parts ? "part" : undefined,
        [req.group]: r.name,
      };
    }
    navigate([...trail, { name: r.name || "—", req: next }]);
  }
  const reset = () => navigate([]);
  return (
    <>
      {explorer && (
        <div className="ld-wrap">
          <span className="ld-mini ld-grow">
            {p.search ||
              t(
                "Browse by folder. Search above to include all descendants.",
                "تصفح المجلدات. استخدم البحث أعلاه لتضمين المجلدات الفرعية.",
              )}
          </span>
          {p.search && (
            <button onClick={() => p.setSearch("")}>
              {t("Clear search", "مسح البحث")}
            </button>
          )}
          {!!s!.errors && (
            <button
              aria-pressed={issues}
              onClick={() => {
                toggle(!issues);
                reset();
              }}
            >
              <TriangleAlert />
              {issues
                ? t("Browse", "تصفح")
                : s!.errors + " " + t("issues", "مشاكل")}
            </button>
          )}
        </div>
      )}
      {category && (
        <div className="ld-switch">
          {[t("Ownership", "الملكية"), t("File type", "نوع الملف")].map(
            (n, i) => (
              <button
                key={n}
                aria-pressed={types === !!i}
                onClick={() => {
                  reset();
                  setTypes(!!i);
                }}
              >
                {n}
              </button>
            ),
          )}
        </div>
      )}
      {diff &&
        (!baseline.length ? (
          <p>
            {t(
              "Complete another scan of this location first.",
              "أكمل فحصًا آخر لهذا الموقع أولاً.",
            )}
          </p>
        ) : (
          <div className="ld-wrap">
            <label>
              {t("Compare from", "المقارنة من")}{" "}
              <select
                value={before}
                onChange={(e) => compare(Number(e.target.value))}
              >
                {baseline.map((b) => (
                  <option key={b.id} value={b.id}>
                    {date(b.started, ar, true)} #{b.id}
                  </option>
                ))}
              </select>
            </label>
            <ArrowRight />
            {date(s!.started, ar, true)}
            <div className="ld-switch">
              {[t("Folders", "المجلدات"), t("Files", "الملفات")].map((v, i) => (
                <button
                  key={i}
                  aria-pressed={folders === !i}
                  onClick={() => byFolder(!i)}
                >
                  {v}
                </button>
              ))}
            </div>
          </div>
        ))}
      {dup && !trail.length && (
        <HashForm p={p} done={() => update(version + 1)} />
      )}
      {page === "Old & Forgotten Files" && (
        <span className="ld-muted">
          {t(
            "Last modified over 365 days ago. Access history is unknown.",
            "آخر تعديل قبل أكثر من 365 يومًا. سجل الاستخدام غير معروف.",
          )}
        </span>
      )}
      {page === "Cloud Storage" && (
        <span className="ld-muted">
          {t(
            "Local files only. Skipped placeholders are excluded from totals.",
            "ملفات محلية فقط. الملفات السحابية المتخطاة غير محسوبة.",
          )}
        </span>
      )}
      {page === "Developer Projects" && (
        <div className="ld-wrap">
          <button
            aria-pressed={developer}
            onClick={() => {
              clean(!developer);
              reset();
            }}
          >
            {t("Developer cleanup", "تنظيف ملفات التطوير")}
          </button>
          <span className="ld-mini">
            {t(
              "Confirm manifests, local edits and rebuild tools before cleanup.",
              "تحقق من ملفات الحزم والتعديلات المحلية وأدوات البناء قبل التنظيف.",
            )}
          </span>
        </div>
      )}
      {["Installed Applications", "Games"].includes(page) && (
        <div className="ld-wrap">
          <button onClick={() => system(p, "apps")}>
            {t("Manage apps in Windows", "إدارة تطبيقات ويندوز")}
          </button>
          <span className="ld-mini ld-grow">
            {t(
              "Use launcher storage settings to move installs. Select an owner to inspect components. Names may combine installations.",
              "استخدم إعدادات المشغّل لنقل التثبيت. اختر المالك لعرض المكوّنات. قد تتضمن الأسماء عدة عمليات تثبيت.",
            )}
          </span>
        </div>
      )}
      {["Storage Recommendations", "Cleanup Center"].includes(page) && (
        <Insights p={p} />
      )}
      {(review || page === "System Storage") && (
        <div className="ld-wrap">
          <button onClick={() => system(p, "storage")}>
            {t("Windows storage", "تخزين ويندوز")}
          </button>
          <button onClick={() => system(p, "bin")}>
            <Trash2 />
            {t("Recycle Bin", "سلة المحذوفات")}
          </button>
          <span className="ld-mini">
            {t(
              "Preview only. Review individual files in Explorer.",
              "للمعاينة فقط. راجع كل ملف في المستكشف.",
            )}
          </span>
        </div>
      )}
      {(trail.length > 0 || map) && (
        <div className="ld-wrap ld-crumbs">
          {trail.length > 0 && (
            <button onClick={() => navigate(trail.slice(0, -1))}>
              <ArrowLeft />
              {t("Back", "رجوع")}
            </button>
          )}
          <button onClick={reset}>
            {map || explorer ? s!.root : title(page, ar)}
          </button>
          {trail.map((item, i) => (
            <button
              key={i}
              className="ld-clip"
              title={item.name}
              onClick={() => navigate(trail.slice(0, i + 1))}
            >
              <ChevronRight />
              {item.name}
            </button>
          ))}
        </div>
      )}
      {(!diff || before) && (
        <Table
          key={JSON.stringify(req) + version}
          p={p}
          req={req}
          drill={drill}
          map={map}
          review={review}
        />
      )}
    </>
  );
}

export default function Views(p: Props) {
  const { page, ar, scan: s } = p,
    t = words(ar);
  return (
    <div className="ld">
      <div className="ld-row ld-head">
        <h1>{title(page, ar)}</h1>
        {s && page !== "My Drives" && page !== "Dashboard" && (
          <span className="ld-mini ld-clip" dir="ltr">
            {s.root} · {date(s.started, ar, true)}
          </span>
        )}
      </div>
      {s && s.status !== "Complete" && page !== "My Drives" && (
        <div className="ld-wrap ld-mini">
          <TriangleAlert />
          {s.status} ·{" "}
          {t("Results may be incomplete.", "النتائج قد تكون غير مكتملة.")}
        </div>
      )}
      {page === "Temporary Files" && <TempLocations p={p} />}
      {page === "Dashboard" ? (
        <Dashboard p={p} />
      ) : page === "My Drives" ? (
        <>
          <form
            className="ld-wrap"
            onSubmit={(e) => {
              e.preventDefault();
              const path = String(
                new FormData(e.currentTarget).get("root") || "",
              ).trim();
              if (path) p.start(path);
            }}
          >
            <input
              required
              name="root"
              className="ld-grow"
              aria-label="Folder path"
              dir="ltr"
              placeholder={t(
                "Local folder or UNC path",
                "مسار مجلد محلي أو شبكة",
              )}
            />
            <button className="primary" disabled={p.busy}>
              {t("Scan path", "فحص المسار")}
            </button>
          </form>
          <Volumes p={p} />
        </>
      ) : page === "Scan History" || page === "Reports" ? (
        <ScanList p={p} reports={page === "Reports"} />
      ) : !s ? (
        <NoScan p={p} />
      ) : (
        <Browser
          key={page + s.id + (page === "File Explorer" ? p.search : "")}
          p={p}
        />
      )}
    </div>
  );
}
