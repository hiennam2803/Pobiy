import { convertFileSrc } from "@tauri-apps/api/core";
import type { WebShape } from "./webStyle";

// Kiểu dữ liệu khớp với `ModelView` / `ModelsView` / `IdleAction` trong src-tauri/src/models.rs.

/** Xoay (độ, -180..180) và lật ngang của một ảnh (khớp `Look` bên Rust). */
export interface Look {
  rotation: number;
  flip: boolean;
}

/** Kiểu đi bộ (khớp `WalkStyle` bên Rust): chính diện hoặc nhìn nghiêng (mặt bên). */
export type WalkStyle = "front" | "side";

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
  /** xoay/lật riêng từng ảnh; khóa = tên ô ảnh ("idle_png", "walk", "wave", "idle_1"...), thiếu = mặc định */
  looks: Record<string, Look>;
  /** kiểu đi bộ: "front" = chính diện (không lật theo hướng đi), "side" = mặt bên (lật theo hướng đi) */
  walkStyle: WalkStyle;
  /** chỉ dùng khi walkStyle = "side": ảnh gốc đang nhìn sang trái (false = sang phải) */
  sideFacesLeft: boolean;
  /** Hiệu ứng ngủ (chữ ZZZ trên đầu khi ngủ) và cỡ của nó (1 = 100%). Thiếu = bật, 100%. */
  sleepFx?: boolean;
  sleepFxSize?: number;
  /** Chữ (các phần cách nhau bằng dấu cách), màu chữ, màu viền, độ dày viền (px; 0 = không viền). */
  sleepFxText?: string;
  sleepFxColor?: string;
  sleepFxOutlineColor?: string;
  sleepFxOutline?: number;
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
  /** scale riêng của 3 ảnh bổ sung; khóa thiếu = 100% */
  extraScales: Partial<Record<ExtraKey, number>>;
  /** đường dẫn các ảnh bổ sung ĐANG CÓ; model cũ → {} */
  extra: Partial<Record<ExtraKey, string>>;
}

export interface ModelsView {
  models: ModelView[];
  current: number | null;
  maxFileMb: number;
}

export interface IdleAction {
  /** số thứ tự động tác, tính từ 1 (idle_N.gif); 0 khi là ảnh chào */
  number: number;
  durationMs: number;
  /** khóa ảnh chào (wave / jump) khi đây là lời chào, không phải idle_N.gif */
  extra?: ExtraKey;
}

/** 7 ô ảnh bổ sung (khớp `ExtraSlot` trong models/files.rs). */
export type ExtraKey = "wave" | "jump" | "dizzy" | "sk_swing" | "sk_jump" | "sk_teleport" | "sk_fly";

export const EXTRA_KEYS: ExtraKey[] = ["wave", "jump", "dizzy", "sk_swing", "sk_jump", "sk_teleport", "sk_fly"];

/** Ô ảnh khả năng đặc biệt của từng kỹ năng (kỹ năng `none` không có ảnh). */
export const SKILL_EXTRA: Record<"swing" | "jump" | "teleport" | "fly", ExtraKey> = {
  swing: "sk_swing",
  jump: "sk_jump",
  teleport: "sk_teleport",
  fly: "sk_fly",
};

export const EXTRA_LABELS: Record<ExtraKey, { label: string; hint: string }> = {
  wave: {
    label: "Chào / vẫy tay",
    hint: "Phát khi mở ứng dụng và khi bạn quay lại sau một lúc không chạm. Nếu thiếu thì bỏ qua.",
  },
  jump: {
    label: "Nhảy cẫng",
    hint: "Cũng dùng để chào (chọn ngẫu nhiên giữa ảnh chào và nhảy cẫng nếu có cả hai). Nếu thiếu thì bỏ qua.",
  },
  sk_swing: {
    label: "Đu dây",
    hint: "Phát khi nhân vật đu tơ (bắn tơ rồi đu qua lại giữa hai tường hoặc thả dây từ trần). Nếu thiếu, nhân vật treo trên dây bằng ảnh đứng yên.",
  },
  sk_jump: { label: "Nhảy", hint: "Phát khi nhân vật nhảy. Kỹ năng này chưa có trong bản hiện tại; ảnh sẽ được dùng khi có." },
  sk_teleport: { label: "Dịch chuyển", hint: "Phát khi nhân vật dịch chuyển. Kỹ năng này chưa có trong bản hiện tại; ảnh sẽ được dùng khi có." },
  sk_fly: { label: "Bay", hint: "Phát khi nhân vật bay. Kỹ năng này chưa có trong bản hiện tại; ảnh sẽ được dùng khi có." },
  dizzy: {
    label: "Chóng mặt",
    hint: "Phát khi bạn cầm nhân vật rồi quay vòng tròn (hoặc gần tròn) liên tục. Nếu thiếu, dùng ảnh Sợ hãi.",
  },
};

export type SlotKind =
  | "idle_png"
  | "idle_gif"
  | "walk"
  | "roll"
  | "puzzled"
  | "angry"
  | "scare"
  | "drowsy"
  | "sleep"
  | ExtraKey;

/** URL webview đọc được (asset protocol) của file trên đĩa; `rev` để không dùng ảnh cũ. */
export const assetUrl = (path: string, rev: number) => `${convertFileSrc(path)}?v=${rev}`;

export const NO_LOOK: Look = { rotation: 0, flip: false };

/** Xoay/lật của ảnh `key` (khóa như trong `looks`). */
export const lookOf = (m: Pick<ModelView, "looks">, key: string): Look => m.looks?.[key] ?? NO_LOOK;

/** Giá trị CSS `transform` (lật trước, xoay sau); `undefined` khi không xoay, không lật. */
export const lookTransform = (l: Look): string | undefined =>
  l.rotation === 0 && !l.flip ? undefined : `rotate(${l.rotation}deg) scaleX(${l.flip ? -1 : 1})`;

/**
 * Hệ số lật ngang (1 hoặc -1) của cả sprite theo hướng nhìn hiện tại `facing` (+1 phải / -1 trái,
 * theo hệ trục sprite — Rust đã tính cả mặt bám). Chỉ model "mặt bên" mới lật; chính diện luôn 1.
 */
export const facingFlip = (
  m: Pick<ModelView, "walkStyle" | "sideFacesLeft"> | null | undefined,
  facing: 1 | -1,
): 1 | -1 => {
  if (!m || m.walkStyle !== "side") return 1;
  const natural = m.sideFacesLeft ? -1 : 1;
  return facing === natural ? 1 : -1;
};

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
  looks: m.looks,
  walkStyle: m.walkStyle ?? "front",
  sideFacesLeft: m.sideFacesLeft ?? false,
  webColor: m.webColor,
  webThickness: m.webThickness,
  webOpacity: m.webOpacity,
  webShape: m.webShape,
  extraScales: m.extraScales,
  sleepFx: m.sleepFx ?? true,
  sleepFxSize: m.sleepFxSize ?? 1,
  sleepFxText: m.sleepFxText ?? "Z z z",
  sleepFxColor: m.sleepFxColor ?? "#ffffff",
  sleepFxOutlineColor: m.sleepFxOutlineColor ?? "#3b3f8f",
  sleepFxOutline: m.sleepFxOutline ?? 1,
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