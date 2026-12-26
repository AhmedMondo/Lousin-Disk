import { useState, useEffect } from "react";
import { invoke, type Props } from "../api";
export type Row = {
  scan: number;
  id: number;
  parent: number;
  path: string;
  name: string;
  dir: number;
  bytes: number;
  allocated: number | null;
  modified: number;
  created: number;
  attrs: number;
  ext: string;
  category: string;
  owner: string;
  kind: string;
  reason: string;
  confidence: number;
  part: string;
  identity: string | null;
  hash: string;
  risk: string;
  advice: string;
  count?: number;
  change?: string;
  delta?: number;
  message?: string;
};
export type Group = "owner" | "category" | "kind" | "ext" | "part";
export type Request = {
  view: string;
  group?: Group;
  q?: string;
  parent?: number;
  category?: string;
  kind?: string;
  part?: string;
  owner?: string;
  ext?: string;
  path?: string;
  hash?: string;
  before?: number;
  sort?: string;
  asc?: boolean;
  limit?: number;
  offset?: number;
};
export type Result = {
  rows: Row[];
  more: boolean;
  potential?: number;
  duplicates?: number;
};
export function useData(p: Props, req: Request, enabled = true) {
  const key = JSON.stringify({ ...req, scan: p.scan?.id });
  const [state, set] = useState<{
    key: string;
    result?: Result;
    error?: string;
  }>({ key: "" });
  useEffect(() => {
    if (!enabled || !p.scan) return;
    let ignore = false;
    const id = setTimeout(
      () =>
        invoke<Result>("query", { req: JSON.parse(key) })
          .then((result) => {
            if (!ignore) set({ key, result });
          })
          .catch((e) => {
            if (!ignore) set({ key, error: String(e) });
          }),
      req.q ? 220 : 0,
    );
    return () => {
      ignore = true;
      clearTimeout(id);
    };
  }, [key, p.refresh, enabled, p.scan?.id]);
  const matching = state.key === key && enabled && p.scan;
  return {
    data: matching ? state.result : undefined,
    error: matching ? state.error : undefined,
    rows: matching ? state.result?.rows || [] : [],
  };
}

export function system(p: Props, page: "apps" | "storage" | "bin") {
  invoke("system", { page }).catch((e) => p.toast(String(e)));
}
export function reveal(p: Props, r: Row) {
  invoke("reveal", { scan: p.scan?.id, id: r.id }).catch((e) =>
    p.toast(String(e)),
  );
}
export function copy(p: Props, value: string) {
  navigator.clipboard
    .writeText(value)
    .then(() => p.toast(p.ar ? "تم النسخ" : "Copied"))
    .catch((e) => p.toast(String(e)));
}

const names: Record<string, string> = {
  Games: "ألعاب",
  Programs: "برامج",
  Projects: "مشاريع",
  Documents: "مستندات",
  Archives: "أرشيفات",
  Videos: "فيديو",
  Audio: "صوت",
  Images: "صور",
  Databases: "قواعد بيانات",
  Virtualization: "المحاكاة الافتراضية",
  System: "النظام",
  Other: "أخرى",
  Cloud: "السحابة",
  Temp: "مؤقت",
  Downloads: "التنزيلات",
  Dependencies: "التبعيات",
  Build: "ملفات البناء",
  Cache: "ذاكرة مؤقتة",
  Source: "المصدر",
  Unknown: "غير معروف",
  Review: "مراجعة",
  Protected: "محمي",
  Low: "منخفض",
  Added: "جديد",
  Deleted: "محذوف",
  Modified: "معدّل",
};
export function label(name: string, ar: boolean) {
  return (ar ? names[name] : null) || name || (ar ? "بلا اسم" : "Unspecified");
}
