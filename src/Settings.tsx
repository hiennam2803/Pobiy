import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

type Mode = "bounce" | "stick";
type ActivityLevel = "high" | "normal" | "lazy";
interface Insets { left: number; right: number; top: number; bottom: number }
interface View {
    mode: Mode;
    insets: Insets;
    screenW: number;
    screenH: number;
    petW: number;
    petH: number;
    petSize: number;
    wander: boolean;
    activityLevel: ActivityLevel;
    webSwingEnabled: boolean;
    webSwingChance: number;
}

const MINI_W = 360; // chiều rộng khung thu nhỏ (= kích thước thật của màn hình)
const PAD = 36;     // lề quanh khung thật, để kéo cạnh ra NGOÀI được
const INSET_MIN = -400;

const clamp = (v: number, a: number, b: number) => Math.min(Math.max(v, a), b);

export default function Settings() {
    const [page, setPage] = useState<"main" | "area">("main");
    const [data, setData] = useState<View | null>(null);

    useEffect(() => {
        invoke<View>("get_settings").then(setData);
    }, []);

    if (!data) return <div className="settings">Đang tải…</div>;

    const setMode = (mode: Mode) => {
        setData({ ...data, mode });
        void invoke("set_mode", { mode });
    };

    const setWander = (enabled: boolean) => {
        setData((d) => (d ? { ...d, wander: enabled } : d));
        void invoke("set_wander", { enabled });
    };

    const setActivityLevel = (activityLevel: ActivityLevel) => {
        setData((d) => (d ? { ...d, activityLevel } : d));
        void invoke("set_activity_level", { activityLevel });
    };

    const setWebSwingEnabled = (enabled: boolean) => {
        setData((d) => (d ? { ...d, webSwingEnabled: enabled } : d));
        invoke("set_web_swing_settings", {
            enabled,
            chance: data.webSwingChance,
            commit: true,
        }).catch((error) => console.error("Không lưu được cài đặt đu tơ", error));
    };

    const setWebSwingChance = (chance: number, commit: boolean) => {
        setData((d) => (d ? { ...d, webSwingChance: chance } : d));
        invoke("set_web_swing_settings", {
            enabled: data.webSwingEnabled,
            chance,
            commit,
        }).catch((error) => console.error("Không lưu được xác suất đu tơ", error));
    };

    const changeSize = (size: number, commit: boolean) => {
        setData((d) => (d ? { ...d, petSize: size } : d));
        invoke<[number, number]>("set_size", { size, commit })
            .then(([w, h]) => setData((d) => (d ? { ...d, petW: w, petH: h } : d)))
            .catch(() => { });
    };

    if (page === "area") {
        return (
            <div className="settings">
                <button className="link" onClick={() => setPage("main")}>← Quay lại</button>
                <h2>Tỷ lệ màn hình</h2>
                <AreaEditor data={data} setInsets={(insets) => setData({ ...data, insets })} />
            </div>
        );
    }

    return (
        <div className="settings">
            <h2>Chế độ di chuyển</h2>
            <div className="modes">
                <button className={data.mode === "bounce" ? "on" : ""} onClick={() => setMode("bounce")}>
                    <b>Nảy</b>
                    <span>Rơi, nảy như bóng, trượt rồi dừng</span>
                </button>
                <button className={data.mode === "stick" ? "on" : ""} onClick={() => setMode("stick")}>
                    <b>Dính</b>
                    <span>Chạm sàn / tường / trần là bám luôn</span>
                </button>
            </div>

            <h2>Màn hình</h2>
            <button className="wide" onClick={() => setPage("area")}>
                Cài đặt tỷ lệ màn hình →
            </button>
            <h2>Kích thước pet</h2>
            <div className="sizerow">
                <input
                    type="range"
                    min={24}
                    max={200}
                    step={2}
                    value={data.petSize}
                    onChange={(e) => changeSize(+e.target.value, false)}
                    onPointerUp={(e) => changeSize(+e.currentTarget.value, true)}
                    onKeyUp={(e) => changeSize(+e.currentTarget.value, true)}
                />
                <b>{data.petSize}px</b>
            </div>
            <h2>Hành vi</h2>
            <div className="activity-levels" role="group" aria-label="Mức hoạt động">
                <button
                    className={data.activityLevel === "high" ? "on" : ""}
                    onClick={() => setActivityLevel("high")}
                >
                    <b>Nhiều</b>
                    <span>Hiện tại</span>
                </button>
                <button
                    className={data.activityLevel === "normal" ? "on" : ""}
                    onClick={() => setActivityLevel("normal")}
                >
                    <b>Bình thường</b>
                    <span>Nghỉ gấp 2</span>
                </button>
                <button
                    className={data.activityLevel === "lazy" ? "on" : ""}
                    onClick={() => setActivityLevel("lazy")}
                >
                    <b>Lười</b>
                    <span>Nghỉ gấp 4</span>
                </button>
            </div>
            <label className="check">
                <input
                    type="checkbox"
                    checked={data.wander}
                    onChange={(e) => setWander(e.target.checked)}
                />
                Tự đi lại dọc theo mặt đang bám
            </label>
            <h2>Đu tơ</h2>
            <label className="check">
                <input
                    type="checkbox"
                    checked={data.webSwingEnabled}
                    onChange={(e) => setWebSwingEnabled(e.target.checked)}
                />
                Cho phép nhện đu tơ
            </label>
            <div className="sizerow">
                <label htmlFor="web-swing-chance">Xác suất</label>
                <input
                    id="web-swing-chance"
                    type="range"
                    min={0}
                    max={100}
                    step={1}
                    value={data.webSwingChance}
                    disabled={!data.webSwingEnabled}
                    onChange={(e) => setWebSwingChance(+e.target.value, false)}
                    onPointerUp={(e) => setWebSwingChance(+e.currentTarget.value, true)}
                    onKeyUp={(e) => setWebSwingChance(+e.currentTarget.value, true)}
                />
                <b>{data.webSwingChance}%</b>
            </div>
            <p className="hint">Neo tơ cách tường 1/3 trần; có lực đẩy nhẹ và nhả cách đỉnh cú đu khoảng 10px.</p>
        </div>
    );
}

