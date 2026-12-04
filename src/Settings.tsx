import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWindow } from "@tauri-apps/api/window";
import pobiyIcon from "./pobiycolor.png";
import ModelSettings from "./ModelSettings";
import SkillsPage from "./SkillsPage";
import type { ActivityLevel, Insets, Mode, SkillChoice, View } from "./settingsTypes";
import {
    Card,
    ChoiceCards,
    Icon,
    Note,
    NumberField,
    PageHeader,
    Row,
    Slider,
    Toggle,
} from "./ui";

type PageId = "character" | "behavior" | "skills" | "system";

const PAGES: { id: PageId; label: string; icon: string }[] = [
    { id: "character", label: "Nhân vật", icon: "character" },
    { id: "behavior", label: "Hành vi", icon: "move" },
    { id: "skills", label: "Kỹ năng", icon: "skill" },
    { id: "system", label: "Hệ thống", icon: "system" },
];

const FPS_MIN = 10;
const FPS_MAX = 144;

const MINI_W = 420; // chiều rộng khung thu nhỏ (= kích thước thật của màn hình)
const PAD = 34;     // lề quanh khung thật, để kéo cạnh ra NGOÀI được
const INSET_MIN = -400;

const clamp = (v: number, a: number, b: number) => Math.min(Math.max(v, a), b);

const logError = (what: string) => (error: unknown) => console.error(what, error);

function WindowTitleBar() {
    const [maximized, setMaximized] = useState(false);

    useEffect(() => {
        const win = getCurrentWindow();
        let disposed = false;
        let unlisten: (() => void) | undefined;
        const syncMaximized = () => {
            win.isMaximized()
                .then((value) => {
                    if (!disposed) setMaximized(value);
                })
                .catch(logError("Không đọc được trạng thái cửa sổ"));
        };

        syncMaximized();
        win.onResized(syncMaximized)
            .then((stop) => {
                if (disposed) stop();
                else unlisten = stop;
            })
            .catch(logError("Không theo dõi được kích thước cửa sổ"));

        return () => {
            disposed = true;
            unlisten?.();
        };
    }, []);

    const win = getCurrentWindow();
    const dragWindow = (event: React.MouseEvent<HTMLDivElement>) => {
        if (event.button === 0) {
            win.startDragging().catch(logError("Không kéo được cửa sổ"));
        }
    };

    return (
        <div
            className="window-titlebar"
            onMouseDown={dragWindow}
            onDoubleClick={() => win.toggleMaximize().catch(logError("Không đổi được kích thước cửa sổ"))}
        >
            <div className="window-titlebar-brand">
                <img src={pobiyIcon} alt="" draggable={false} />
                <span>POBIY – Cài đặt</span>
            </div>
            <div
                className="window-titlebar-actions"
                onMouseDown={(event) => event.stopPropagation()}
                onDoubleClick={(event) => event.stopPropagation()}
            >
                <button
                    className="window-titlebar-button"
                    aria-label="Thu nhỏ"
                    title="Thu nhỏ"
                    onClick={() => win.minimize().catch(logError("Không thu nhỏ được cửa sổ"))}
                >
                    <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10" /></svg>
                </button>
                <button
                    className="window-titlebar-button"
                    aria-label={maximized ? "Khôi phục" : "Phóng to"}
                    title={maximized ? "Khôi phục" : "Phóng to"}
                    onClick={() => win.toggleMaximize().catch(logError("Không đổi được kích thước cửa sổ"))}
                >
                    {maximized
                        ? <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 5h8v8H5z" /><path d="M3 11V3h8" /></svg>
                        : <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="3.5" y="3.5" width="9" height="9" /></svg>}
                </button>
                <button
                    className="window-titlebar-button close"
                    aria-label="Đóng"
                    title="Đóng"
                    onClick={() => win.close().catch(logError("Không đóng được cửa sổ"))}
                >
                    <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4 4 8 8M12 4l-8 8" /></svg>
                </button>
            </div>
        </div>
    );
}

