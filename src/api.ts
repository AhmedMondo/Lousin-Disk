export { invoke } from "@tauri-apps/api/core";
export type Drive = {
  root: string;
  label: string;
  total: number;
  free: number;
  fs: string;
};
export type Scan = {
  id: number;
  root: string;
  started: number;
  status: string;
  files: number;
  folders: number;
  bytes: number;
  errors: number;
  free: number;
  total: number;
};
export const defaults = {
  theme: "Dark",
  language: "English",
  units: "GiB",
  mode: "Standard",
  includeExt: "",
  minBytes: 0,
  maxBytes: 0,
  threads: 4,
  low: false,
  hidden: true,
  system: true,
  exclusions: "",
  rules: "",
  saved: [] as string[],
  min: 1048576,
  max: 0,
  retention: 5,
  schedule: 0,
  scheduledRoot: "",
  alert: 10,
  collapsed: false,
};
export type Settings = typeof defaults;
export type Props = {
  page: string;
  go: (page: string) => void;
  drives: Drive[];
  scans: Scan[];
  scan: Scan | undefined;
  select: (id: number) => void;
  settings: Settings;
  save: (patch: Partial<Settings>) => void;
  ar: boolean;
  fmt: (bytes: number) => string;
  start: (root?: string,target?:string) => void;
  busy: boolean;
  search: string;
  setSearch: (s: string) => void;
  toast: (s: string) => void;
  refresh: number;
};
export function formatter(binary: boolean) {
  const base = binary ? 1024 : 1000;
  return (n: number) => {
    if (!Number.isFinite(n)) return "—";
    const power = Math.min(
      5,
      Math.max(0, Math.floor(Math.log(Math.abs(n) || 1) / Math.log(base))),
    );
    return (
      (n / base ** power).toLocaleString("en-US", {
        maximumFractionDigits: power ? 2 : 0,
      }) +
      " " +
      (binary
        ? ["B", "KiB", "MiB", "GiB", "TiB", "PiB"]
        : ["B", "kB", "MB", "GB", "TB", "PB"])[power]
    );
  };
}