function AreaEditor({ data, setInsets }: { data: View; setInsets: (i: Insets) => void }) {
    const ins = data.insets;
    const k = MINI_W / data.screenW;
    const miniH = data.screenH * k;
    const drag = useRef<{ edge: keyof Insets; start: number; init: number } | null>(null);

    const send = (i: Insets, commit: boolean) =>
        invoke("set_insets", { insets: i, commit }).catch(() => { });

    const onDown = (edge: keyof Insets) => (e: React.PointerEvent<HTMLDivElement>) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        const horiz = edge === "left" || edge === "right";
        drag.current = { edge, start: horiz ? e.clientX : e.clientY, init: ins[edge] };
    };

    const onMove = (e: React.PointerEvent<HTMLDivElement>) => {
        const d = drag.current;
        if (!d) return;
        const horiz = d.edge === "left" || d.edge === "right";
        const delta = ((horiz ? e.clientX : e.clientY) - d.start) / k; // px mini → px thật
        const sign = d.edge === "left" || d.edge === "top" ? 1 : -1;
        const max = (horiz ? data.screenW : data.screenH) * 0.8;
        const next = { ...ins, [d.edge]: Math.round(clamp(d.init + sign * delta, INSET_MIN, max)) };
        setInsets(next);
        void send(next, false); // xem trước trực tiếp: pet rơi theo vùng mới
    };

    const onUp = () => {
        if (!drag.current) return;
        drag.current = null;
        void send(ins, true); // thả chuột → lưu file
    };

    const reset = () => {
        const zero = { left: 0, right: 0, top: 0, bottom: 0 };
        setInsets(zero);
        void send(zero, true);
    };

    const L = PAD + ins.left * k;
    const T = PAD + ins.top * k;
    const W = MINI_W - (ins.left + ins.right) * k;
    const H = miniH - (ins.top + ins.bottom) * k;
    const handle = (edge: keyof Insets, style: React.CSSProperties, cls: string) => (
        <div
            className={`handle ${cls}`}
            style={style}
            onPointerDown={onDown(edge)}
            onPointerMove={onMove}
            onPointerUp={onUp}
            onPointerCancel={onUp}
        />
    );

    return (
        <>
            <p className="hint">
                Khung nét đứt là <b>kích thước thật</b> của màn hình ({Math.round(data.screenW)}×
                {Math.round(data.screenH)}). Khung xanh bên trong là vùng pet được phép đi, kéo 4 cạnh để chỉnh.
                Kéo cạnh ra ngoài khung nét đứt nếu pet bị hụt khỏi mép màn hình.
            </p>
            <div className="mini" style={{ width: MINI_W + PAD * 2, height: miniH + PAD * 2 }}>
                <div className="real" style={{ left: PAD, top: PAD, width: MINI_W, height: miniH }} />
                <div className="area" style={{ left: L, top: T, width: Math.max(W, 4), height: Math.max(H, 4) }}>
                    <div
                        className="petbox"
                        style={{ width: Math.max(data.petW * k, 3), height: Math.max(data.petH * k, 3) }}
                    />
                </div>
                {handle("left", { left: L - 6, top: T, width: 12, height: Math.max(H, 4) }, "ew")}
                {handle("right", { left: L + W - 6, top: T, width: 12, height: Math.max(H, 4) }, "ew")}
                {handle("top", { left: L, top: T - 6, width: Math.max(W, 4), height: 12 }, "ns")}
                {handle("bottom", { left: L, top: T + H - 6, width: Math.max(W, 4), height: 12 }, "ns")}
            </div>
            <p className="values">
                Trái {ins.left} · Phải {ins.right} · Trên {ins.top} · Dưới {ins.bottom} px
            </p>
            <button className="wide" onClick={reset}>Đặt lại</button>
        </>
    );
}