import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import ModelSettings from "./ModelSettings";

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
    ceilingWebEnabled: boolean;
    ceilingWebChance: number;
    ceilingWebBreakChance: number;
    ceilingEdgeSwingEnabled: boolean;
    ceilingEdgeSwingChance: number;
    petFps: number;
    webFps: number;
    autoPause: boolean;
    autostart: boolean;
    windowPerch: boolean;
    sleepEnabled: boolean;
    sleepIdleMin: number;
    nightSleep: boolean;
    nightStart: number;
    nightEnd: number;
}

const FPS_MIN = 10;
const FPS_MAX = 144;

const MINI_W = 360; // chiều rộng khung thu nhỏ (= kích thước thật của màn hình)
const PAD = 36;     // lề quanh khung thật, để kéo cạnh ra NGOÀI được
const INSET_MIN = -400;

const clamp = (v: number, a: number, b: number) => Math.min(Math.max(v, a), b);

export default function Settings() {
    const [page, setPage] = useState<"main" | "area" | "models">("main");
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

    const setCeilingWebSettings = (
        enabled: boolean,
        chance: number,
        breakChance: number,
        commit: boolean,
    ) => {
        setData((d) =>
            (d ? { ...d, ceilingWebEnabled: enabled, ceilingWebChance: chance, ceilingWebBreakChance: breakChance } : d),
        );
        invoke("set_ceiling_web_settings", { enabled, chance, breakChance, commit }).catch((error) =>
            console.error("Không lưu được cài đặt đu tơ từ trần", error),
        );
    };

    const setCeilingEdgeSwingSettings = (enabled: boolean, chance: number, commit: boolean) => {
        setData((d) =>
            (d ? { ...d, ceilingEdgeSwingEnabled: enabled, ceilingEdgeSwingChance: chance } : d),
        );
        invoke("set_ceiling_edge_swing_settings", { enabled, chance, commit }).catch((error) =>
            console.error("Không lưu được cài đặt đu từ trần sang cạnh", error),
        );
    };

    const changeFps = (petFps: number, webFps: number, commit: boolean) => {
        setData((d) => (d ? { ...d, petFps, webFps } : d));
        invoke("set_fps", { petFps, webFps, commit }).catch((error) =>
            console.error("Không lưu được FPS", error),
        );
    };

    const setWindowPerch = (enabled: boolean) => {
        setData((d) => (d ? { ...d, windowPerch: enabled } : d));
        void invoke("set_window_perch", { enabled });
    };

    const changeSleep = (
        patch: Partial<Pick<View, "sleepEnabled" | "sleepIdleMin" | "nightSleep" | "nightStart" | "nightEnd">>,
    ) => {
        if (!data) return;
        const next = { ...data, ...patch };
        setData(next);
        void invoke("set_sleep_settings", {
            enabled: next.sleepEnabled,
            idleMin: next.sleepIdleMin,
            nightSleep: next.nightSleep,
            nightStart: next.nightStart,
            nightEnd: next.nightEnd,
        });
    };

    const setAutoPause = (enabled: boolean) => {
        setData((d) => (d ? { ...d, autoPause: enabled } : d));
        void invoke("set_auto_pause", { enabled });
    };

    const setAutostart = (enabled: boolean) => {
        setData((d) => (d ? { ...d, autostart: enabled } : d));
        invoke<boolean>("set_autostart", { enabled })
            .then((actual) => setData((d) => (d ? { ...d, autostart: actual } : d)))
            .catch((error) => {
                console.error("Không đổi được tự khởi động", error);
                setData((d) => (d ? { ...d, autostart: !enabled } : d));
            });
    };

    const changeSize = (size: number, commit: boolean) => {
        setData((d) => (d ? { ...d, petSize: size } : d));
        invoke<[number, number]>("set_size", { size, commit })
            .then(([w, h]) => setData((d) => (d ? { ...d, petW: w, petH: h } : d)))
            .catch(() => { });
    };

    if (page === "models") {
        return (
            <div className="settings">
                <ModelSettings onBack={() => setPage("main")} />
            </div>
        );
    }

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
            <h2>Mô hình nhân vật</h2>
            <button className="wide" onClick={() => setPage("models")}>
                Thay model, thêm model mới →
            </button>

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
            <h2>Cửa sổ và giấc ngủ</h2>
            <label className="check">
                <input
                    type="checkbox"
                    checked={data.windowPerch}
                    onChange={(e) => setWindowPerch(e.target.checked)}
                />
                Đáp lên mép trên cửa sổ đang mở (khi rơi hoặc đu tơ xong)
            </label>
            <label className="check">
                <input
                    type="checkbox"
                    checked={data.sleepEnabled}
                    onChange={(e) => changeSleep({ sleepEnabled: e.target.checked })}
                />
                Cho phép buồn ngủ / ngủ
            </label>
            <div className="sizerow">
                <label htmlFor="sleep-idle">Buồn ngủ sau</label>
                <input
                    id="sleep-idle"
                    type="number"
                    min={0}
                    max={600}
                    disabled={!data.sleepEnabled}
                    value={data.sleepIdleMin}
                    onChange={(e) =>
                        changeSleep({ sleepIdleMin: Math.max(0, Math.min(600, Math.round(+e.target.value) || 0)) })
                    }
                />
                <b>phút không ai chạm (0 = tắt)</b>
            </div>
            <label className="check">
                <input
                    type="checkbox"
                    checked={data.nightSleep}
                    disabled={!data.sleepEnabled}
                    onChange={(e) => changeSleep({ nightSleep: e.target.checked })}
                />
                Ngủ ban đêm
            </label>
            <div className="sizerow">
                <label htmlFor="night-start">Từ</label>
                <input
                    id="night-start"
                    type="number"
                    min={0}
                    max={23}
                    disabled={!data.sleepEnabled || !data.nightSleep}
                    value={data.nightStart}
                    onChange={(e) =>
                        changeSleep({ nightStart: Math.max(0, Math.min(23, Math.round(+e.target.value) || 0)) })
                    }
                />
                <label htmlFor="night-end">giờ, đến</label>
                <input
                    id="night-end"
                    type="number"
                    min={0}
                    max={23}
                    disabled={!data.sleepEnabled || !data.nightSleep}
                    value={data.nightEnd}
                    onChange={(e) =>
                        changeSleep({ nightEnd: Math.max(0, Math.min(23, Math.round(+e.target.value) || 0)) })
                    }
                />
                <b>giờ</b>
            </div>
            <p className="hint">Bấm hoặc nhấc pet lên là nó tỉnh. Khung giờ có thể qua nửa đêm (ví dụ 23 → 6). Ngủ và buồn ngủ cần thêm sleep.gif / drowsy.gif ở Cài đặt → Mô hình nhân vật.</p>
            <h2>Hệ thống</h2>
            <label className="check">
                <input
                    type="checkbox"
                    checked={data.autostart}
                    onChange={(e) => setAutostart(e.target.checked)}
                />
                Tự khởi động cùng Windows
            </label>
            <label className="check">
                <input
                    type="checkbox"
                    checked={data.autoPause}
                    onChange={(e) => setAutoPause(e.target.checked)}
                />
                Tự ẩn khi có ứng dụng toàn màn hình hoặc khi khóa máy
            </label>
            <p className="hint">Khi ẩn, pet dừng hẳn nên gần như không tốn CPU; hết toàn màn hình thì tự hiện lại. Tự khởi động chỉ đúng với bản đã cài (build), không phải bản chạy `tauri dev`.</p>
            <h2>Hiệu năng (FPS)</h2>
            <div className="sizerow">
                <label htmlFor="pet-fps">Nhện</label>
                <input
                    id="pet-fps"
                    type="range"
                    min={FPS_MIN}
                    max={FPS_MAX}
                    step={1}
                    value={data.petFps}
                    onChange={(e) => changeFps(+e.target.value, data.webFps, false)}
                    onPointerUp={(e) => changeFps(+e.currentTarget.value, data.webFps, true)}
                    onKeyUp={(e) => changeFps(+e.currentTarget.value, data.webFps, true)}
                />
                <b>{data.petFps} FPS</b>
            </div>
            <div className="sizerow">
                <label htmlFor="web-fps">Tơ nhện</label>
                <input
                    id="web-fps"
                    type="range"
                    min={FPS_MIN}
                    max={FPS_MAX}
                    step={1}
                    value={data.webFps}
                    onChange={(e) => changeFps(data.petFps, +e.target.value, false)}
                    onPointerUp={(e) => changeFps(data.petFps, +e.currentTarget.value, true)}
                    onKeyUp={(e) => changeFps(data.petFps, +e.currentTarget.value, true)}
                />
                <b>{data.webFps} FPS</b>
            </div>
            <p className="hint">FPS thấp hơn thì tốn ít CPU hơn. Mặc định 60; thử 30 nếu muốn nhẹ hơn nữa.</p>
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
                Cho phép nhện đu tơ từ tường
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
            <p className="hint">Nhện bám tường có thể đu về phía bên kia.</p>
            <h2>Đu tơ từ trần</h2>
            <label className="check">
                <input
                    type="checkbox"
                    checked={data.ceilingWebEnabled}
                    onChange={(e) =>
                        setCeilingWebSettings(
                            e.target.checked,
                            data.ceilingWebChance,
                            data.ceilingWebBreakChance,
                            true,
                        )
                    }
                />
                Cho phép nhện thả tơ từ trần
            </label>
            <div className="sizerow">
                <label htmlFor="ceiling-web-chance">Xác suất</label>
                <input
                    id="ceiling-web-chance"
                    type="range"
                    min={0}
                    max={100}
                    step={1}
                    value={data.ceilingWebChance}
                    disabled={!data.ceilingWebEnabled}
                    onChange={(e) =>
                        setCeilingWebSettings(
                            data.ceilingWebEnabled,
                            +e.target.value,
                            data.ceilingWebBreakChance,
                            false,
                        )
                    }
                    onPointerUp={(e) =>
                        setCeilingWebSettings(
                            data.ceilingWebEnabled,
                            +e.currentTarget.value,
                            data.ceilingWebBreakChance,
                            true,
                        )
                    }
                    onKeyUp={(e) =>
                        setCeilingWebSettings(
                            data.ceilingWebEnabled,
                            +e.currentTarget.value,
                            data.ceilingWebBreakChance,
                            true,
                        )
                    }
                />
                <b>{data.ceilingWebChance}%</b>
            </div>
            <div className="sizerow">
                <label htmlFor="ceiling-web-break-chance">Tỷ lệ đứt dây</label>
                <input
                    id="ceiling-web-break-chance"
                    type="range"
                    min={0}
                    max={100}
                    step={1}
                    value={data.ceilingWebBreakChance}
                    disabled={!data.ceilingWebEnabled}
                    onChange={(e) =>
                        setCeilingWebSettings(
                            data.ceilingWebEnabled,
                            data.ceilingWebChance,
                            +e.target.value,
                            false,
                        )
                    }
                    onPointerUp={(e) =>
                        setCeilingWebSettings(
                            data.ceilingWebEnabled,
                            data.ceilingWebChance,
                            +e.currentTarget.value,
                            true,
                        )
                    }
                    onKeyUp={(e) =>
                        setCeilingWebSettings(
                            data.ceilingWebEnabled,
                            data.ceilingWebChance,
                            +e.currentTarget.value,
                            true,
                        )
                    }
                />
                <b>{data.ceilingWebBreakChance}%</b>
            </div>
            <p className="hint">Không chờ trước khi thả; dây dài tối đa 2/5 màn hình.</p>
            <h2>Đu từ sàn lên trần</h2>
            <label className="check">
                <input
                    type="checkbox"
                    checked={data.ceilingEdgeSwingEnabled}
                    onChange={(e) =>
                        setCeilingEdgeSwingSettings(e.target.checked, data.ceilingEdgeSwingChance, true)
                    }
                />
                Cho phép nhện bắn tơ từ sàn lên trần
            </label>
            <div className="sizerow">
                <label htmlFor="ceiling-edge-swing-chance">Xác suất</label>
                <input
                    id="ceiling-edge-swing-chance"
                    type="range"
                    min={0}
                    max={100}
                    step={1}
                    value={data.ceilingEdgeSwingChance}
                    disabled={!data.ceilingEdgeSwingEnabled}
                    onChange={(e) =>
                        setCeilingEdgeSwingSettings(data.ceilingEdgeSwingEnabled, +e.target.value, false)
                    }
                    onPointerUp={(e) =>
                        setCeilingEdgeSwingSettings(
                            data.ceilingEdgeSwingEnabled,
                            +e.currentTarget.value,
                            true,
                        )
                    }
                    onKeyUp={(e) =>
                        setCeilingEdgeSwingSettings(
                            data.ceilingEdgeSwingEnabled,
                            +e.currentTarget.value,
                            true,
                        )
                    }
                />
                <b>{data.ceilingEdgeSwingChance}%</b>
            </div>
            <p className="hint">Nhện chọn điểm neo ngẫu nhiên trong 2/3 giữa của trần; quỹ đạo được giữ trong vùng màn hình làm việc.</p>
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