export default function Settings() {
    const [page, setPage] = useState<PageId>("character");
    const [data, setData] = useState<View | null>(null);
    const [loadError, setLoadError] = useState("");
    const [appVersion, setAppVersion] = useState("");
    const [checkingUpdate, setCheckingUpdate] = useState(false);

    useEffect(() => {
        invoke<View>("get_settings")
            .then(setData)
            .catch((e) => setLoadError(String(e)));
    }, []);

    useEffect(() => {
        getVersion().then(setAppVersion).catch(logError("Không đọc được phiên bản"));
    }, []);

    // Thả file ra ngoài ô thả sẽ khiến webview mở file ảnh thay cho trang → chặn.
    useEffect(() => {
        const stop = (e: DragEvent) => e.preventDefault();
        window.addEventListener("dragover", stop);
        window.addEventListener("drop", stop);
        return () => {
            window.removeEventListener("dragover", stop);
            window.removeEventListener("drop", stop);
        };
    }, []);

    if (!data) {
        return (
            <div className="settings splash">
                {loadError ? <p className="merror">Không đọc được cài đặt: {loadError}</p> : <p>Đang tải…</p>}
            </div>
        );
    }

    const update = (patch: Partial<View>) => setData((d) => (d ? { ...d, ...patch } : d));

    const setMode = (mode: Mode) => {
        update({ mode });
        void invoke("set_mode", { mode }).catch(logError("Không đổi được chế độ"));
    };

    const setSkill = (skill: SkillChoice) => {
        update({ skill });
        void invoke("set_skill", { skill }).catch(logError("Không đổi được kỹ năng"));
    };

    const setActivityLevel = (activityLevel: ActivityLevel) => {
        update({ activityLevel });
        void invoke("set_activity_level", { activityLevel }).catch(logError("Không đổi được mức hoạt động"));
    };

    const setWebSwing = (enabled: boolean, chance: number, commit: boolean) => {
        update({ webSwingEnabled: enabled, webSwingChance: chance });
        invoke("set_web_swing_settings", { enabled, chance, commit }).catch(
            logError("Không lưu được cài đặt đu tơ"),
        );
    };

    const setCeilingWeb = (enabled: boolean, chance: number, breakChance: number, commit: boolean) => {
        update({
            ceilingWebEnabled: enabled,
            ceilingWebChance: chance,
            ceilingWebBreakChance: breakChance,
        });
        invoke("set_ceiling_web_settings", { enabled, chance, breakChance, commit }).catch(
            logError("Không lưu được cài đặt thả tơ từ trần"),
        );
    };

    const setCeilingEdge = (enabled: boolean, chance: number, commit: boolean) => {
        update({ ceilingEdgeSwingEnabled: enabled, ceilingEdgeSwingChance: chance });
        invoke("set_ceiling_edge_swing_settings", { enabled, chance, commit }).catch(
            logError("Không lưu được cài đặt bắn tơ lên trần"),
        );
    };

    const changeFps = (petFps: number, webFps: number, commit: boolean) => {
        update({ petFps, webFps });
        invoke("set_fps", { petFps, webFps, commit }).catch(logError("Không lưu được FPS"));
    };

    const setWindowPerch = (enabled: boolean) => {
        update({ windowPerch: enabled });
        void invoke("set_window_perch", { enabled }).catch(logError("Không đổi được đáp lên cửa sổ"));
    };

    const changeSleep = (
        patch: Partial<Pick<View, "sleepEnabled" | "sleepIdleMin" | "nightSleep" | "nightStart" | "nightEnd">>,
    ) => {
        const next = { ...data, ...patch };
        setData(next);
        invoke("set_sleep_settings", {
            enabled: next.sleepEnabled,
            idleMin: next.sleepIdleMin,
            nightSleep: next.nightSleep,
            nightStart: next.nightStart,
            nightEnd: next.nightEnd,
        }).catch(logError("Không lưu được cài đặt giấc ngủ"));
    };

    const setAutoPause = (enabled: boolean) => {
        update({ autoPause: enabled });
        void invoke("set_auto_pause", { enabled }).catch(logError("Không đổi được tự ẩn"));
    };

    const setAutostart = (enabled: boolean) => {
        update({ autostart: enabled });
        invoke<boolean>("set_autostart", { enabled })
            .then((actual) => update({ autostart: actual }))
            .catch((error) => {
                console.error("Không đổi được tự khởi động", error);
                update({ autostart: !enabled });
            });
    };

    // Hộp thoại hỏi "Cập nhật / Để sau" do Rust hiển thị; ở đây chỉ chờ xong để mở lại nút.
    const checkUpdate = () => {
        setCheckingUpdate(true);
        invoke<string>("check_for_updates")
            .catch(logError("Không kiểm tra được cập nhật"))
            .finally(() => setCheckingUpdate(false));
    };

    const changeSize = (size: number, commit: boolean) => {
        update({ petSize: size });
        invoke<[number, number]>("set_size", { size, commit })
            .then(([w, h]) => update({ petW: w, petH: h }))
            .catch(logError("Không đổi được kích thước pet"));
    };

    return (
        <div className="settings">
            <WindowTitleBar />
            <header className="topbar">
                <div className="brand">
                    <img className="brand-mark" src={pobiyIcon} alt="POBIY" draggable={false} />
                    <div>
                        <b>POBIY</b>
                        <span>Cài đặt</span>
                    </div>
                </div>
                <nav aria-label="Mục cài đặt" style={{ "--i": PAGES.findIndex((p) => p.id === page) } as React.CSSProperties}>
                    <span className="nav-pill" aria-hidden="true" />
                    {PAGES.map((p) => (
                        <button
                            key={p.id}
                            className={`nav${p.id === page ? " on" : ""}`}
                            aria-current={p.id === page ? "page" : undefined}
                            onClick={() => setPage(p.id)}
                        >
                            <span className="nav-ico">
                                <Icon name={p.icon} size={17} />
                            </span>
                            <span className="nav-label">{p.label}</span>
                        </button>
                    ))}
                </nav>
            </header>

            <main className="content" key={page}>
                {page === "character" && (
                    <ModelSettings
                        petSize={data.petSize}
                        petBox={`${Math.round(data.petW)}×${Math.round(data.petH)} px`}
                        onPetSize={changeSize}
                    />
                )}

                {page === "behavior" && (
                    <>
                        <PageHeader
                            title="Hành vi"
                            desc="Pet di chuyển thế nào, được đi đâu và khi nào đi ngủ."
                        />

                        <h2 className="group-title">Di chuyển</h2>
                        <Card title="Chế độ bám" desc="Cách pet rơi và bám vào sàn, tường, trần.">
                            <ChoiceCards<Mode>
                                label="Chế độ di chuyển"
                                value={data.mode}
                                onChange={setMode}
                                options={[
                                    { value: "bounce", title: "Nảy", desc: "Rơi, nảy như bóng, trượt rồi dừng" },
                                    { value: "stick", title: "Dính", desc: "Chạm sàn / tường / trần là bám luôn" },
                                ]}
                            />
                        </Card>
                        <Card title="Mức hoạt động" desc="Thời gian pet nghỉ giữa các lần đi lại.">
                            <ChoiceCards<ActivityLevel>
                                label="Mức hoạt động"
                                value={data.activityLevel}
                                onChange={setActivityLevel}
                                options={[
                                    { value: "high", title: "Nhiều", desc: "Nghỉ ngắn nhất" },
                                    { value: "normal", title: "Bình thường", desc: "Nghỉ gấp 2" },
                                    { value: "lazy", title: "Lười", desc: "Nghỉ gấp 4" },
                                ]}
                            />
                        </Card>

                        <h2 className="group-title">Vùng hoạt động</h2>
                        <Card
                            title="Giới hạn trên màn hình"
                            desc="Kéo 4 cạnh khung xanh để chọn nơi pet được phép đi. Pet cập nhật trực tiếp khi bạn kéo."
                        >
                            <AreaEditor data={data} setInsets={(insets) => update({ insets })} />
                        </Card>
                        <Card>
                            <Row label="Đáp lên cửa sổ" hint="Đứng trên mép trên cửa sổ đang mở, khi rơi hoặc đu tơ xong">
                                <Toggle label="Đáp lên cửa sổ" checked={data.windowPerch} onChange={setWindowPerch} />
                            </Row>
                        </Card>

                        <h2 className="group-title">Giấc ngủ</h2>
                        <Card desc="Bấm hoặc nhấc pet lên là nó tỉnh. Cần sleep.gif / drowsy.gif trong mục Nhân vật.">
                            <Row label="Cho phép buồn ngủ / ngủ">
                                <Toggle
                                    label="Cho phép buồn ngủ và ngủ"
                                    checked={data.sleepEnabled}
                                    onChange={(v) => changeSleep({ sleepEnabled: v })}
                                />
                            </Row>
                            <Row label="Buồn ngủ sau" hint="0 = tắt" disabled={!data.sleepEnabled}>
                                <NumberField
                                    label="Số phút không ai chạm"
                                    min={0}
                                    max={600}
                                    suffix="phút"
                                    value={data.sleepIdleMin}
                                    disabled={!data.sleepEnabled}
                                    onCommit={(v) => changeSleep({ sleepIdleMin: v })}
                                />
                            </Row>
                            <Row label="Ngủ ban đêm" disabled={!data.sleepEnabled}>
                                <Toggle
                                    label="Ngủ ban đêm"
                                    checked={data.nightSleep}
                                    disabled={!data.sleepEnabled}
                                    onChange={(v) => changeSleep({ nightSleep: v })}
                                />
                            </Row>
                            <Row
                                label="Khung giờ ngủ"
                                hint="Có thể qua nửa đêm (ví dụ 23 → 6)"
                                disabled={!data.sleepEnabled || !data.nightSleep}
                            >
                                <span className="inline">
                                    <NumberField
                                        label="Giờ bắt đầu"
                                        min={0}
                                        max={23}
                                        suffix="giờ"
                                        value={data.nightStart}
                                        disabled={!data.sleepEnabled || !data.nightSleep}
                                        onCommit={(v) => changeSleep({ nightStart: v })}
                                    />
                                    <span className="arrow">→</span>
                                    <NumberField
                                        label="Giờ kết thúc"
                                        min={0}
                                        max={23}
                                        suffix="giờ"
                                        value={data.nightEnd}
                                        disabled={!data.sleepEnabled || !data.nightSleep}
                                        onCommit={(v) => changeSleep({ nightEnd: v })}
                                    />
                                </span>
                            </Row>
                        </Card>
                    </>
                )}

                {page === "skills" && (
                    <SkillsPage
                        data={data}
                        h={{ setSkill, setWebSwing, setCeilingWeb, setCeilingEdge }}
                    />
                )}

                {page === "system" && (
                    <>
                        <PageHeader title="Hệ thống" desc="Khởi động, tự ẩn và hiệu năng của ứng dụng." />

                        <h2 className="group-title">Khởi động và hiển thị</h2>
                        <Card>
                            <Row label="Tự khởi động cùng Windows" hint="Chỉ đúng với bản đã cài (build), không phải `tauri dev`">
                                <Toggle label="Tự khởi động cùng Windows" checked={data.autostart} onChange={setAutostart} />
                            </Row>
                            <Row label="Tự ẩn khi toàn màn hình hoặc khóa máy" hint="Khi ẩn, pet dừng hẳn nên gần như không tốn CPU">
                                <Toggle label="Tự ẩn khi toàn màn hình" checked={data.autoPause} onChange={setAutoPause} />
                            </Row>
                        </Card>
                        <Note>Hết toàn màn hình thì pet tự hiện lại. Ẩn thủ công từ khay hệ thống thì không bị can thiệp.</Note>

                        <h2 className="group-title">Cập nhật</h2>
                        <Card>
                            <Row label="Phiên bản hiện tại" hint={appVersion ? `POBIY v${appVersion}` : "Đang đọc…"}>
                                <button className="btn" disabled={checkingUpdate} onClick={checkUpdate}>
                                    {checkingUpdate ? "Đang kiểm tra…" : "Kiểm tra cập nhật"}
                                </button>
                            </Row>
                        </Card>
                        <Note>POBIY tự kiểm tra bản mới mỗi lần mở app và sẽ hỏi bạn trước khi cập nhật.</Note>

                        <h2 className="group-title">Hiệu năng</h2>
                        <Card desc="FPS thấp hơn thì tốn ít CPU hơn. Mặc định 60; thử 30 nếu muốn nhẹ hơn nữa.">
                            <Row label="FPS của nhện" hint="Cử động, rơi, đi lại">
                                <Slider
                                    label="FPS của nhện"
                                    min={FPS_MIN}
                                    max={FPS_MAX}
                                    unit=" FPS"
                                    value={data.petFps}
                                    onChange={(v, c) => changeFps(v, data.webFps, c)}
                                />
                            </Row>
                            <Row label="FPS của tơ nhện" hint="Vẽ sợi tơ">
                                <Slider
                                    label="FPS của tơ nhện"
                                    min={FPS_MIN}
                                    max={FPS_MAX}
                                    unit=" FPS"
                                    value={data.webFps}
                                    onChange={(v, c) => changeFps(data.petFps, v, c)}
                                />
                            </Row>
                        </Card>
                    </>
                )}
            </main>
        </div>
    );
}

