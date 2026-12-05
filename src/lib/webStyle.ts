/**
 * Kiểu dáng sợi tơ ở phía giao diện. Công thức hình học khớp với
 * src-tauri/src/skills/swing/style.rs (`for_each_segment`) nên bản xem trước
 * và overlay webview vẽ giống bản native trên Windows.
 */

export type WebShape = "solid" | "dashed" | "dotted" | "wavy";

export interface WebStyle {
  webColor: string;
  webThickness: number;
  webOpacity: number;
  webShape: WebShape;
}

export const THICKNESS_MIN = 1;
export const THICKNESS_MAX = 6;
export const OPACITY_MIN = 0.2;
export const OPACITY_MAX = 1;

export const WEB_SHAPES: { value: WebShape; title: string; desc: string }[] = [
  { value: "solid", title: "Nét liền", desc: "Một đường liên tục" },
  { value: "dashed", title: "Nét gạch", desc: "Các đoạn gạch ngắn" },
  { value: "dotted", title: "Nét chấm", desc: "Các chấm nhỏ" },
  { value: "wavy", title: "Lượn sóng", desc: "Đường cong uốn lượn" },
];

export const WEB_SWATCHES = ["#fff7ed", "#ff5078", "#ff9f43", "#63d5b8", "#53bfe8", "#9a7bff", "#12142b"];

const waveAmp = (t: number) => 2.5 + 0.8 * t;
const waveLen = (t: number) => 16 + 3 * t;
const dashOn = (t: number) => 6 + 2 * t;
const dashGap = (t: number) => 4 + 1.5 * t;
const dotStep = (t: number) => 3 + 2.2 * t;

const f = (n: number) => n.toFixed(2);

/** Đường SVG (thuộc tính `d`) của sợi tơ từ (ax, ay) tới (bx, by). Dùng với `stroke-linecap="round"`. */
export function webPath(ax: number, ay: number, bx: number, by: number, shape: WebShape, t: number): string {
  const dx = bx - ax;
  const dy = by - ay;
  const len = Math.hypot(dx, dy);
  if (len < 0.5) return `M${f(ax)} ${f(ay)}l0.01 0`;
  const ux = dx / len;
  const uy = dy / len;
  const at = (s: number): [number, number] => [ax + ux * s, ay + uy * s];

  if (shape === "solid") return `M${f(ax)} ${f(ay)}L${f(bx)} ${f(by)}`;

  if (shape === "dashed") {
    const on = dashOn(t);
    const gap = dashGap(t);
    let d = "";
    for (let s = 0; s < len; s += on + gap) {
      const [x0, y0] = at(s);
      const [x1, y1] = at(Math.min(s + on, len));
      d += `M${f(x0)} ${f(y0)}L${f(x1)} ${f(y1)}`;
    }
    return d;
  }

  if (shape === "dotted") {
    let d = "";
    for (let s = 0; s <= len; s += dotStep(t)) {
      const [x, y] = at(s);
      d += `M${f(x)} ${f(y)}l0.01 0`;
    }
    return d;
  }

  // wavy: sóng nhỏ dần về 0 ở hai đầu để đầu neo và pet vẫn khớp
  const amp = waveAmp(t);
  const wl = waveLen(t);
  const point = (s: number): [number, number] => {
    const taper = Math.min(Math.max(Math.min(s / 16, (len - s) / 16), 0), 1);
    const off = amp * taper * Math.sin((Math.PI * 2 * s) / wl);
    return [ax + ux * s - uy * off, ay + uy * s + ux * off];
  };
  const [sx, sy] = point(0);
  let d = `M${f(sx)} ${f(sy)}`;
  for (let s = 0; s < len; ) {
    s = Math.min(s + 2, len);
    const [x, y] = point(s);
    d += `L${f(x)} ${f(y)}`;
  }
  return d;
}
