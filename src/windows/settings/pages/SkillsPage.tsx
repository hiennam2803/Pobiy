import { useEffect, useState } from "react";
import { TeleportDemo, ThrowDemo, TrailDemo } from "../../../components/demos";
import type { CursorPatch, FlyStyle, PullTune, SkillChoice, View } from "../../../lib/settingsTypes";
import WebStyleCard from "../cards/WebStyleCard";
import { Advanced, Card, CardGrid, ColorField, PageHeader, Row, Segmented, Slider, Toggle } from "../../../components/ui";

// ===== Hình minh họa kỹ năng =====
/**
 * Hình minh họa hoạt hình cho từng kỹ năng (SVG + CSS keyframes, không tốn JS).
 * Animation chỉ chạy khi tile được chọn hoặc rê chuột (xem `.skill-tile` trong styles/settings.css).
 */
export type SkillId = "none" | "walk" | "swing" | "teleport" | "fly";

function SkillArt({ id }: { id: SkillId }) {
    return (
        <svg className={`art art-${id}`} viewBox="0 0 64 64" width="60" height="60" aria-hidden="true">
            {id === "swing" && (
                <>
                    <line className="art-ceiling" x1="8" y1="6" x2="56" y2="6" />
                    <g className="swing-pendulum">
                        <line className="art-thread" x1="32" y1="6" x2="32" y2="40" />
                        <Critter x={32} y={46} />
                    </g>
                </>
            )}

            {id === "none" && (
                <>
                    <line className="walk-ground" x1="4" y1="56" x2="60" y2="56" />
                    <g className="none-body">
                        <Critter x={32} y={44} />
                    </g>
                </>
            )}

            {id === "teleport" && (
                <>
                    <ellipse className="tp-ring tp-a" cx="13" cy="42" rx="6" ry="14" />
                    <ellipse className="tp-ring tp-b" cx="51" cy="42" rx="6" ry="14" />
                    <g className="tp-body">
                        <Critter x={13} y={44} />
                    </g>
                    <circle className="tp-spark s1" cx="26" cy="30" r="1.6" />
                    <circle className="tp-spark s2" cx="38" cy="36" r="1.6" />
                </>
            )}

            {id === "fly" && (
                <g className="fly-body">
                    <path className="wing wing-l" d="M26 36 Q10 22 8 34 Q16 38 26 40Z" />
                    <path className="wing wing-r" d="M38 36 Q54 22 56 34 Q48 38 38 40Z" />
                    <Critter x={32} y={40} />
                    <g className="fly-cloud">
                        <ellipse cx="12" cy="54" rx="8" ry="3" />
                        <ellipse cx="52" cy="50" rx="6" ry="2.5" />
                    </g>
                </g>
            )}

            {id === "walk" && (
                <>
                    <line className="walk-ground" x1="4" y1="56" x2="60" y2="56" />
                    <g className="walk-body">
                        <line className="leg leg-a" x1="28" y1="48" x2="28" y2="56" />
                        <line className="leg leg-b" x1="36" y1="48" x2="36" y2="56" />
                        <Critter x={32} y={42} />
                    </g>
                </>
            )}
        </svg>
    );
}

/** Nhân vật tròn đơn giản dùng chung cho mọi hình minh họa. */
function Critter({ x, y }: { x: number; y: number }) {
    return (
        <g className="critter">
            <circle cx={x} cy={y} r="10" />
            <circle className="eye" cx={x - 3.6} cy={y - 2} r="2.2" />
            <circle className="eye" cx={x + 3.6} cy={y - 2} r="2.2" />
            <circle className="pupil" cx={x - 3.2} cy={y - 1.8} r="1" />
            <circle className="pupil" cx={x + 4} cy={y - 1.8} r="1" />
        </g>
    );
}

