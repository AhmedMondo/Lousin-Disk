import { QuickFind } from "./views/Actions";
import { useState, useEffect, useRef, useCallback } from "react";
import { createRoot } from "react-dom/client";
import { listen } from "@tauri-apps/api/event";
import {
  Search,
  PanelLeft,
  ScanLine,
  Pause,
  Play,
  Square,
  Bookmark,
  AlertTriangle,
  RefreshCw,
} from "lucide-react";
import { motion } from "framer-motion";
import {
  type Settings,
  type Scan,
  type Drive,
  defaults,
  formatter,
  invoke,
} from "./api";
import { sections, title } from "./nav";
import Preferences from "./Preferences";
import Views from "./Views";
import icon from "./icon.png";
import "@fontsource-variable/inter";
import "./shell.css";

type Overview = { settings: Partial<Settings>; scans: Scan[]; drives: Drive[] };
type Progress = {
  path?: string;
  current?: string;
  files?: number;
  folders?: number;
  bytes?: number;
  errors?: number;
  total?: number;
  skipped?: number;
};
function App() {
  const [data, setData] = useState<Overview>(),
    [settings, configure] = useState(defaults),
    [page, go] = useState("Dashboard"),
    [id, select] = useState(0),
    [refresh, bump] = useState(0);
  const [search, setSearch] = useState(""),
    [input, type] = useState(""),
    [message, toast] = useState(""),
    [error, fail] = useState(""),
    [progress, update] = useState<Progress>({}),
    [since, begin] = useState(0),
    [elapsed, tick] = useState(0),
    [paused, pause] = useState(false),
    [stopping, stop] = useState(false);
  const destination = useRef("Dashboard");
  const bar = useRef<HTMLInputElement>(null),
    writes = useRef(Promise.resolve()),
    lastAttempt = useRef(0);
  const ar = settings.language === "العربية",
    t = (e: string, a: string) => (ar ? a : e),
    busy = !!since,
    fmt = formatter(settings.units === "GiB");
  const load = useCallback(async (first = false) => {
    try {
      const result = await invoke<Overview>("overview");
      setData(result);
      if (first) configure({ ...defaults, ...result.settings });
      bump((x) => x + 1);
      fail("");
    } catch (e) {
      fail(String(e));
    }
  }, []);
  const save = (patch: Partial<Settings>) => {
    const data = { ...settings, ...patch };
    configure(data);
    writes.current = writes.current
      .then(() => invoke<void>("save", { data }))
      .catch((e) => toast(String(e)));
  };
  useEffect(() => {
    load(true);
    const subs = [
      listen<number>("started", (e) => {
        select(e.payload);
        go(destination.current);
        load();
      }),
      listen<Progress>("progress", (e) => {
        begin((x) => x || Date.now());
        update(e.payload);
      }),
      listen<string | null>("finished", (e) => {
        begin(0);
        pause(false);
        stop(false);
        tick(0);
        update({});
        load();
        if (e.payload) toast(String(e.payload));
      }),
    ];
    return () => subs.forEach((p) => p.then((fn) => fn()));
  }, [load]);
  useEffect(() => {
    if (!busy) return;
    const timer = setInterval(
      () => tick(Math.floor((Date.now() - since) / 1000)),
      500,
    );
    return () => clearInterval(timer);
  }, [busy, since]);
  useEffect(() => {
    if (!message) return;
    const time = setTimeout(() => toast(""), 5200);
    return () => clearTimeout(time);
  }, [message]);
  useEffect(() => {
    type(search);
  }, [search]);
  useEffect(() => {
    document.documentElement.lang = ar ? "ar" : "en";
    document.documentElement.dir = ar ? "rtl" : "ltr";
    document.documentElement.dataset.theme = settings.theme;
  }, [ar, settings.theme]);
  async function start(root?: string, target = "Dashboard") {
    if (busy) return;
    try {
      const path = root || (await invoke<string | null>("pick"));
      if (!path) return;
      destination.current = target;
      begin(Date.now());
      update({ path });
      await invoke("analyze", {
        root: path,
        options:
          target === "Temporary Files"
            ? { ...settings, mode: "Quick" }
            : settings,
      });
    } catch (e) {
      begin(0);
      toast(String(e));
    }
  }
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.ctrlKey) {
        if (["k", "f"].includes(e.key)) {
          e.preventDefault();
          bar.current?.focus();
        } else if (e.key === "o") {
          e.preventDefault();
          start();
        } else if (e.key === ",") {
          e.preventDefault();
          go("Settings");
        }
      }
      if (e.key === "F5") {
        e.preventDefault();
        load();
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });
  useEffect(() => {
    const root = settings.scheduledRoot;
    if (!root || !settings.schedule || busy || !data) return;
    const timer = setInterval(() => {
      const last = data.scans.find((s) => s.root === root)?.started ?? 0;
      if (
        Date.now() - Math.max(last * 1000, lastAttempt.current) >
        settings.schedule * 3600000
      ) {
        lastAttempt.current = Date.now();
        start(root);
      }
    }, 60000);
    return () => clearInterval(timer);
  });
  useEffect(() => {
    if (!busy) return;
    const timer = setInterval(() => {
      if (!paused) bump((n) => n + 1);
    }, 12000);
    return () => clearInterval(timer);
  }, [busy, paused]);
  const scans = data?.scans ?? [],
    drives = data?.drives ?? [],
    scan = scans.find((x) => x.id === id) ?? scans[0];
  const props = {
    page,
    go,
    drives,
    scans,
    scan,
    select,
    settings,
    save,
    ar,
    fmt,
    start,
    busy,
    search,
    setSearch,
    toast,
    refresh,
  };
  const compact = settings.collapsed;
  const low = drives.filter((d) => (d.free / d.total) * 100 < settings.alert);
  return (
    <div className={"shell " + (compact ? "compact" : "")}>
      <aside className="rail">
        <div className="brand">
          <img src={icon} />
          <div>
            Lousin Disk
            <small>
              {t("Understand your storage.", "افهم مساحة التخزين لديك.")}
            </small>
          </div>
        </div>
        <nav>
          {sections.map(([en, arab, items]) => (
            <section key={en}>
              <h4>{ar ? arab : en}</h4>
              {items.map(([p, , Icon]) => (
                <button
                  key={p}
                  aria-label={title(p, ar)}
                  title={title(p, ar)}
                  aria-current={p === page ? "page" : undefined}
                  onClick={() => go(p)}
                >
                  <Icon size={16} />
                  <span>{title(p, ar)}</span>
                </button>
              ))}
            </section>
          ))}
        </nav>
      </aside>
      <div className="work">
        <div className="toolbar">
          <button
            title={t("Toggle sidebar", "تبديل القائمة")}
            onClick={() => save({ collapsed: !compact })}
          >
            <PanelLeft size={17} />
          </button>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              setSearch(input);
              go("File Explorer");
            }}
          >
            <Search size={16} />
            <input
              ref={bar}
              list="saved"
              value={input}
              onChange={(e) => type(e.target.value)}
              placeholder={t(
                "Search this scan  ·  Ctrl K",
                "ابحث في الفحص  ·  Ctrl K",
              )}
            />
            <datalist id="saved">
              {settings.saved.map((s) => (
                <option key={s}>{s}</option>
              ))}
            </datalist>
            <button
              type="button"
              title={t("Toggle saved search", "حفظ البحث أو إزالته")}
              disabled={!input}
              onClick={() =>
                save({
                  saved: settings.saved.includes(input)
                    ? settings.saved.filter((s) => s !== input)
                    : [input, ...settings.saved],
                })
              }
            >
              <Bookmark
                size={15}
                fill={settings.saved.includes(input) ? "currentColor" : "none"}
              />
            </button>
          </form>
          <QuickFind p={props} />
          {low.length > 0 && (
            <button
              className="warn"
              title={
                t("Low space", "مساحة منخفضة") +
                " " +
                low.map((d) => d.root).join(" ")
              }
              onClick={() => go("My Drives")}
            >
              <AlertTriangle size={16} />
              {low.length}
            </button>
          )}
          <button title={t("Refresh • F5", "تحديث")} onClick={() => load()}>
            <RefreshCw size={15} />
          </button>
          {!!scan && (
            <select
              className="snapshot"
              dir="ltr"
              value={scan.id}
              title={scan.root}
              onChange={(e) => select(Number(e.target.value))}
            >
              {scans.map((s) => (
                <option key={s.id} value={s.id}>
                  #{s.id} · {s.root} · {s.status}
                </option>
              ))}
            </select>
          )}
          <button
            className="primary"
            title="Ctrl O"
            disabled={busy || !data}
            onClick={() => start()}
          >
            <ScanLine size={17} />
            {t("Scan folder", "فحص مجلد")}
          </button>
        </div>
        {busy && (
          <div className="job">
            <div>
              <b>
                {paused
                  ? t("Paused", "متوقف")
                  : stopping
                    ? t("Stopping…", "جارٍ الإيقاف")
                    : progress.current !== undefined
                      ? t("Verifying", "التحقق")
                      : t("Scanning", "الفحص")}
              </b>{" "}
              · {elapsed}s · {progress.files ?? 0} {t("files", "ملف")} ·{" "}
              {Math.floor((progress.files ?? 0) / Math.max(1, elapsed))}/s ·{" "}
              {progress.folders ?? 0} {t("folders", "مجلد")} ·{" "}
              {fmt(progress.bytes ?? 0)} ·{" "}
              {progress.skipped ?? progress.errors ?? 0}{" "}
              {t("skipped / errors", "متخطى أو أخطاء")}
              <small dir="ltr">{progress.path || progress.current}</small>
            </div>
            <button
              disabled={stopping}
              title={t("Pause / resume", "إيقاف مؤقت أو متابعة")}
              onClick={() =>
                invoke("control", { mode: paused ? 0 : 1 })
                  .then(() => pause(!paused))
                  .catch((e) => toast(String(e)))
              }
            >
              {paused ? <Play /> : <Pause />}
            </button>
            <button
              disabled={stopping}
              title={t("Cancel", "إلغاء")}
              onClick={() =>
                invoke("control", { mode: 2 })
                  .then(() => stop(true))
                  .catch((e) => toast(String(e)))
              }
            >
              <Square />
            </button>
          </div>
        )}
        <main className="canvas" key={page}>
          {error && <p role="alert">{error}</p>}
          {!data ? (
            <div className="skeleton" />
          ) : ["Settings", "About"].includes(page) ? (
            <Preferences {...props} />
          ) : (
            <Views {...props} />
          )}
        </main>
      </div>
      {message && (
        <motion.div
          role="status"
          className="notice"
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          onClick={() => toast("")}
        >
          {message}
        </motion.div>
      )}
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
