import { convertFileSrc } from "@tauri-apps/api/core";
import type { WebShape } from "./webStyle";

// Kiểu dữ liệu khớp với `ModelView` / `ModelsView` / `IdleAction` trong src-tauri/src/models.rs.

export interface ModelView {
  id: number;
  name: string;
  weight: number;
  scale: number;
  scaleIdle: number;
  scaleWalk: number;
  scaleRoll: number;
  scalePuzzled: number;
  scaleAngry: number;
  scaleScare: number;
  scaleDrowsy: number;
  scaleSleep: number;
  idleGifScales: number[];
  idleWaitMinS: number;
  idleWaitMaxS: number;
  shuffle: boolean;
  /** kiểu sợi tơ của model này */
  webColor: string;
  webThickness: number;
  webOpacity: number;
  webShape: WebShape;
  valid: boolean;
  deletable: boolean;
  isCurrent: boolean;
  /** cạnh cửa sổ pet / cỡ gốc */
  windowRatio: number;
  /** đổi mỗi khi file đổi, dùng để bỏ cache ảnh */
  rev: number;
  idlePng: string | null;
  idleGifs: string[];
  walk: string | null;
  roll: string | null;
  puzzled: string | null;
  angry: string | null;
  scare: string | null;
  drowsy: string | null;
  sleep: string | null;
}

export interface ModelsView {
  models: ModelView[];
  current: number | null;
  maxFileMb: number;
}

export interface IdleAction {
  /** số thứ tự động tác, tính từ 1 (idle_N.gif) */
  number: number;
  durationMs: number;
}

export type SlotKind = "idle_png" | "idle_gif" | "walk" | "roll" | "puzzled" | "angry" | "scare" | "drowsy" | "sleep";

/** URL webview đọc được (asset protocol) của file trên đĩa; `rev` để không dùng ảnh cũ. */
export const assetUrl = (path: string, rev: number) => `${convertFileSrc(path)}?v=${rev}`;

/** Phần thông số gửi lên Rust (`ModelConfig`). */
export const toParams = (m: ModelView) => ({
  id: m.id,
  name: m.name,
  weight: m.weight,
  scale: m.scale,
  scaleIdle: m.scaleIdle,
  scaleWalk: m.scaleWalk,
  scaleRoll: m.scaleRoll,
  scalePuzzled: m.scalePuzzled,
  scaleAngry: m.scaleAngry,
  scaleScare: m.scaleScare,
  scaleDrowsy: m.scaleDrowsy,
  scaleSleep: m.scaleSleep,
  idleGifScales: m.idleGifScales,
  idleWaitMinS: m.idleWaitMinS,
  idleWaitMaxS: m.idleWaitMaxS,
  shuffle: m.shuffle,
  webColor: m.webColor,
  webThickness: m.webThickness,
  webOpacity: m.webOpacity,
  webShape: m.webShape,
});

/**
 * Tỉ lệ xuất hiện (%) = trọng số / tổng trọng số của các model hợp lệ.
 * Tất cả đều 0 thì chia đều. Model không hợp lệ → null (không bao giờ được chọn).
 */
export function chanceOf(models: ModelView[], id: number): number | null {
  const valid = models.filter((m) => m.valid);
  const me = valid.find((m) => m.id === id);
  if (!me) return null;
  const total = valid.reduce((sum, m) => sum + m.weight, 0);
  return total === 0 ? 100 / valid.length : (me.weight / total) * 100;
}

export const formatPercent = (v: number) => `${Number.isInteger(v) ? v : v.toFixed(1)}%`;

export const displayModelName = (model: Pick<ModelView, "id" | "name">) => {
  const name = model.name.trim();
  return !name || name === `Model ${model.id}` ? `Nhân vật ${model.id}` : name;
};