function FlyCircleRadiusPreview({
    screenW,
    screenH,
    minRadiusPx,
    maxRadiusPx,
}: {
    screenW: number;
    screenH: number;
    minRadiusPx: number;
    maxRadiusPx: number;
}) {
    const width = Math.max(1, screenW);
    const height = Math.max(1, screenH);
    const scale = Math.min(236 / width, 128 / height);
    const screenWidth = width * scale;
    const screenHeight = height * scale;
    const screenX = (260 - screenWidth) / 2;
    const screenY = (180 - screenHeight) / 2;

    return (
        <div className="fly-radius-preview">
            <svg
                viewBox="0 0 260 180"
                role="img"
                aria-label={`Mô phỏng bán kính vòng tròn trên màn hình ${Math.round(width)} nhân ${Math.round(height)} px`}
            >
                <rect
                    className="fly-preview-screen"
                    x={screenX}
                    y={screenY}
                    width={screenWidth}
                    height={screenHeight}
                    rx="5"
                />
                <line className="fly-preview-path" x1={screenX} x2={screenX + screenWidth} y1="90" y2="90" />
                <circle className="fly-preview-max" cx="130" cy="90" r={maxRadiusPx * scale} />
                <circle className="fly-preview-min" cx="130" cy="90" r={minRadiusPx * scale} />
                <circle className="fly-preview-center" cx="130" cy="90" r="3" />
            </svg>
            <div className="fly-radius-legend">
                <span><i className="fly-radius-key max" />Lớn nhất: {maxRadiusPx} px</span>
                <span><i className="fly-radius-key min" />Nhỏ nhất: {minRadiusPx} px</span>
            </div>
            <p>Mô phỏng theo tỷ lệ màn hình hiện tại: {Math.round(width)} × {Math.round(height)} px.</p>
        </div>
    );
}

/**
 * Khôi phục mặc định toàn bộ cài đặt của trang Kỹ năng (chạy theo con trỏ, giật mình, đu/thả/bắn tơ,
 * tơ kéo con trỏ và các thông số tinh chỉnh). Bấm hai lần để tránh lỡ tay.
 */
function ResetSkillsCard({ onReset }: { onReset: () => void }) {
    const [confirming, setConfirming] = useState(false);

    // Tự hủy bước xác nhận sau 4 giây
    useEffect(() => {
        if (!confirming) return;
        const t = window.setTimeout(() => setConfirming(false), 4000);
        return () => window.clearTimeout(t);
    }, [confirming]);

    return (
        <section className="skills-reset">
            <Card>
                <Row
                    label="Mặc định"
                    hint="Đưa mọi cài đặt trong trang Kỹ năng về giá trị ban đầu. Kỹ năng đặc biệt đang chọn và kiểu dáng dây tơ được giữ nguyên."
                >
                    <button
                        type="button"
                        className={`btn${confirming ? " confirm" : ""}`}
                        onClick={() => {
                            if (!confirming) {
                                setConfirming(true);
                                return;
                            }
                            setConfirming(false);
                            onReset();
                        }}
                    >
                        {confirming ? "Bấm lần nữa để xác nhận" : "Khôi phục mặc định"}
                    </button>
                </Row>
            </Card>
        </section>
    );
}

// ===== Trang Kỹ năng =====
export interface SkillHandlers {
    setSkill: (skill: SkillChoice) => void;
    setTeleport: (patch: Partial<Pick<View, "teleNormalChance" | "teleComboChance" | "teleComboHops" | "teleCursorChance" | "teleHoverS" | "telePollS" | "teleCarryEnabled" | "teleCarryChance" | "teleFlashStyle" | "teleFlashColor">>, commit: boolean) => void;
    setFlyChance: (chance: number, commit: boolean) => void;
    setFlySpeed: (speedPct: number, commit: boolean) => void;
    setFlyExtras: (patch: Partial<Pick<View, "flyOrbitLoops" | "flyTrailStyle" | "flyTrailColor">>, commit: boolean) => void;
    setThrowWallStop: (enabled: boolean) => void;
    setFlyRatio: (style: FlyStyle, ratio: number, commit: boolean) => void;
    setFlyCircleRadius: (bound: "min" | "max", radiusPx: number, commit: boolean) => void;
    setFlyCursorOrbitChance: (chance: number, commit: boolean) => void;
    setWebSwing: (enabled: boolean, chance: number, commit: boolean) => void;
    setCeilingWeb: (enabled: boolean, chance: number, breakChance: number, commit: boolean) => void;
    setCeilingEdge: (enabled: boolean, chance: number, commit: boolean) => void;
    /** Cài đặt con trỏ chuột (đuổi theo, giật mình, tơ kéo con trỏ); `commit` = false khi đang kéo slider. */
    setCursor: (patch: CursorPatch, commit?: boolean) => void;
    /** Thông số tơ kéo con trỏ; `commit` = false khi đang kéo slider. */
    setPullTune: (patch: Partial<PullTune>, commit?: boolean) => void;
    /** Khôi phục mặc định toàn bộ cài đặt của trang Kỹ năng. */
    resetSkillSettings: () => void;
}