function AreaEditor({ data, setInsets }: { data: View; setInsets: (i: Insets) => void }) {
    const ins = data.insets;
    const k = MINI_W / data.screenW;
    const miniH = data.screenH * k;
    const drag = useRef<{ edge: keyof Insets; start: number; init: number } | null>(null);

    const send = (i: Insets, commit: boolean) =>
        invoke("set_insets", { insets: i, commit }).catch(logError("Không đổi được vùng hoạt động"));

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
    const W = Math.max(MINI_W - (ins.left + ins.right) * k, 4);
    const H = Math.max(miniH - (ins.top + ins.bottom) * k, 4);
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
            <div className="mini" style={{ width: MINI_W + PAD * 2, height: miniH + PAD * 2 }}>
                <div className="real" style={{ left: PAD, top: PAD, width: MINI_W, height: miniH }} />
                <div className="area" style={{ left: L, top: T, width: W, height: H }}>
                    <div
                        className="petbox"
                        style={{ width: Math.max(data.petW * k, 3), height: Math.max(data.petH * k, 3) }}
                    />
                </div>
                {handle("left", { left: L - 7, top: T, width: 14, height: H }, "ew")}
                {handle("right", { left: L + W - 7, top: T, width: 14, height: H }, "ew")}
                {handle("top", { left: L, top: T - 7, width: W, height: 14 }, "ns")}
                {handle("bottom", { left: L, top: T + H - 7, width: W, height: 14 }, "ns")}
            </div>
            <div className="legend">
                <span><i className="dash" /> Màn hình thật ({Math.round(data.screenW)}×{Math.round(data.screenH)})</span>
                <span><i className="solid" /> Vùng pet được đi</span>
            </div>
            <p className="note">
                Kéo cạnh ra ngoài khung nét đứt nếu pet bị hụt khỏi mép màn hình.
            </p>
            <div className="values">
                <span>Trái <b>{ins.left}</b></span>
                <span>Phải <b>{ins.right}</b></span>
                <span>Trên <b>{ins.top}</b></span>
                <span>Dưới <b>{ins.bottom}</b></span>
                <button className="btn" onClick={reset}>Đặt lại</button>
            </div>
        </>
    );
}
