import { useEffect, useRef } from "react";
import { init, use, type EChartsCoreOption } from "echarts/core";
import { CanvasRenderer } from "echarts/renderers";
import {
  PieChart,
  TreemapChart,
  BarChart,
  SunburstChart,
  LineChart,
} from "echarts/charts";
import {
  GridComponent,
  TooltipComponent,
  LegendComponent,
} from "echarts/components";

use([
  CanvasRenderer,
  PieChart,
  TreemapChart,
  BarChart,
  SunburstChart,
  LineChart,
  GridComponent,
  TooltipComponent,
  LegendComponent,
]);

export const palette = [
  "#887aff",
  "#38bdf8",
  "#34d399",
  "#fbbf24",
  "#f87171",
  "#e879f9",
  "#60a5fa",
  "#2dd4bf",
  "#fb923c",
  "#a3e635",
  "#818cf8",
  "#fb7185",
  "#94a3b8",
];
type Props = {
  option: EChartsCoreOption;
  height: number | string;
  label: string;
  onPick?: (index: number) => void;
  onMenu?: (index: number, x: number, y: number) => void;
};
export function Chart({ option, height, label, onPick, onMenu }: Props) {
  const el = useRef<HTMLDivElement>(null);
  const chart = useRef<ReturnType<typeof init> | null>(null);
  useEffect(() => {
    const node = el.current!;
    const api = init(node);
    chart.current = api;
    const resize = new ResizeObserver(() => api.resize());
    resize.observe(node);
    return () => {
      resize.disconnect();
      api.dispose();
      chart.current = null;
    };
  }, []);
  useEffect(() => {
    const api = chart.current!;
    api.setOption(
      {
        color: palette,
        textStyle: {
          fontFamily: "Inter, Segoe UI, sans-serif",
          color: getComputedStyle(el.current!).color,
        },
        animationDuration: 280,
        animationDurationUpdate: 180,
        ...option,
        tooltip: {
          confine: true,
          renderMode: "richText",
          backgroundColor: "#10131a",
          borderColor: "#394152",
          textStyle: { color: "#f5f7fa", fontSize: 12 },
          ...(option.tooltip as object),
        },
      },
      true,
    );
    api.on("click", (p) => onPick?.(p.dataIndex));
    api.on("contextmenu", (p) => {
      const e = p.event?.event;
      if (e && "clientX" in e) onMenu?.(p.dataIndex, e.clientX, e.clientY);
    });
    return () => {
      api.off("click");
      api.off("contextmenu");
    };
  }, [option, onPick, onMenu]);
  return (
    <div
      ref={el}
      role="img"
      aria-label={label}
      style={{ height, width: "100%", minWidth: 0 }}
      onContextMenu={(e) => {
        if (onMenu) e.preventDefault();
      }}
    />
  );
}