interface SkillInfo {
    id: SkillChoice;
    name: string;
    desc: string;
    /** màu chủ đạo của kỹ năng */
    color: string;
    /** false = chưa có logic, chọn được nhưng chưa có tác dụng. */
    ready: boolean;
}

const SKILLS: SkillInfo[] = [
    { id: "none", name: "Không dùng", desc: "Nhân vật chỉ đi bộ, không có kỹ năng bổ sung.", color: "#b9bfe6", ready: true },
    { id: "swing", name: "Đu tơ", desc: "Cho phép nhân vật đu dây tơ, thả dây từ trần hoặc bắn dây lên trần.", color: "#ff9f43", ready: true },
    { id: "teleport", name: "Dịch chuyển", desc: "Nhân vật biến mất ở vị trí hiện tại rồi hiện ra ở nơi khác, kèm tia chớp sáng.", color: "#63d5b8", ready: true },
    { id: "fly", name: "Bay", desc: "Nhân vật bay vòng cung nhẹ từ cạnh màn hình này sang cạnh khác; ảnh xoay theo đường bay.", color: "#63d5b8", ready: true },
];

export default function SkillsPage({
    data,
    h,
}: {
    data: View;
    h: SkillHandlers;
}) {
    const skill = SKILLS.find((s) => s.id === data.skill) ?? SKILLS[0];

    return (
        <>
            <PageHeader
                icon="skill"
                title="Kỹ năng"
                desc="Nhân vật luôn đi bộ được. Chọn thêm một kỹ năng đặc biệt."
            />

            <h2 className="group-title">Kỹ năng đặc biệt (chọn một)</h2>
            <div className="skill-grid" role="radiogroup" aria-label="Kỹ năng đặc biệt">
                {SKILLS.map((s, i) => {
                    const on = s.id === data.skill;
                    return (
                        <button
                            key={s.id}
                            role="radio"
                            aria-checked={on}
                            className={`skill-tile${on ? " on" : ""}${s.ready ? "" : " soon"}`}
                            style={{ "--i": i, "--c": s.color } as React.CSSProperties}
                            onClick={() => h.setSkill(s.id)}
                        >
                            <span className="skill-art-wrap">
                                <SkillArt id={s.id as SkillId} />
                            </span>
                            <b>{s.name}</b>
                            {on ? (
                                <span className="chip chip-on">Đang dùng</span>
                            ) : s.ready ? (
                                <span className="chip">Chọn</span>
                            ) : (
                                <span className="chip chip-soon">Chưa khả dụng</span>
                            )}
                        </button>
                    );
                })}
            </div>

            <div className="skill-panel" key={skill.id} style={{ "--c": skill.color } as React.CSSProperties}>
                <p className="skill-desc">{skill.desc}</p>

                {skill.id === "none" && (
                    <Card>
                        <div className="soon-box">
                            <span className="soon-badge calm">Chỉ đi bộ</span>
                            <p>Nhân vật chỉ đi bộ, không có kỹ năng bổ sung.</p>
                        </div>
                    </Card>
                )}

                {skill.id === "fly" && (
                    <CardGrid>
                        <Card icon="fly" title="Bay thường" desc="Cất cánh ngẫu nhiên mỗi lần nhân vật nghỉ xong.">
                            <Row
                                label="Khả năng"
                                hint="Xác suất thử cất cánh mỗi lần nhân vật nghỉ xong. 0% là tắt các chuyến bay thường."
                            >
                                <Slider
                                    label="Tỷ lệ kích hoạt bay"
                                    min={0}
                                    max={100}
                                    unit="%"
                                    value={data.flyChance}
                                    onChange={h.setFlyChance}
                                />
                            </Row>
                            <Row label="Tốc độ" hint="100% là tốc độ gốc. Có hiệu lực từ chuyến bay kế tiếp.">
                                <Slider
                                    label="Tốc độ bay"
                                    min={50}
                                    max={300}
                                    step={10}
                                    unit="%"
                                    value={data.flySpeedPct}
                                    onChange={h.setFlySpeed}
                                />
                            </Row>
                        </Card>
                        <Card icon="route" title="Kiểu đường bay" desc="Ba kiểu luôn cộng lại thành 100%; quãng ngắn thì bay thẳng.">
                            <Row label="Bay vòng cung" hint="Phần trăm trong các chuyến bay không ngắn.">
                                <Slider
                                    label="Tỷ lệ bay vòng cung"
                                    min={0}
                                    max={100}
                                    unit="%"
                                    value={data.flyArcChance}
                                    onChange={(v, c) => h.setFlyRatio("arc", v, c)}
                                />
                            </Row>
                            <Row label="Bay hình sin">
                                <Slider
                                    label="Tỷ lệ bay hình sin"
                                    min={0}
                                    max={100}
                                    unit="%"
                                    value={data.flySineChance}
                                    onChange={(v, c) => h.setFlyRatio("sine", v, c)}
                                />
                            </Row>
                            <Row
                                label="Bay vòng tròn"
                                hint={`Bán kính được chọn ngẫu nhiên từ ${data.flyCircleRadiusMinPx} đến ${data.flyCircleRadiusMaxPx} px.`}
                            >
                                <Slider
                                    label="Tỷ lệ bay vòng tròn"
                                    min={0}
                                    max={100}
                                    unit="%"
                                    value={data.flyCircleChance}
                                    onChange={(v, c) => h.setFlyRatio("circle", v, c)}
                                />
                            </Row>
                        </Card>
                        <Card icon="target" title="Bay quanh chuột" desc="Bay tới con trỏ, lượn vài vòng rồi đáp xuống mặt gần nhất.">
                            <Row
                                label="Khả năng"
                                hint="Xác suất thử bay vòng quanh chuột mỗi lần nhân vật nghỉ xong. Độc lập với tỷ lệ bay thường; con trỏ cần nằm trong vùng màn hình."
                            >
                                <Slider
                                    label="Tỷ lệ bay vòng quanh chuột"
                                    min={0}
                                    max={100}
                                    step={5}
                                    unit="%"
                                    value={data.flyCursorOrbitChance}
                                    onChange={h.setFlyCursorOrbitChance}
                                />
                            </Row>
                            <Row label="Số vòng quanh chuột">
                                <Slider label="Số vòng quanh chuột" min={1} max={5} value={data.flyOrbitLoops}
                                    onChange={(v, c) => h.setFlyExtras({ flyOrbitLoops: v }, c)} />
                            </Row>
                        </Card>
                        <Card icon="sparkle" title="Vệt bay" desc="Dấu vết để lại khi bay; mỗi vòng xem thử đổi một kiểu đường bay.">
                            <TrailDemo style={data.flyTrailStyle} color={data.flyTrailColor} speedPct={data.flySpeedPct} />
                            <Row label="Kiểu vệt">
                                <Segmented
                                    label="Kiểu vệt bay"
                                    value={data.flyTrailStyle}
                                    options={["Tắt", "Khói", "Lấp lánh", "Tia sáng"].map((label, value) => ({ value, label }))}
                                    onChange={(v) => h.setFlyExtras({ flyTrailStyle: v }, true)}
                                />
                            </Row>
                            <Row label="Màu vệt" disabled={data.flyTrailStyle === 0}>
                                <ColorField
                                    label="Màu vệt bay"
                                    value={`#${data.flyTrailColor.toString(16).padStart(6, "0")}`}
                                    swatches={["#9AA7FF", "#FF8A24", "#2FD0A0", "#FF5C8A", "#FFC832", "#FFFFFF"]}
                                    onChange={(hex, commit) => h.setFlyExtras({ flyTrailColor: parseInt(hex.slice(1), 16) }, commit)}
                                />
                            </Row>
                        </Card>
                        <Card icon="throw" title="Ném pet" desc="Ném đủ mạnh thì pet lấy thăng bằng rồi bay về con trỏ.">
                            <ThrowDemo stick={data.throwWallStop} />
                            <Row
                                label="Chạm là dính"
                                hint="Ném mà chạm tường, trần hoặc sàn thì pet dính luôn ở đó. Chỉ khi không chạm gì thì mới bay về con trỏ."
                            >
                                <Toggle label="Chạm tường thì dính, không bay về" checked={data.throwWallStop} onChange={h.setThrowWallStop} />
                            </Row>
                        </Card>
                    </CardGrid>
                )}

                {skill.id === "swing" && (
                    <CardGrid>
                        <WebStyleCard />
                        <Card icon="web" title="Đu dây tơ từ tường" desc="Khi bám vào tường, nhân vật có thể đu sang phía đối diện.">
                            <Row label="Cho phép đu dây tơ">
                                <Toggle
                                    label="Cho phép đu dây tơ từ tường"
                                    checked={data.webSwingEnabled}
                                    onChange={(v) => h.setWebSwing(v, data.webSwingChance, true)}
                                />
                            </Row>
                            <Row label="Khả năng" disabled={!data.webSwingEnabled}>
                                <Slider
                                    label="Khả năng đu dây tơ"
                                    min={0}
                                    max={100}
                                    unit="%"
                                    value={data.webSwingChance}
                                    disabled={!data.webSwingEnabled}
                                    onChange={(v, c) => h.setWebSwing(data.webSwingEnabled, v, c)}
                                />
                            </Row>
                        </Card>
                        <Card icon="web" title="Thả dây tơ từ trần" desc="Nhân vật có thể thả dây ngay; dây dài tối đa bằng 1/3 chiều cao màn hình.">
                            <Row label="Cho phép thả dây tơ">
                                <Toggle
                                    label="Cho phép thả dây tơ từ trần"
                                    checked={data.ceilingWebEnabled}
                                    onChange={(v) =>
                                        h.setCeilingWeb(v, data.ceilingWebChance, data.ceilingWebBreakChance, true)
                                    }
                                />
                            </Row>
                            <Row label="Khả năng" disabled={!data.ceilingWebEnabled}>
                                <Slider
                                    label="Khả năng thả dây tơ từ trần"
                                    min={0}
                                    max={100}
                                    unit="%"
                                    value={data.ceilingWebChance}
                                    disabled={!data.ceilingWebEnabled}
                                    onChange={(v, c) =>
                                        h.setCeilingWeb(data.ceilingWebEnabled, v, data.ceilingWebBreakChance, c)
                                    }
                                />
                            </Row>
                            <Row label="Khả năng đứt dây" disabled={!data.ceilingWebEnabled}>
                                <Slider
                                    label="Khả năng đứt dây tơ"
                                    min={0}
                                    max={100}
                                    unit="%"
                                    value={data.ceilingWebBreakChance}
                                    disabled={!data.ceilingWebEnabled}
                                    onChange={(v, c) =>
                                        h.setCeilingWeb(data.ceilingWebEnabled, data.ceilingWebChance, v, c)
                                    }
                                />
                            </Row>
                        </Card>
                        <Card
                            icon="web"
                            title="Bắn dây tơ từ sàn lên trần"
                            desc="Nhân vật có thể bắn dây tơ lên trần khi đang ở sàn."
                        >
                            <Row label="Cho phép bắn dây tơ">
                                <Toggle
                                    label="Cho phép bắn dây tơ từ sàn lên trần"
                                    checked={data.ceilingEdgeSwingEnabled}
                                    onChange={(v) => h.setCeilingEdge(v, data.ceilingEdgeSwingChance, true)}
                                />
                            </Row>
                            <Row label="Khả năng" disabled={!data.ceilingEdgeSwingEnabled}>
                                <Slider
                                    label="Khả năng bắn dây tơ lên trần"
                                    min={0}
                                    max={100}
                                    unit="%"
                                    value={data.ceilingEdgeSwingChance}
                                    disabled={!data.ceilingEdgeSwingEnabled}
                                    onChange={(v, c) => h.setCeilingEdge(data.ceilingEdgeSwingEnabled, v, c)}
                                />
                            </Row>
                        </Card>
                        <Card
                            icon="cursor"
                            title="Tơ kéo con trỏ chuột"
                            desc="Nhân vật bắn tơ dính vào con trỏ rồi kéo từ từ về phía mình. Chuột đi lúc tơ mới bắn thì tơ trượt; giật mạnh khi đang bị kéo thì tơ đứt và nhân vật bị quăng. Tạm chiếm quyền con trỏ, có thể không chạy trên một số hệ thống Linux dùng Wayland."
                        >
                            <Row label="Cho phép tơ kéo con trỏ" hint="Chỉ có tác dụng khi bật Chạy theo con trỏ chuột.">
                                <Toggle
                                    label="Cho phép tơ kéo con trỏ"
                                    checked={data.webPullEnabled}
                                    onChange={(v) => h.setCursor({ webPullEnabled: v })}
                                />
                            </Row>
                            <Row
                                label="Khả năng"
                                hint="Xác suất mỗi lần nhân vật chạy tới nơi."
                                disabled={!data.webPullEnabled}
                            >
                                <Slider
                                    label="Khả năng tơ kéo con trỏ"
                                    min={0}
                                    max={100}
                                    step={5}
                                    unit="%"
                                    value={data.webPullChance}
                                    disabled={!data.webPullEnabled}
                                    onChange={(v, c) => h.setCursor({ webPullChance: v }, c)}
                                />
                            </Row>
                        </Card>
                    </CardGrid>
                )}

                {skill.id === "teleport" && (
                    <CardGrid>
                        <Card icon="teleport" title="Dịch chuyển thường" desc="Biến mất rồi hiện ra ở một điểm bất kỳ trên cạnh màn hình (sàn, hai tường, trần).">
                            <Row label="Khả năng" hint="Xác suất mỗi lần nhân vật nghỉ xong. 0% là tắt kiểu này.">
                                <Slider label="Khả năng dịch chuyển thường" min={0} max={100} step={1} unit="%" value={data.teleNormalChance}
                                    onChange={(v, c) => h.setTeleport({ teleNormalChance: v }, c)} />
                            </Row>
                        </Card>
                        <Card icon="teleport" title="Liên hoàn" desc="Nhảy liên tiếp khắp màn hình thành một combo rồi đáp xuống một cạnh.">
                            <Row label="Khả năng" hint="Xác suất mỗi lần nhân vật nghỉ xong. 0% là tắt kiểu này.">
                                <Slider label="Khả năng dịch chuyển liên hoàn" min={0} max={100} step={1} unit="%" value={data.teleComboChance}
                                    onChange={(v, c) => h.setTeleport({ teleComboChance: v }, c)} />
                            </Row>
                            <Row label="Số lần nhảy" disabled={data.teleComboChance === 0}>
                                <Slider label="Số lần nhảy của combo" min={2} max={8} step={1} unit="" value={data.teleComboHops}
                                    disabled={data.teleComboChance === 0} onChange={(v, c) => h.setTeleport({ teleComboHops: v }, c)} />
                            </Row>
                        </Card>
                        <Card icon="cursor" title="Tới con trỏ" desc="Dịch chuyển tới con trỏ rồi lơ lửng theo nó một lúc, sau đó rơi xuống.">
                            <Row label="Khả năng" hint="Xác suất mỗi lần nhân vật nghỉ xong, khi con trỏ đang nằm trong màn hình.">
                                <Slider label="Khả năng dịch chuyển tới con trỏ" min={0} max={100} step={1} unit="%" value={data.teleCursorChance}
                                    onChange={(v, c) => h.setTeleport({ teleCursorChance: v }, c)} />
                            </Row>
                            <Row label="Lơ lửng" hint="Thời gian nhân vật bay lơ lửng theo con trỏ trước khi rơi." disabled={data.teleCursorChance === 0}>
                                <Slider label="Thời gian lơ lửng" min={1} max={10} step={1} unit="s" value={data.teleHoverS}
                                    disabled={data.teleCursorChance === 0} onChange={(v, c) => h.setTeleport({ teleHoverS: v }, c)} />
                            </Row>
                            <Row label="Cập nhật vị trí" hint="Cứ chừng này giây nhân vật mới lấy lại vị trí con trỏ để bay theo." disabled={data.teleCursorChance === 0}>
                                <Slider label="Chu kỳ cập nhật vị trí con trỏ" min={1} max={5} step={1} unit="s" value={data.telePollS}
                                    disabled={data.teleCursorChance === 0} onChange={(v, c) => h.setTeleport({ telePollS: v }, c)} />
                            </Row>
                        </Card>
                        <Card icon="swap" title="Mang con trỏ đi" desc="Dịch chuyển tới con trỏ, nắm lấy nó rồi cùng dịch chuyển tới một chỗ khác trong màn hình. Chỗ mới ở trên không thì nhân vật rơi xuống bình thường.">
                            <Row label="Cho phép mang con trỏ đi" hint="Mặc định tắt vì kiểu này tự dời con trỏ của bạn.">
                                <Toggle label="Cho phép mang con trỏ đi" checked={data.teleCarryEnabled}
                                    onChange={(v) => h.setTeleport({ teleCarryEnabled: v }, true)} />
                            </Row>
                            <Row label="Khả năng" disabled={!data.teleCarryEnabled}>
                                <Slider label="Khả năng mang con trỏ đi" min={0} max={100} step={1} unit="%" value={data.teleCarryChance}
                                    disabled={!data.teleCarryEnabled} onChange={(v, c) => h.setTeleport({ teleCarryChance: v }, c)} />
                            </Row>
                        </Card>
                        <Card icon="sparkle" title="Nháy sáng" desc="Chớp sáng ở chỗ biến mất và chỗ hiện ra; vệt sáng nối hai điểm.">
                            <TeleportDemo style={data.teleFlashStyle} color={data.teleFlashColor} />
                            <Row label="Kiểu">
                                <Segmented label="Kiểu nháy sáng" value={data.teleFlashStyle}
                                    options={["Tắt", "Chớp", "Vệt sáng", "Lấp lánh"].map((label, value) => ({ value, label }))}
                                    onChange={(v) => h.setTeleport({ teleFlashStyle: v }, true)} />
                            </Row>
                            <Row label="Màu" disabled={data.teleFlashStyle === 0}>
                                <ColorField label="Màu nháy sáng" value={`#${data.teleFlashColor.toString(16).padStart(6, "0")}`}
                                    swatches={["#7DE3FF", "#FFFFFF", "#FF8A24", "#FF5C8A", "#B58CFF", "#2FD0A0"]}
                                    onChange={(hex, commit) => h.setTeleport({ teleFlashColor: parseInt(hex.slice(1), 16) }, commit)} />
                            </Row>
                        </Card>
                    </CardGrid>
                )}

                {!skill.ready && (
                    <Card>
                        <div className="soon-box">
                            <span className="soon-badge">Chưa khả dụng</span>
                            <p>Hiện tại, nhân vật chỉ đi bộ. Các cài đặt cho kỹ năng này chưa khả dụng.</p>
                        </div>
                    </Card>
                )}
            </div>

            {(skill.id === "fly" || skill.id === "swing") && (
                <Advanced>
                    {skill.id === "fly" && (
                        <Card
                            icon="circle"
                            title="Kích thước vòng tròn"
                            desc="Mỗi vòng tròn chọn ngẫu nhiên một bán kính trong khoảng này. Nếu vượt vùng bay, vòng tròn sẽ tự thu nhỏ để vừa màn hình."
                        >
                            <Row label="Bán kính nhỏ nhất" hint="Đơn vị là px. Không thể lớn hơn bán kính lớn nhất.">
                                <Slider
                                    label="Bán kính nhỏ nhất của vòng tròn"
                                    min={20}
                                    max={data.flyCircleRadiusMaxPx}
                                    step={5}
                                    unit=" px"
                                    value={data.flyCircleRadiusMinPx}
                                    onChange={(v, c) => h.setFlyCircleRadius("min", v, c)}
                                />
                            </Row>
                            <Row label="Bán kính lớn nhất" hint="Đơn vị là px. Không thể nhỏ hơn bán kính nhỏ nhất.">
                                <Slider
                                    label="Bán kính lớn nhất của vòng tròn"
                                    min={data.flyCircleRadiusMinPx}
                                    max={400}
                                    step={5}
                                    unit=" px"
                                    value={data.flyCircleRadiusMaxPx}
                                    onChange={(v, c) => h.setFlyCircleRadius("max", v, c)}
                                />
                            </Row>
                            <FlyCircleRadiusPreview
                                screenW={data.screenW}
                                screenH={data.screenH}
                                minRadiusPx={data.flyCircleRadiusMinPx}
                                maxRadiusPx={data.flyCircleRadiusMaxPx}
                            />
                        </Card>
                    )}
                    {skill.id === "swing" && (
                <Card icon="gauge" title="Tinh chỉnh tơ kéo con trỏ">
                    <Row label="Tốc độ kéo" hint="Càng thấp con trỏ trôi càng chậm." disabled={!data.webPullEnabled}>
                        <Slider
                            label="Tốc độ kéo"
                            min={10}
                            max={300}
                            step={10}
                            unit=" px/s"
                            value={data.pullTune.speedPxS}
                            disabled={!data.webPullEnabled}
                            onChange={(v, c) => h.setPullTune({ speedPxS: v }, c)}
                        />
                    </Row>
                    <Row label="Độ khó đứt tơ" hint="Càng cao càng khó đứt khi bạn giật chuột." disabled={!data.webPullEnabled}>
                        <Slider
                            label="Độ khó đứt tơ"
                            min={300}
                            max={5000}
                            step={100}
                            unit=" px/s"
                            value={data.pullTune.breakSpeed}
                            disabled={!data.webPullEnabled}
                            onChange={(v, c) => h.setPullTune({ breakSpeed: v }, c)}
                        />
                    </Row>
                    <Row label="Độ mạnh khi quăng" hint="Nhân vật bị văng mạnh cỡ nào khi tơ đứt. 0 = không bị quăng." disabled={!data.webPullEnabled}>
                        <Slider
                            label="Độ mạnh khi quăng"
                            min={0}
                            max={2}
                            step={0.1}
                            unit="×"
                            value={data.pullTune.flingScale}
                            disabled={!data.webPullEnabled}
                            onChange={(v, c) => h.setPullTune({ flingScale: v }, c)}
                        />
                    </Row>
                    <Row
                        label="Độ cứng của dây"
                        hint="Cao: dây giữ chặt con trỏ, kéo chuột ra rất khó (phải giật thật mạnh mới đứt). Thấp: dây mềm, chuột đi theo tay bạn dễ dàng."
                        disabled={!data.webPullEnabled}
                    >
                        <Slider
                            label="Độ cứng của dây"
                            min={0}
                            max={100}
                            step={5}
                            unit="%"
                            value={Math.round(data.pullTune.stiffness * 100)}
                            disabled={!data.webPullEnabled}
                            onChange={(v, c) => h.setPullTune({ stiffness: v / 100 }, c)}
                        />
                    </Row>
                </Card>
                    )}
                </Advanced>
            )}

            <ResetSkillsCard onReset={h.resetSkillSettings} />
        </>
    );
}