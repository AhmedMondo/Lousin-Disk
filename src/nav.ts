import {
  LayoutDashboard,
  HardDrive,
  ChartNoAxesCombined,
  FolderOpen,
  File,
  Folder,
  Shapes,
  FileType,
  Copy,
  History,
  Gamepad2,
  AppWindow,
  CodeXml,
  Film,
  Cloud,
  Monitor,
  Shield,
  Sparkles,
  Clock,
  Download,
  Lightbulb,
  CalendarDays,
  ChartSpline,
  FileChartColumn,
  Settings,
  Info,
  type LucideIcon,
} from "lucide-react";
export const sections: [string, string, [string, string, LucideIcon][]][] = [
  [
    "Overview",
    "نظرة عامة",
    [
      ["Dashboard", "لوحة المعلومات", LayoutDashboard],
      ["My Drives", "الأقراص", HardDrive],
      ["Storage Map", "خريطة التخزين", ChartNoAxesCombined],
    ],
  ],
  [
    "Analysis",
    "التحليل",
    [
      ["File Explorer", "مستكشف الملفات", FolderOpen],
      ["Largest Files", "أكبر الملفات", File],
      ["Largest Folders", "أكبر المجلدات", Folder],
      ["File Categories", "فئات الملفات", Shapes],
      ["File Extensions", "امتدادات الملفات", FileType],
      ["Duplicate Finder", "الملفات المكررة", Copy],
      ["Old & Forgotten Files", "الملفات القديمة", History],
    ],
  ],
  [
    "Intelligence",
    "تحليل الاستخدام",
    [
      ["Games", "الألعاب", Gamepad2],
      ["Installed Applications", "التطبيقات المثبتة", AppWindow],
      ["Developer Projects", "مشاريع البرمجة", CodeXml],
      ["Media Library", "مكتبة الوسائط", Film],
      ["Cloud Storage", "التخزين السحابي", Cloud],
      ["Virtual Machines", "الأجهزة الافتراضية", Monitor],
      ["System Storage", "تخزين النظام", Shield],
    ],
  ],
  [
    "Optimization",
    "تحسين المساحة",
    [
      ["Cleanup Center", "مركز التنظيف", Sparkles],
      ["Temporary Files", "الملفات المؤقتة", Clock],
      ["Downloads", "التنزيلات", Download],
      ["Storage Recommendations", "توصيات التخزين", Lightbulb],
    ],
  ],
  [
    "History",
    "السجل",
    [
      ["Scan History", "سجل الفحوصات", CalendarDays],
      ["Storage Changes", "تغيرات التخزين", ChartSpline],
      ["Reports", "التقارير", FileChartColumn],
    ],
  ],
  [
    "System",
    "النظام",
    [
      ["Settings", "الإعدادات", Settings],
      ["About", "حول التطبيق", Info],
    ],
  ],
];
export const title = (page: string, ar: boolean) =>
  ar
    ? (sections.flatMap((s) => s[2]).find((x) => x[0] === page)?.[1] ?? page)
    : page;
