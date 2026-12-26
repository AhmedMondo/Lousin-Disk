import { defaults, invoke, type Props, type Settings } from "./api";
import icon from "./icon.png";
export default function Preferences({
  page,
  ar,
  settings: s,
  save,
  toast,
  busy,
  drives,
}: Props) {
  const t = (e: string, a: string) => (ar ? a : e);
  if (page === "About")
    return (
      <section className="prefs">
        <img width="86" src={icon} />
        <h1>Lousin Disk</h1>
        <p>{t("Understand your storage.", "افهم مساحة التخزين لديك.")}</p>
        <article>
          0.2.0 · Windows x64
          <br />
          {t(
            "Local SQLite snapshots • No telemetry • Read-only analysis",
            "سجل محلي • بلا تتبع • تحليل للقراءة فقط",
          )}
        </article>
        <p>
          {t(
            "The scan measures accessible files. Folder totals include their children. Logical bytes can exceed disk usage due to compression, sparse files and hard links. Reparse points and offline files are skipped. Review selected items before moving them to the Recycle Bin.",
            "يقيس الفحص الملفات المتاحة. تتضمن المجلدات محتوياتها. قد يتجاوز الحجم المنطقي الاستخدام الفعلي بسبب الضغط والروابط. يتم تخطي نقاط إعادة التحليل والملفات غير المتصلة. راجع أي تنظيف في مستكشف الملفات.",
          )}
        </p>
      </section>
    );
  function field(
    k: keyof Settings,
    label: string,
    values?: string[],
    min = 0,
    max = 1e15,
  ) {
    const v = s[k];
    return (
      <label key={k}>
        <span>{label}</span>
        {values ? (
          <select
            value={String(v)}
            onChange={(e) => save({ [k]: e.target.value })}
          >
            {values.map((x) => (
              <option key={x}>{x}</option>
            ))}
          </select>
        ) : typeof v === "boolean" ? (
          <input
            type="checkbox"
            checked={v}
            onChange={(e) => save({ [k]: e.target.checked })}
          />
        ) : typeof v === "number" ? (
          <input
            type="number"
            min={min}
            max={max}
            key={v}
            defaultValue={v}
            onBlur={(e) => {
              const n = Math.round(
                Math.max(min, Math.min(max, Number(e.target.value))),
              );
              e.target.value = String(n);
              save({ [k]: n });
            }}
          />
        ) : (
          <textarea
            dir="ltr"
            defaultValue={v}
            onBlur={(e) => save({ [k]: e.target.value })}
          />
        )}
      </label>
    );
  }
  return (
    <section className="prefs">
      <h1>{t("Settings", "الإعدادات")}</h1>
      <article>
        {field("theme", t("Appearance", "المظهر"), ["Dark", "Light", "System"])}
        {field("language", "Language • اللغة", ["English", "العربية"])}
        {field("units", t("Display units", "وحدة التخزين"), ["GiB", "GB"])}
      </article>
      <h2>{t("Scanning", "الفحص")}</h2>
      <article>
        {field("mode", t("Scan mode", "طريقة الفحص"), [
          "Standard",
          "Quick",
          "Deep",
          "Custom",
        ])}
        <p>
          {t(
            "Quick reads Windows directory metadata with a standard fallback. Deep checks file identity and allocation. Exclusions apply to all scans.",
            "يستخدم الفحص السريع التصفح العادي دون صلاحيات إضافية. يفحص الوضع العميق هوية الملف والمساحة المخصصة. تنطبق الاستثناءات دائماً.",
          )}
        </p>
        {s.mode === "Custom" && (
          <>
            {field(
              "includeExt",
              t("Extensions • mp4,zip", "امتدادات الملفات • mp4,zip"),
            )}
            {field("minBytes", t("Minimum bytes", "الحد الأدنى بالبايت"))}
            {field(
              "maxBytes",
              t(
                "Maximum bytes • 0 unlimited",
                "الحد الأقصى بالبايت • 0 بلا حد",
              ),
            )}
          </>
        )}
        {field(
          "threads",
          t("Concurrency limit", "حد التزامن"),
          undefined,
          1,
          16,
        )}
        {field("low", t("Low priority", "أولوية منخفضة"))}
        {field("hidden", t("Include hidden files", "تضمين الملفات المخفية"))}
        {field("system", t("Include system files", "تضمين ملفات النظام"))}
        {field(
          "exclusions",
          t(
            "Exclude paths • one per line",
            "استبعاد المسارات • مسار في كل سطر",
          ),
        )}
        {field(
          "rules",
          t("Ownership rules • path=category", "قواعد التصنيف • المسار=الفئة"),
        )}
      </article>
      <h2>{t("History & automation", "السجل والجدولة")}</h2>
      <article>
        {field(
          "retention",
          t("Snapshots per location", "عدد الفحوصات لكل موقع"),
          undefined,
          1,
          100,
        )}
        {field(
          "alert",
          t("Low space warning (%)", "تنبيه المساحة المنخفضة (%)"),
          undefined,
          0,
          99,
        )}
        {field("scheduledRoot", t("Scheduled drive", "قرص الفحص المجدول"), [
          "",
          ...drives.map((d) => d.root),
        ])}
        {field(
          "schedule",
          t(
            "Interval in hours while open • 0 disables",
            "الفاصل بالساعات أثناء تشغيل التطبيق • 0 للإيقاف",
          ),
          undefined,
          0,
          8760,
        )}
        <button
          disabled={busy}
          onClick={() => {
            if (
              confirm(
                t(
                  "Permanently clear all local scans and duplicate results?",
                  "حذف كل الفحوصات ونتائج التكرار نهائياً؟",
                ),
              )
            )
              invoke("clear").catch((e) => toast(String(e)));
          }}
        >
          {t("Clear history", "مسح السجل")}
        </button>
      </article>
      <h2>{t("Duplicate detection", "كشف التكرار")}</h2>
      <article>
        {field("min", t("Minimum bytes", "الحد الأدنى بالبايت"))}
        {field(
          "max",
          t("Maximum bytes • 0 unlimited", "الحد الأقصى بالبايت • 0 بلا حد"),
        )}
        <p>
          {t(
            "Cleanup requires confirmation. Cancel if Windows offers permanent deletion.",
            "يتطلب التنظيف مراجعة يدوية في ويندوز.",
          )}
        </p>
      </article>
      <button
        onClick={() => {
          if (
            confirm(t("Reset preferences?", "استعادة الإعدادات الافتراضية؟"))
          ) {
            save(defaults);
            toast(t("Preferences reset", "تمت الاستعادة"));
          }
        }}
      >
        {t("Reset settings", "استعادة الإعدادات")}
      </button>
    </section>
  );
}
