import type { Scan, Props } from "../api";
export function forecast(scans: Scan[]) {
  const last = scans.at(-1);
  if (!last || !last.total || scans.length < 5) return;
  const points = scans.filter(
    (s) =>
      s.status === "Complete" &&
      s.root === last.root &&
      s.total === last.total &&
      s.started <= last.started &&
      last.started - s.started <= 60 * 86400,
  );
  if (
    new Set(points.map((s) => Math.floor(s.started / 86400))).size < 5 ||
    last.started - points[0].started < 14 * 86400
  )
    return;
  const x = points.map((s) => (s.started - last.started) / 86400),
    y = points.map((s) => s.free);
  const sum = (v: number[]) => v.reduce((a, b) => a + b, 0);
  const center = (v: number[]) => {
    const mean = sum(v) / v.length;
    return v.map((n) => n - mean);
  };
  const a = center(x),
    b = center(y),
    cross = sum(a.map((v, i) => v * b[i])),
    xx = sum(a.map((v) => v * v)),
    yy = sum(b.map((v) => v * v));
  if (!yy || cross >= 0 || cross ** 2 / (xx * yy) < 0.85) return;
  return {
    daily: -cross / xx,
    days: Math.floor((last.free * xx) / -cross),
    n: points.length,
  };
}
export function Trend({ p, data }: { p: Props; data: Scan[] }) {
  const last = data.at(-1),
    trend = forecast(data);
  if (!last || data.length < 2) return null;
  return (
    <div className="ld-wrap ld-mini">
      {[1, 7, 30].map((days) => {
        const base = [...data]
          .reverse()
          .find((s) => last.started - s.started >= days * 86400);
        if (
          !base ||
          last.started - base.started > (days + Math.max(1, days * 0.2)) * 86400
        )
          return null;
        const delta = last.bytes - base.bytes;
        return (
          <button
            key={days}
            title={new Date(base.started * 1000).toLocaleString()}
            onClick={() => p.select(base.id)}
          >
            {Math.round((last.started - base.started) / 86400)}
            {p.ar ? " يوم" : "d"} ·{" "}
            <bdi>
              {delta > 0 ? "+" : ""}
              {p.fmt(delta)}
            </bdi>
          </button>
        );
      })}
      {trend && (
        <p>
          {p.ar ? "تناقص مساحة القرص يومياً" : "Daily volume free space loss"} ·{" "}
          {p.fmt(trend.daily)} · {trend.n} {p.ar ? "فحوصات" : "scans"}
          {trend.days <= 365 &&
            " · " +
              trend.days +
              (p.ar
                ? " يوم تقريباً حتى الامتلاء إذا استمر المعدل"
                : " days to full if sustained")}
        </p>
      )}
    </div>
  );
}
