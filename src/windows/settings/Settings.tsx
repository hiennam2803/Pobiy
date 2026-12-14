import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWindow } from "@tauri-apps/api/window";
import pobiyIcon from "../../assets/pobiycolor.png";
import ModelSettings from "./model/ModelSettings";
import SkillsPage from "./pages/SkillsPage";
import { DayBar } from "../../components/demos";
import type { ActivityLevel, CursorPatch, FlyStyle, Insets, Mode, PullTune, SkillChoice, View } from "../../lib/settingsTypes";
import {
    Advanced,
    Card,
    CardGrid,
    ChoiceCards,
    Icon,
    Note,
    NumberField,
    PageHeader,
    Row,
    Slider,
    Toggle,
} from "../../components/ui";

type PageId = "character" | "behavior" | "skills" | "system";

const PAGES: { id: PageId; label: string; icon: string }[] = [
    { id: "character", label: "Nhân vật", icon: "character" },
    { id: "behavior", label: "Hành vi", icon: "paw" },
    { id: "skills", label: "Kỹ năng", icon: "skill" },
    { id: "system", label: "Hệ thống", icon: "system" },
];

const FPS_MIN = 10;
const FPS_MAX = 144;

const MINI_W = 232; // chiều rộng khung thu nhỏ (= kích thước thật của màn hình)
const PAD = 22;     // lề quanh khung thật, để kéo cạnh ra NGOÀI được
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
        // Kéo giãn cửa sổ bắn rất nhiều sự kiện resize; mỗi lần hỏi Rust một lượt sẽ làm giao diện giật,
        // nên chỉ hỏi một lần sau khi ngừng kéo.
        let timer: number | undefined;
        const syncLater = () => {
            window.clearTimeout(timer);
            timer = window.setTimeout(syncMaximized, 150);
        };

        syncMaximized();
        win.onResized(syncLater)
            .then((stop) => {
                if (disposed) stop();
                else unlisten = stop;
            })
            .catch(logError("Không theo dõi được kích thước cửa sổ"));

        return () => {
            disposed = true;
            window.clearTimeout(timer);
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
    // Đang kéo giãn cửa sổ: gắn class `resizing` lên <html> để CSS tạm dừng animation/transition (GIF, chữ Z...)
    // cho trình duyệt chỉ lo dàn lại bố cục; ngừng kéo 150ms thì gỡ class. Chỉ đổi class, không render lại React.
    useEffect(() => {
        const root = document.documentElement;
        let timer: number | undefined;
        const onResize = () => {
            root.classList.add("resizing");
            window.clearTimeout(timer);
            timer = window.setTimeout(() => root.classList.remove("resizing"), 150);
        };
        window.addEventListener("resize", onResize);
        return () => {
            window.removeEventListener("resize", onResize);
            window.clearTimeout(timer);
            root.classList.remove("resizing");
        };
    }, []);

    const [page, setPage] = useState<PageId>("character");
    const [data, setData] = useState<View | null>(null);
    const [loadError, setLoadError] = useState("");
    const [appVersion, setAppVersion] = useState("");
    const [checkingUpdate, setCheckingUpdate] = useState(false);
    const [confirmReset, setConfirmReset] = useState(false);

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

    const setFlyChance = (chance: number, commit: boolean) => {
        update({ flyChance: chance });
        invoke("set_fly_settings", {
            chance,
            arcChance: data.flyArcChance,
            sineChance: data.flySineChance,
            circleChance: data.flyCircleChance,
            commit,
        }).catch(logError("Không lưu được cài đặt bay"));
    };

    const setFlySpeed = (speedPct: number, commit: boolean) => {
        update({ flySpeedPct: speedPct });
        invoke("set_fly_speed", { speedPct, commit }).catch(logError("Không lưu được tốc độ bay"));
    };

    const setFlyExtras = (patch: Partial<Pick<View, "flyOrbitLoops" | "flyTrailStyle" | "flyTrailColor">>, commit: boolean) => {
        update(patch);
        const v = { ...data, ...patch };
        invoke("set_fly_extras", { loops: v.flyOrbitLoops, trailStyle: v.flyTrailStyle, trailColor: v.flyTrailColor, commit })
            .catch(logError("Không lưu được cài đặt bay"));
    };

    const TELE_KEYS = ["teleNormalChance", "teleComboChance", "teleComboHops", "teleCursorChance", "teleHoverS", "telePollS", "teleCarryEnabled", "teleCarryChance", "teleFlashStyle", "teleFlashColor"] as const;
    const setTeleport = (patch: Partial<Pick<View, (typeof TELE_KEYS)[number]>>, commit: boolean) => {
        update(patch);
        const v = { ...data, ...patch };
        invoke("set_teleport_settings", {
            normalChance: v.teleNormalChance,
            comboChance: v.teleComboChance,
            comboHops: v.teleComboHops,
            cursorChance: v.teleCursorChance,
            hoverS: v.teleHoverS,
            pollS: v.telePollS,
            carryEnabled: v.teleCarryEnabled,
            carryChance: v.teleCarryChance,
            flashStyle: v.teleFlashStyle,
            flashColor: v.teleFlashColor,
            commit,
        }).catch(logError("Không lưu được cài đặt dịch chuyển"));
    };

    const setThrowWallStop = (enabled: boolean) => {
        update({ throwWallStop: enabled });
        invoke("set_throw_wall_stop", { enabled }).catch(logError("Không lưu được cài đặt ném"));
    };

    const setFlyCursorOrbitChance = (chance: number, commit: boolean) => {
        const nextChance = Math.round(clamp(chance, 0, 100));
        update({ flyCursorOrbitChance: nextChance });
        invoke("set_fly_cursor_orbit_chance", { chance: nextChance, commit }).catch(
            logError("Không lưu được xác suất bay quanh chuột"),
        );
    };

    const setFlyRatio = (style: FlyStyle, ratio: number, commit: boolean) => {
        const nextRatio = Math.round(clamp(ratio, 0, 100));
        const remaining = 100 - nextRatio;
        let arcChance = data.flyArcChance;
        let sineChance = data.flySineChance;
        let circleChance = data.flyCircleChance;
        const split = (first: number, second: number) => {
            const total = first + second;
            const firstShare = total > 0 ? Math.round((remaining * first) / total) : Math.floor(remaining / 2);
            return [firstShare, remaining - firstShare];
        };
        if (style === "arc") {
            [sineChance, circleChance] = split(sineChance, circleChance);
            arcChance = nextRatio;
        } else if (style === "sine") {
            [arcChance, circleChance] = split(arcChance, circleChance);
            sineChance = nextRatio;
        } else {
            [arcChance, sineChance] = split(arcChance, sineChance);
            circleChance = nextRatio;
        }
        update({ flyArcChance: arcChance, flySineChance: sineChance, flyCircleChance: circleChance });
        invoke("set_fly_settings", {
            chance: data.flyChance,
            arcChance,
            sineChance,
            circleChance,
            commit,
        }).catch(logError("Không lưu được tỷ lệ kiểu bay"));
    };

    const setFlyCircleRadius = (bound: "min" | "max", radiusPx: number, commit: boolean) => {
        const minLimit = 20;
        const maxLimit = 400;
        const minRadiusPx =
            bound === "min"
                ? Math.min(Math.max(Math.round(radiusPx), minLimit), data.flyCircleRadiusMaxPx)
                : data.flyCircleRadiusMinPx;
        const maxRadiusPx =
            bound === "max"
                ? Math.max(Math.min(Math.round(radiusPx), maxLimit), data.flyCircleRadiusMinPx)
                : data.flyCircleRadiusMaxPx;
        update({ flyCircleRadiusMinPx: minRadiusPx, flyCircleRadiusMaxPx: maxRadiusPx });
        invoke<[number, number]>("set_fly_circle_radius", { minRadiusPx, maxRadiusPx, commit })
            .then(([appliedMin, appliedMax]) => {
                if (commit) update({ flyCircleRadiusMinPx: appliedMin, flyCircleRadiusMaxPx: appliedMax });
            })
            .catch(logError("Không lưu được khoảng bán kính vòng tròn"));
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

    const changeGreet = (patch: Partial<Pick<View, "greetEnabled" | "greetAwayMin">>) => {
        const next = { ...data, ...patch };
        setData(next);
        invoke("set_greet_settings", { enabled: next.greetEnabled, awayMin: next.greetAwayMin }).catch(
            logError("Không lưu được cài đặt chào hỏi"),
        );
    };

    // `commit = false` khi đang kéo thanh trượt (chỉ cập nhật giao diện), `true` khi thả/bấm công tắc mới lưu.
    const changeMinimize = (
        patch: Partial<Pick<View, "minimizeEnabled" | "minimizeChance" | "minimizeCdS">>,
        commit = true,
    ) => {
        const next = { ...data, ...patch };
        setData(next);
        if (!commit) return;
        invoke("set_minimize_settings", {
            enabled: next.minimizeEnabled,
            chance: next.minimizeChance,
            cdS: next.minimizeCdS,
        }).catch(
            logError("Không lưu được cài đặt bấm nút thu nhỏ"),
        );
    };

    const changeReaction = (patch: Partial<Pick<View, "reactionCdMinS" | "reactionCdMaxS">>) => {
        const next = { ...data, ...patch };
        setData(next);
        invoke("set_reaction_settings", { minS: next.reactionCdMinS, maxS: next.reactionCdMaxS }).catch(
            logError("Không lưu được thời gian nghỉ giữa các phản ứng"),
        );
    };

    const changeCursor = (patch: CursorPatch, commit = true) => {
        const next = { ...data, ...patch };
        setData(next);
        invoke("set_cursor_settings", {
            commit,
            chaseEnabled: next.chaseEnabled,
            chaseChance: next.chaseChance,
            chaseMinS: next.chaseMinS,
            chaseMaxS: next.chaseMaxS,
            chaseStillS: next.chaseStillS,
            startleEnabled: next.startleEnabled,
            webPullEnabled: next.webPullEnabled,
            webPullChance: next.webPullChance,
            cursorZonePct: next.cursorZonePct,
        }).catch(logError("Không lưu được cài đặt con trỏ chuột"));
    };

    const changePullTune = (patch: Partial<PullTune>, commit = true) => {
        const next = { ...data.pullTune, ...patch };
        update({ pullTune: next });
        invoke<PullTune>("set_pull_tuning", { tune: next, commit })
            .then((applied) => commit && update({ pullTune: applied }))
            .catch(logError("Không lưu được thông số tơ kéo"));
    };

    /** Khôi phục mặc định toàn bộ cài đặt trang Kỹ năng (giữ nguyên kỹ năng đang chọn). */
    const resetSkillSettings = () => {
        invoke("reset_skill_settings")
            .then(() => invoke<View>("get_settings"))
            .then(setData)
            .catch(logError("Không khôi phục được cài đặt kỹ năng"));
    };

    /** Đặt lại TẤT CẢ cài đặt về mặc định (giữ nhân vật và ảnh của chúng) rồi nạp lại giao diện. */
    const resetAllSettings = () => {
        setConfirmReset(false);
        invoke("reset_all_settings")
            .then(() => invoke<View>("get_settings"))
            .then((v) => {
                setData(v);
                setPage("character"); // remount trang để nạp lại mô hình/kích thước
            })
            .catch(logError("Không đặt lại được cài đặt"));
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
            <div className="body">
                <aside className="side">
                    <img className="side-logo" src={pobiyIcon} alt="POBIY" draggable={false} />
                    <nav aria-label="Mục cài đặt" style={{ "--i": PAGES.findIndex((p) => p.id === page) } as React.CSSProperties}>
                        <span className="nav-pill" aria-hidden="true" />
                        {PAGES.map((p) => (
                            <button
                                key={p.id}
                                className={`nav${p.id === page ? " on" : ""}`}
                                aria-current={p.id === page ? "page" : undefined}
                                title={p.label}
                                onClick={() => setPage(p.id)}
                            >
                                <span className="nav-ico"><Icon name={p.icon} size={18} /></span>
                                <span className="nav-label">{p.label}</span>
                            </button>
                        ))}
                    </nav>
                    {appVersion && <p className="side-ver">v{appVersion}</p>}
                </aside>

                <main className="content" key={page}>
                    {page === "character" && (
                        <ModelSettings
                            skill={data.skill}
                            petSize={data.petSize}
                            petBox={`${Math.round(data.petW)}×${Math.round(data.petH)} px`}
                            onPetSize={changeSize}
                        />
                    )}

                    {page === "behavior" && (
                        <>
                            <PageHeader icon="paw" title="Hành vi" desc="Cách nhân vật di chuyển, nghỉ ngơi và phản ứng." />

                            <div className="cgrid cgrid-cols">
                                <div className="ccol">
                                <Card icon="walk" title="Di chuyển" desc="Xem thử: nhân vật đi qua đi lại theo mức hoạt động bạn chọn.">
                                    <span className="sub">Cách di chuyển</span>
                                    <ChoiceCards<Mode>
                                        label="Chế độ di chuyển"
                                        value={data.mode}
                                        onChange={setMode}
                                        options={[
                                            { value: "bounce", title: "Nảy", desc: "Rơi xuống, nảy nhẹ rồi dừng lại" },
                                            { value: "stick", title: "Bám", desc: "Bám vào sàn, tường hoặc trần khi chạm vào" },
                                        ]}
                                    />
                                    <span className="sub">Mức độ hoạt động</span>
                                    <ChoiceCards<ActivityLevel>
                                        label="Mức hoạt động"
                                        value={data.activityLevel}
                                        onChange={setActivityLevel}
                                        options={[
                                            { value: "high", title: "Năng động", desc: "Nghỉ ngắn" },
                                            { value: "normal", title: "Bình thường", desc: "Nghỉ vừa phải" },
                                            { value: "lazy", title: "Thư thả", desc: "Nghỉ lâu hơn" },
                                        ]}
                                    />
                                    <Row label="Đậu trên cửa sổ" hint="Nhân vật có thể đậu trên mép cửa sổ sau khi rơi hoặc đu dây tơ.">
                                        <Toggle label="Đậu trên cửa sổ" checked={data.windowPerch} onChange={setWindowPerch} />
                                    </Row>
                                </Card>

                                <Card icon="moon" title="Giấc ngủ" desc="Bấm hoặc kéo nhân vật để đánh thức. Cần ảnh Buồn ngủ và Ngủ ở mục Nhân vật.">
                                    <DayBar start={data.nightStart} end={data.nightEnd} enabled={data.sleepEnabled && data.nightSleep} />
                                    <Row label="Cho phép ngủ">
                                        <Toggle
                                            label="Cho phép ngủ"
                                            checked={data.sleepEnabled}
                                            onChange={(v) => changeSleep({ sleepEnabled: v })}
                                        />
                                    </Row>
                                    <Row label="Buồn ngủ sau" hint="Đặt 0 để tắt chế độ buồn ngủ." disabled={!data.sleepEnabled}>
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
                                        hint="Giờ kết thúc có thể ở ngày hôm sau, ví dụ 23 giờ đến 6 giờ sáng."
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

                                <Card
                                    icon="minimize"
                                    title="Bấm nút thu nhỏ"
                                    desc="Khi ứng dụng bạn đang dùng được phóng to (không phải toàn màn hình F11, game hay trình chiếu), thỉnh thoảng nhân vật lao thật nhanh lên trần tới dấu trừ (–) của nó, bấm một cái và ứng dụng bị thu nhỏ xuống thanh tác vụ. Chỉ bấm dấu trừ, không bao giờ bấm nút đóng (X). Bấm hoặc kéo nhân vật giữa chừng thì nó bỏ cuộc. Chỉ chạy trên Windows."
                                >
                                    <Row label="Bấm nút thu nhỏ">
                                        <Toggle
                                            label="Bấm nút thu nhỏ của ứng dụng đang phóng to"
                                            checked={data.minimizeEnabled}
                                            onChange={(v) => changeMinimize({ minimizeEnabled: v })}
                                        />
                                    </Row>
                                    <Row
                                        label="Khả năng"
                                        hint="Xác suất mỗi lần nhân vật nghỉ xong mà có ứng dụng đang phóng to. Sau mỗi lần bấm nó nghỉ vài phút."
                                        disabled={!data.minimizeEnabled}
                                    >
                                        <Slider
                                            label="Khả năng bấm nút thu nhỏ"
                                            min={1}
                                            max={100}
                                            step={1}
                                            unit="%"
                                            value={data.minimizeChance}
                                            disabled={!data.minimizeEnabled}
                                            onChange={(v, c) => changeMinimize({ minimizeChance: v }, c)}
                                        />
                                    </Row>
                                    <Row
                                        label="Thời gian hồi"
                                        hint="Sau mỗi lần bấm, nhân vật không bấm lại trong chừng này giây (cố định, không ngẫu nhiên). Đặt 0 để không hồi."
                                        disabled={!data.minimizeEnabled}
                                    >
                                        <NumberField
                                            label="Thời gian hồi sau mỗi lần bấm"
                                            min={0}
                                            max={3600}
                                            suffix="giây"
                                            value={data.minimizeCdS}
                                            disabled={!data.minimizeEnabled}
                                            onCommit={(v) => changeMinimize({ minimizeCdS: v })}
                                        />
                                    </Row>
                                </Card>
                                </div>
                                <div className="ccol">
                                <Card
                                    icon="zone"
                                    title="Vùng hoạt động"
                                    desc="Kéo các cạnh khung xanh để chọn khu vực nhân vật được đi. Có hiệu lực ngay."
                                >
                                    <AreaEditor data={data} setInsets={(insets) => update({ insets })} />
                                </Card>

                                <Card
                                    icon="cursor"
                                    title="Chạy theo con trỏ"
                                    desc="Khi con trỏ đứng yên đủ lâu, nhân vật bò theo sàn, tường, trần tới gần rồi dừng."
                                >
                                    <Row
                                        label="Cho phép chạy theo con trỏ"
                                        hint="Chỉ chạy lại gần khi con trỏ đứng yên; bạn di chuyển chuột lại thì nhân vật dừng. Không chạy khi đang ngủ, đang bị cầm hoặc đứng trên mép cửa sổ."
                                    >
                                        <Toggle
                                            label="Cho phép chạy theo con trỏ"
                                            checked={data.chaseEnabled}
                                            onChange={(v) => changeCursor({ chaseEnabled: v })}
                                        />
                                    </Row>
                                    <Row label="Khả năng" hint="Xác suất mỗi lần nhân vật hết thời gian nghỉ." disabled={!data.chaseEnabled}>
                                        <Slider
                                            label="Khả năng chạy theo con trỏ"
                                            min={0}
                                            max={100}
                                            step={5}
                                            unit="%"
                                            value={data.chaseChance}
                                            disabled={!data.chaseEnabled}
                                            onChange={(v, c) => changeCursor({ chaseChance: v }, c)}
                                        />
                                    </Row>
                                    <Row
                                        label="Giật mình"
                                        hint="Chuột lao nhanh về phía nhân vật thì nó dừng lại và phát ảnh Ngạc nhiên (cần ảnh Ngạc nhiên trong mục Nhân vật)."
                                    >
                                        <Toggle
                                            label="Giật mình khi chuột lao tới"
                                            checked={data.startleEnabled}
                                            onChange={(v) => changeCursor({ startleEnabled: v })}
                                        />
                                    </Row>
                                </Card>

                                <Card
                                    icon="chat"
                                    title="Chào hỏi"
                                    desc="Vẫy tay hoặc nhảy cẫng khi mở ứng dụng, khi bạn quay lại sau một lúc, và khi bạn để con trỏ đứng yên gần nhân vật khoảng 3 giây (dùng chung thời gian nghỉ ở mục Phản ứng). Cần ảnh Chào / vẫy tay hoặc Nhảy cẫng ở mục Nhân vật; thiếu thì bỏ qua."
                                >
                                    <Row label="Chào hỏi">
                                        <Toggle
                                            label="Chào hỏi"
                                            checked={data.greetEnabled}
                                            onChange={(v) => changeGreet({ greetEnabled: v })}
                                        />
                                    </Row>
                                    <Row
                                        label="Chào khi quay lại sau"
                                        hint="Đặt 0 để chỉ chào khi mở ứng dụng."
                                        disabled={!data.greetEnabled}
                                    >
                                        <NumberField
                                            label="Số phút không chạm"
                                            min={0}
                                            max={600}
                                            suffix="phút"
                                            value={data.greetAwayMin}
                                            disabled={!data.greetEnabled}
                                            onCommit={(v) => changeGreet({ greetAwayMin: v })}
                                        />
                                    </Row>
                                </Card>
                                </div>
                            </div>

                            <Advanced>
                                <Card icon="timer" title="Chạy theo con trỏ: thời gian và vùng chuột">
                                    <Row
                                        label="Chờ chuột đứng yên"
                                        hint="Con trỏ phải đứng yên ít nhất chừng này thì nhân vật mới có thể chạy lại gần."
                                        disabled={!data.chaseEnabled}
                                    >
                                        <NumberField
                                            label="Thời gian chờ chuột đứng yên"
                                            min={1}
                                            max={60}
                                            suffix="giây"
                                            value={data.chaseStillS}
                                            disabled={!data.chaseEnabled}
                                            onCommit={(v) => changeCursor({ chaseStillS: v })}
                                        />
                                    </Row>
                                    <Row
                                        label="Chạy tối thiểu"
                                        hint="Mỗi lần chạy kéo dài ngẫu nhiên giữa mức tối thiểu và tối đa."
                                        disabled={!data.chaseEnabled}
                                    >
                                        <NumberField
                                            label="Thời gian chạy tối thiểu"
                                            min={1}
                                            max={60}
                                            suffix="giây"
                                            value={data.chaseMinS}
                                            disabled={!data.chaseEnabled}
                                            onCommit={(v) => changeCursor({ chaseMinS: v, chaseMaxS: Math.max(data.chaseMaxS, v) })}
                                        />
                                    </Row>
                                    <Row
                                        label="Chạy tối đa"
                                        hint="Hết giờ mà chưa tới gần con trỏ thì nhân vật bỏ cuộc."
                                        disabled={!data.chaseEnabled}
                                    >
                                        <NumberField
                                            label="Thời gian chạy tối đa"
                                            min={1}
                                            max={60}
                                            suffix="giây"
                                            value={data.chaseMaxS}
                                            disabled={!data.chaseEnabled}
                                            onCommit={(v) => changeCursor({ chaseMaxS: v, chaseMinS: Math.min(data.chaseMinS, v) })}
                                        />
                                    </Row>
                                    <Row
                                        label="Vùng chuột hoạt động"
                                        hint="Chỉ chạy lại gần và kéo con trỏ khi nó nằm trong vùng giữa màn hình rộng và cao chừng này (67% ≈ 2/3 màn hình ở giữa, 100% = cả màn hình)."
                                        disabled={!data.chaseEnabled && !data.webPullEnabled}
                                    >
                                        <Slider
                                            label="Vùng giữa màn hình chuột phải nằm trong"
                                            min={20}
                                            max={100}
                                            step={5}
                                            unit="%"
                                            value={data.cursorZonePct}
                                            disabled={!data.chaseEnabled && !data.webPullEnabled}
                                            onChange={(v, c) => changeCursor({ cursorZonePct: v }, c)}
                                        />
                                    </Row>
                                </Card>
                                <Card
                                    wide
                                    icon="alert"
                                    title="Phản ứng"
                                    desc="Ngạc nhiên khi bạn bấm vào, giật mình khi chuột lao tới, chào khi bạn để chuột đứng yên gần nhân vật 3 giây. Mỗi phản ứng chạy một vòng ảnh rồi nghỉ một lúc. Bấm dồn dập ≥ 3 lần vẫn làm nhân vật tức giận ngay, không bị chặn."
                                >
                                    <Row
                                        label="Thời gian nghỉ"
                                        hint="Một mức chung cho mọi phản ứng (ngạc nhiên, giật mình, chào): sau mỗi lần phản ứng, nhân vật nghỉ chừng này giây mới phản ứng tiếp. Đặt 0 để không nghỉ. Mặc định 5 giây."
                                    >
                                        <NumberField
                                            label="Thời gian nghỉ giữa các phản ứng"
                                            min={0}
                                            max={300}
                                            suffix="giây"
                                            value={data.reactionCdMinS}
                                            onCommit={(v) => changeReaction({ reactionCdMinS: v, reactionCdMaxS: v })}
                                        />
                                    </Row>
                                </Card>
                            </Advanced>
                        </>
                    )}

                    {page === "skills" && (
                        <SkillsPage
                            data={data}
                            h={{ setSkill, setTeleport, setThrowWallStop, setFlyExtras, setFlySpeed, setFlyChance, setFlyRatio, setFlyCircleRadius, setFlyCursorOrbitChance, setWebSwing, setCeilingWeb, setCeilingEdge, setCursor: changeCursor, setPullTune: changePullTune, resetSkillSettings }}
                        />
                    )}

                    {page === "system" && (
                        <>
                            <PageHeader icon="system" title="Hệ thống" desc="Khởi động, hiển thị, cập nhật và hiệu năng." />

                            <CardGrid>
                                <Card icon="power" title="Khởi động và hiển thị">
                                    <Row label="Tự khởi động cùng Windows" hint="POBIY sẽ tự mở khi bạn đăng nhập vào Windows.">
                                        <Toggle label="Tự khởi động cùng Windows" checked={data.autostart} onChange={setAutostart} />
                                    </Row>
                                    <Row label="Tự ẩn khi toàn màn hình hoặc khóa máy" hint="Nhân vật tạm ẩn khi bạn mở ứng dụng toàn màn hình hoặc khóa máy.">
                                        <Toggle label="Tự ẩn khi toàn màn hình" checked={data.autoPause} onChange={setAutoPause} />
                                    </Row>
                                    <Note>Nhân vật tự hiện lại khi thoát toàn màn hình hoặc mở khóa máy. Nếu bạn đã ẩn nhân vật từ biểu tượng POBIY cạnh đồng hồ, nhân vật vẫn giữ trạng thái ẩn.</Note>
                                </Card>

                                <Card icon="refresh" title="Cập nhật" desc={`${appVersion ? `POBIY v${appVersion}` : "Đang tải phiên bản…"} · Ứng dụng sẽ hỏi trước khi cài đặt.`}>
                                    <Row label="Phiên bản hiện tại" hint="Chọn “Kiểm tra cập nhật” để tìm phiên bản mới.">
                                        <button className="btn" disabled={checkingUpdate} onClick={checkUpdate}>
                                            {checkingUpdate ? "Đang kiểm tra…" : "Kiểm tra cập nhật"}
                                        </button>
                                    </Row>
                                </Card>

                                <Card icon="gauge" title="Hiệu năng" desc="Tăng giá trị để mượt hơn; giảm để chạy nhẹ hơn. Mặc định là 60.">
                                    <Row label="Tốc độ chuyển động" hint="Điều chỉnh độ mượt khi nhân vật di chuyển.">
                                        <Slider
                                            label="Tốc độ chuyển động"
                                            min={FPS_MIN}
                                            max={FPS_MAX}
                                            unit=" fps"
                                            value={data.petFps}
                                            onChange={(v, c) => changeFps(v, data.webFps, c)}
                                        />
                                    </Row>
                                    <Row label="Tốc độ hiệu ứng tơ" hint="Điều chỉnh độ mượt của sợi tơ.">
                                        <Slider
                                            label="Tốc độ hiệu ứng tơ"
                                            min={FPS_MIN}
                                            max={FPS_MAX}
                                            unit=" fps"
                                            value={data.webFps}
                                            onChange={(v, c) => changeFps(data.petFps, v, c)}
                                        />
                                    </Row>
                                </Card>

                                <Card icon="reset" title="Đặt lại tất cả" desc="Đưa mọi cài đặt về mặc định: hành vi, giấc ngủ, kỹ năng, con trỏ, vùng hoạt động, kích thước và tự khởi động. Nhân vật và ảnh của bạn được giữ nguyên." wide>
                                    <div className="danger-zone">
                                        {confirmReset ? (
                                            <div className="confirm-box" role="alertdialog" aria-label="Xác nhận đặt lại tất cả">
                                                <span>Chắc chắn đặt lại tất cả cài đặt?</span>
                                                <button className="btn danger" onClick={resetAllSettings}>Đặt lại luôn</button>
                                                <button className="btn" onClick={() => setConfirmReset(false)}>Thôi</button>
                                            </div>
                                        ) : (
                                            <button className="btn btn-ico danger" onClick={() => setConfirmReset(true)}><Icon name="reset" size={15} />Đặt lại tất cả</button>
                                        )}
                                    </div>
                                </Card>
                            </CardGrid>
                        </>
                    )}
                </main>
            </div>
        </div>
    );
}

function AreaEditor({ data, setInsets }: { data: View; setInsets: (i: Insets) => void }) {
    const ins = data.insets;
    const k = MINI_W / data.screenW;
    const miniH = data.screenH * k;
    const drag = useRef<{ edge: keyof Insets; start: number; init: number } | null>(null);
    // Giá trị mới nhất (nút +/− giữ lặp lại cần đọc giá trị hiện tại, không phải bản chụp cũ của lần render)
    const insRef = useRef(ins);
    insRef.current = ins;
    const hold = useRef<{ timer?: number; repeat?: number }>({});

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

    /** Nút +/−: đổi đúng `delta` px ở một cạnh (dương = thu hẹp vào trong, âm = nới ra ngoài). */
    const nudge = (edge: keyof Insets, delta: number, commit: boolean) => {
        const horiz = edge === "left" || edge === "right";
        const max = Math.round((horiz ? data.screenW : data.screenH) * 0.8);
        const cur = insRef.current;
        const next = { ...cur, [edge]: Math.round(clamp(cur[edge] + delta, INSET_MIN, max)) };
        insRef.current = next;
        setInsets(next);
        void send(next, commit);
    };
    const stopHold = (commit: boolean) => {
        window.clearTimeout(hold.current.timer);
        window.clearInterval(hold.current.repeat);
        const wasHolding = hold.current.timer !== undefined || hold.current.repeat !== undefined;
        hold.current = {};
        if (commit && wasHolding) void send(insRef.current, true); // thả nút → lưu file
    };
    useEffect(() => () => stopHold(false), []); // eslint-disable-line react-hooks/exhaustive-deps
    /** Bấm = 1 px (giữ Shift = 10 px); giữ nút thì lặp lại nhanh dần. */
    const startHold = (edge: keyof Insets, dir: 1 | -1) => (e: React.PointerEvent<HTMLButtonElement>) => {
        if (e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        const step = e.shiftKey ? 10 : 1;
        stopHold(false);
        nudge(edge, dir * step, false);
        hold.current.timer = window.setTimeout(() => {
            hold.current.timer = undefined;
            hold.current.repeat = window.setInterval(() => nudge(edge, dir * step, false), 45);
        }, 380);
    };
    const onKey = (edge: keyof Insets, dir: 1 | -1) => (e: React.KeyboardEvent<HTMLButtonElement>) => {
        if (e.key !== "Enter" && e.key !== " ") return;
        e.preventDefault();
        nudge(edge, dir * (e.shiftKey ? 10 : 1), true);
    };
    const stepper = (edge: keyof Insets, label: string) => (
        <div className="inset-row" key={edge}>
            <span className="inset-name">{label}</span>
            <button
                type="button"
                className="btn inset-btn"
                aria-label={`${label}: giảm 1 pixel (nới ra ngoài)`}
                title="Giảm 1 px (giữ Shift: 10 px)"
                onPointerDown={startHold(edge, -1)}
                onPointerUp={() => stopHold(true)}
                onPointerCancel={() => stopHold(true)}
                onKeyDown={onKey(edge, -1)}
            >
                −
            </button>
            <b className="inset-val">{ins[edge]}</b>
            <button
                type="button"
                className="btn inset-btn"
                aria-label={`${label}: tăng 1 pixel (thu hẹp vào trong)`}
                title="Tăng 1 px (giữ Shift: 10 px)"
                onPointerDown={startHold(edge, 1)}
                onPointerUp={() => stopHold(true)}
                onPointerCancel={() => stopHold(true)}
                onKeyDown={onKey(edge, 1)}
            >
                +
            </button>
        </div>
    );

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
                <span><i className="dash" /> Màn hình ({Math.round(data.screenW)}×{Math.round(data.screenH)})</span>
                <span><i className="solid" /> Khu vực nhân vật có thể đi</span>
            </div>
            <div className="insets">
                {stepper("left", "Trái")}
                {stepper("right", "Phải")}
                {stepper("top", "Trên")}
                {stepper("bottom", "Dưới")}
            </div>
            <div className="values">
                <button className="btn" onClick={reset}>Đặt lại</button>
            </div>
        </>
    );
}