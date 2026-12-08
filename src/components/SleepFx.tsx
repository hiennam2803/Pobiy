import type { CSSProperties, PointerEvent as ReactPointerEvent, Ref } from "react";
import "../styles/sleepfx.css";

export const SLEEP_FX_DEFAULTS = {
    text: "Z z z",
    color: "#ffffff",
    outlineColor: "#3b3f8f",
    outline: 1,
    x: 0,
    y: 0,
};

/** Giới hạn dịch vị trí (% cạnh ảnh nhân vật) — khớp SLEEP_FX_OFFSET_MAX bên Rust. */
export const SLEEP_FX_OFFSET_MAX = 100;

export interface SleepFxStyle {
    /** 1 = 100% */
    size?: number;
    /** các phần cách nhau bằng dấu cách bay lên lần lượt */
    text?: string;
    color?: string;
    outlineColor?: string;
    /** độ dày viền (px), 0 = không viền */
    outline?: number;
    /** dịch vị trí so với góc trên bên phải ảnh nhân vật (% cạnh ảnh, theo hệ trục nhân vật): X+ phải, Y+ lên */
    x?: number;
    y?: number;
}

/** Lấy phần cấu hình hiệu ứng ngủ từ model (thiếu thì dùng mặc định). */
export const fxStyleOf = (m: {
    sleepFxSize?: number;
    sleepFxText?: string;
    sleepFxColor?: string;
    sleepFxOutlineColor?: string;
    sleepFxOutline?: number;
    sleepFxX?: number;
    sleepFxY?: number;
}): SleepFxStyle => ({
    size: m.sleepFxSize ?? 1,
    text: m.sleepFxText,
    color: m.sleepFxColor,
    outlineColor: m.sleepFxOutlineColor,
    outline: m.sleepFxOutline,
    x: m.sleepFxX,
    y: m.sleepFxY,
});

interface SleepFxProps extends SleepFxStyle {
    /** góc xoay của lớp chứa (độ) và hệ số lật (1/-1): chữ tự xoay/lật ngược lại để luôn thẳng, không bị soi gương */
    rotation?: number;
    flip?: 1 | -1;
    /** có truyền thì chữ bắt được chuột để kéo đổi vị trí (bản xem trước trong cài đặt) */
    onGrab?: (e: ReactPointerEvent<HTMLDivElement>) => void;
}

/** Chữ bay lên ở góc trên bên phải khung cha (khung cha cần `position: relative; container-type: size`).
 *  Chữ nhỏ → to, lệch nhịp nhau. Thường dùng qua `SleepFxLayer` để bám theo ảnh nhân vật. */
export default function SleepFx({
    size = 1,
    text,
    color,
    outlineColor,
    outline,
    x,
    y,
    rotation = 0,
    flip = 1,
    onGrab,
}: SleepFxProps) {
    const parts = (text?.trim() ? text : SLEEP_FX_DEFAULTS.text).split(/\s+/).filter(Boolean).slice(0, 8);
    const n = parts.length;
    const style = {
        "--fx": size,
        "--fx-color": color ?? SLEEP_FX_DEFAULTS.color,
        "--fx-outline-color": outlineColor ?? SLEEP_FX_DEFAULTS.outlineColor,
        "--fx-outline": outline ?? SLEEP_FX_DEFAULTS.outline,
        "--fx-x": x ?? SLEEP_FX_DEFAULTS.x,
        "--fx-y": y ?? SLEEP_FX_DEFAULTS.y,
        // Lớp cha xoay R(θ)·S(flip). Con xoay R(a)·S(flip) với a = -θ (không lật) hoặc +θ (có lật) thì hai phép
        // triệt tiêu hẳn: khung chữ nằm đúng chỗ đã xoay nhưng đứng thẳng, không bị lật gương.
        rotate: `${flip === -1 ? rotation : -rotation}deg`,
        scale: `${flip} 1`,
    } as CSSProperties;
    return (
        <div
            className={`sleepfx${onGrab ? " grab" : ""}`}
            style={style}
            aria-hidden={onGrab ? undefined : "true"}
            onPointerDown={onGrab}
        >
            {parts.map((p, i) => (
                <span
                    key={i}
                    style={{
                        // nhỏ → to dần; chỉ có 1 phần thì cỡ đầy đủ
                        fontSize: `${n === 1 ? 1 : 0.6 + (0.4 * i) / (n - 1)}em`,
                        animationDelay: `${(i * 2.1) / n}s`,
                    }}
                >
                    {p}
                </span>
            ))}
        </div>
    );
}

interface SleepFxLayerProps extends SleepFxStyle {
    /** cạnh ảnh nhân vật theo % cạnh cửa sổ (`percentOf`), để chữ bám đúng góc ảnh chứ không phải góc cửa sổ */
    percent: number;
    /** góc xoay theo mặt bám (độ) và hệ số lật ngang, giống lớp `.sprite` của nhân vật */
    rotation?: number;
    flip?: 1 | -1;
    boxRef?: Ref<HTMLDivElement>;
    onGrab?: (e: ReactPointerEvent<HTMLDivElement>) => void;
}

/**
 * Hiệu ứng ngủ gắn vào ảnh ngủ: cùng một lớp xoay/lật với ảnh nên đi theo nhân vật lên tường, trần;
 * khung `.sleepfx-box` trùng khít khung ảnh (đáy – giữa cửa sổ), nên góc trên bên phải luôn là đầu nhân vật.
 * Dùng chung cho cửa sổ nhân vật và bản xem trước trong cài đặt để hai nơi luôn khớp nhau.
 */
export function SleepFxLayer({ percent, rotation = 0, flip = 1, boxRef, onGrab, ...fx }: SleepFxLayerProps) {
    return (
        <div className="sleepfx-rot" style={{ rotate: `${rotation}deg`, scale: `${flip} 1` }}>
            <div className="sleepfx-box" ref={boxRef} style={{ width: `${percent}%`, height: `${percent}%` }}>
                <SleepFx {...fx} rotation={rotation} flip={flip} onGrab={onGrab} />
            </div>
        </div>
    );
}