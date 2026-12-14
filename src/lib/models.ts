import { convertFileSrc } from "@tauri-apps/api/core";
import type { WebShape } from "./webStyle";

// Kiểu dữ liệu khớp với `ModelView` / `ModelsView` / `IdleAction` trong src-tauri/src/models.rs.

/** Xoay (độ, -180..180) và lật ngang của một ảnh (khớp `Look` bên Rust). */
export interface Look {
  rotation: number;
  flip: boolean;
}

/** Góc nhìn (khớp `WalkStyle` bên Rust), dùng chung cho đi bộ, đu dây và mọi khả năng đặc biệt: chính diện hoặc nhìn nghiêng (mặt bên). */
export type WalkStyle = "front" | "side";

export interface ModelView {
  id: number;
  name: string;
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
  /** góc nhìn: "front" = chính diện (không lật theo hướng di chuyển), "side" = mặt bên (lật theo hướng đi / đu) */
  walkStyle: WalkStyle;
  /** chỉ dùng khi walkStyle = "side": ảnh gốc đang nhìn sang trái (false = sang phải) */
  sideFacesLeft: boolean;
  /**
   * Điểm sợi tơ dính vào nhân vật khi đu dây, dời so với chỗ mặc định (% cạnh ảnh đu dây): X dương = sang phải
   * (góc nhìn "mặt bên": về phía nhân vật nhìn), Y dương = lên trên. Thiếu = 0.
   */
  swingAnchorX?: number;
  swingAnchorY?: number;
  /** Hiệu ứng ngủ (chữ ZZZ trên đầu khi ngủ) và cỡ của nó (1 = 100%). Thiếu = bật, 100%. */
  sleepFx?: boolean;
  sleepFxSize?: number;
  /** Chữ (các phần cách nhau bằng dấu cách), màu chữ, màu viền, độ dày viền (px; 0 = không viền). */
  sleepFxText?: string;
  sleepFxColor?: string;
  sleepFxOutlineColor?: string;
  sleepFxOutline?: number;
  /** Dịch vị trí so với góc trên bên phải ảnh nhân vật (% cạnh ảnh, theo hệ trục nhân vật: X+ = phải, Y+ = lên). Thiếu = 0. */
  sleepFxX?: number;
  sleepFxY?: number;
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

/** 8 ô ảnh bổ sung (khớp `ExtraSlot` trong models/files.rs). */
export type ExtraKey = "wave" | "jump" | "dizzy" | "sk_swing" | "sk_teleport" | "sk_fly" | "wake";

export const EXTRA_KEYS: ExtraKey[] = ["wave", "jump", "dizzy", "sk_swing", "sk_teleport", "sk_fly", "wake"];

/** Ô ảnh khả năng đặc biệt của từng kỹ năng (kỹ năng `none` không có ảnh). */
export const SKILL_EXTRA: Record<"swing" | "teleport" | "fly", ExtraKey> = {
  swing: "sk_swing",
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
  sk_teleport: { label: "Dịch chuyển", hint: "Phát đủ một vòng ở chỗ nhân vật biến mất, rồi phát NGƯỢC một vòng ở chỗ hiện ra. Không có ảnh này thì nhân vật chỉ mờ đi rồi hiện lại." },
  sk_fly: {
    label: "Bay",
    hint: "Phát khi nhân vật bay vòng cung từ cạnh màn hình này sang cạnh khác; ảnh tự xoay theo đường bay nên hãy vẽ nhân vật ở tư thế bay, mũi hướng sang phải (hoặc bật “quay mặt sang trái” ở Góc nhìn). Nếu thiếu, dùng ảnh đứng yên.",
  },
  wake: {
    label: "Thức dậy",
    hint: "Phát một vòng khi nhân vật tỉnh dậy sau khi ngủ (bị bấm hoặc hết đêm), rồi mới tới lời chào (vẫy tay hoặc nhảy cẫng, chọn ngẫu nhiên). Nếu thiếu thì bỏ qua, chào luôn.",
  },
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

/** Góc xoay sprite khi đu dây: có ảnh đu dây riêng thì giữ nguyên tư thế người vẽ, chưa có thì ảnh đứng yên lật ngược. */
export const swingRotation = (m: Pick<ModelView, "extra"> | null | undefined): 0 | 180 => (m?.extra?.sk_swing ? 0 : 180);

/** Góc xoay khi đang bay do Rust gửi qua "pet-fly" (độ, theo chiều kim đồng hồ): xoay theo đúng đường cong bay. */
export interface FlyPose {
  /** ảnh nhìn nghiêng: mũi nhân vật chỉ đúng hướng bay */
  side: number;
  /** ảnh chính diện: chỉ nghiêng nhẹ về phía đang bay ngang */
  lean: number;
  /** hướng nhìn trên màn hình (+1 phải / -1 trái), cố định cả chuyến bay */
  dir: 1 | -1;
}

/** Góc xoay áp lên sprite khi bay: kiểu "mặt bên" xoay theo hướng bay, kiểu "chính diện" chỉ nghiêng nhẹ. */
export const flyAngle = (m: Pick<ModelView, "walkStyle"> | null | undefined, p: FlyPose): number =>
  m?.walkStyle === "side" ? p.side : p.lean;

/** Góc tương đương `target` (cộng/trừ bội của 360°) gần `ref` nhất, để chuyển góc luôn xoay đường ngắn nhất. */
export const nearestAngle = (target: number, ref: number): number => target + 360 * Math.round((ref - target) / 360);

/** Hướng đu trên MÀN HÌNH (+1 phải / -1 trái) → hướng theo hệ trục sprite để đưa vào `facingFlip`. */
export const swingFacing = (m: Pick<ModelView, "extra"> | null | undefined, dir: 1 | -1): 1 | -1 =>
  swingRotation(m) === 180 ? (dir === 1 ? -1 : 1) : dir;

/**
 * Cạnh ảnh theo % cạnh cửa sổ: scale cuối = cỡ gốc × scale model × scale animation; cửa sổ đã nới theo
 * scale lớn nhất (windowRatio) nên ảnh lớn nhất vừa khít. Dùng chung cho cửa sổ nhân vật và bản xem trước.
 */
export const percentOf = (m: Pick<ModelView, "scale" | "windowRatio">, animScale: number): number =>
  Math.min(100, (100 * m.scale * animScale) / m.windowRatio);

/** Góc xoay hình theo mặt đang bám (chân luôn hướng vào mặt bám). */
export type SurfaceName = "floor" | "left" | "right" | "ceiling";
export const SURFACE_ROTATION: Record<SurfaceName, number> = {
  floor: 0,
  left: 90,
  right: -90,
  ceiling: 180,
};

/** Phần thông số gửi lên Rust (`ModelConfig`). */
export const toParams = (m: ModelView) => ({
  id: m.id,
  name: m.name,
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
  swingAnchorX: m.swingAnchorX ?? 0,
  swingAnchorY: m.swingAnchorY ?? 0,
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
  sleepFxX: m.sleepFxX ?? 0,
  sleepFxY: m.sleepFxY ?? 0,
});


export const displayModelName = (model: Pick<ModelView, "id" | "name">) => {
  const name = model.name.trim();
  return !name || name === `Model ${model.id}` ? `Nhân vật ${model.id}` : name;
};