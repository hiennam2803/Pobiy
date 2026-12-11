import { useEffect, useState } from "react";
import type { CursorPatch, FlyStyle, PullTune, SkillChoice, View } from "../../../lib/settingsTypes";
import WebStyleCard from "../cards/WebStyleCard";
import { Advanced, Card, CardGrid, NumberField, PageHeader, Row, Slider, Toggle } from "../../../components/ui";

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
    { id: "teleport", name: "Dịch chuyển", desc: "Nhân vật biến mất ở vị trí hiện tại và xuất hiện ở vị trí khác.", color: "#63d5b8", ready: false },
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

    // Thẻ dùng chung: nằm trong lưới của kỹ năng Đu tơ, hoặc đứng riêng ở các kỹ năng khác.
    const chaseCard = (
            <Card
                title="Chạy theo con trỏ chuột"
                wide
                desc="Khi con trỏ đứng yên đủ lâu (chỉnh trong Nâng cao), nhân vật bò theo sàn, tường, trần tới gần con trỏ rồi dừng. Con trỏ đang di chuyển thì nhân vật không chạy lại."
            >
                <Row
                    label="Cho phép chạy theo con trỏ"
                    hint="Chỉ chạy lại gần khi con trỏ đứng yên; bạn di chuyển chuột lại thì nhân vật dừng. Không chạy khi đang ngủ, đang bị cầm hoặc đứng trên mép cửa sổ."
                >
                    <Toggle
                        label="Cho phép chạy theo con trỏ"
                        checked={data.chaseEnabled}
                        onChange={(v) => h.setCursor({ chaseEnabled: v })}
                    />
                </Row>
                <Row
                    label="Khả năng"
                    hint="Xác suất mỗi lần nhân vật hết thời gian nghỉ."
                    disabled={!data.chaseEnabled}
                >
                    <Slider
                        label="Khả năng chạy theo con trỏ"
                        min={0}
                        max={100}
                        step={5}
                        unit="%"
                        value={data.chaseChance}
                        disabled={!data.chaseEnabled}
                        onChange={(v, c) => h.setCursor({ chaseChance: v }, c)}
                    />
                </Row>
                <Row
                    label="Giật mình"
                    hint="Chuột lao nhanh về phía nhân vật thì nó dừng lại và phát ảnh Ngạc nhiên (cần ảnh Ngạc nhiên trong mục Nhân vật)."
                >
                    <Toggle
                        label="Giật mình khi chuột lao tới"
                        checked={data.startleEnabled}
                        onChange={(v) => h.setCursor({ startleEnabled: v })}
                    />
                </Row>
            </Card>
    );

    return (
        <>
            <PageHeader
                icon="skill"
                title="Kỹ năng"
                desc="Nhân vật luôn đi bộ được. Chọn thêm một kỹ năng đặc biệt."
            />

            <section className="walk-card" style={{ "--c": "#ff9f43" } as React.CSSProperties}>
                <span className="walk-art always">
                    <SkillArt id="walk" />
                </span>
                <div className="walk-text">
                    <b>Đi bộ</b>
                    <span>Đi trên sàn, tường, trần và vòng qua các góc.</span>
                </div>
                <span className="chip chip-on pulse">Luôn bật</span>
            </section>

            {/* Chạy theo con trỏ là hành vi mặc định, luôn chỉnh được dù có chọn kỹ năng đặc biệt hay không */}
            <CardGrid>{chaseCard}</CardGrid>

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
                        <Card title="Tốc độ bay" desc="Áp dụng cho mọi kiểu bay: vòng cung, hình sin, vòng tròn, bay thẳng quãng ngắn và bay quanh chuột." wide>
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
                        <Card title="Vòng quanh chuột và vệt bay" wide>
                            <Row label="Số vòng quanh chuột">
                                <Slider label="Số vòng quanh chuột" min={1} max={5} value={data.flyOrbitLoops}
                                    onChange={(v, c) => h.setFlyExtras({ flyOrbitLoops: v }, c)} />
                            </Row>
                            <Row label="Vệt bay">
                                <select aria-label="Kiểu vệt bay" value={data.flyTrailStyle}
                                    onChange={(e) => h.setFlyExtras({ flyTrailStyle: +e.target.value }, true)}>
                                    {["Tắt", "Khói", "Lấp lánh", "Tia sáng"].map((name, i) => <option key={name} value={i}>{name}</option>)}
                                </select>
                                <input type="color" aria-label="Màu vệt bay"
                                    value={`#${data.flyTrailColor.toString(16).padStart(6, "0")}`}
                                    onChange={(e) => h.setFlyExtras({ flyTrailColor: parseInt(e.target.value.slice(1), 16) }, true)} />
                            </Row>
                        </Card>
                        <Card title="Ném pet" desc="Ném đủ mạnh thì pet lấy thăng bằng rồi bay về con trỏ." wide>
                            <Row
                                label="Chạm tường thì dính, không bay về"
                                hint="Ném mà chạm tường, trần hoặc sàn thì pet dính luôn ở đó. Chỉ khi không chạm gì thì mới bay về con trỏ."
                            >
                                <Toggle
                                    label="Chạm tường thì dính, không bay về"
                                    checked={data.throwWallStop}
                                    onChange={h.setThrowWallStop}
                                />
                            </Row>
                        </Card>
                        <Card title="Tỷ lệ bay thường" desc="Tỷ lệ kích hoạt cho các chuyến bay thường. Ba kiểu bay bên dưới luôn cộng lại thành 100%; quãng ngắn sẽ bay thẳng." wide>
                            <Row
                                label="Kích hoạt bay"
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
                        <Card
                            title="Bay vòng quanh chuột"
                            desc="Pet bay đuổi theo con trỏ với tốc độ giới hạn; nếu tiếp cận được, pet sẽ lượn tròn một vòng rồi tiếp tục bay thẳng theo quán tính tới mặt đầu tiên gặp để đáp. Nếu không đuổi kịp trong 5 giây, pet bay thẳng theo hướng đuổi để đáp."
                            wide
                        >
                            <Row
                                label="Tỷ lệ kích hoạt chế độ"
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
                        </Card>
                        <Card
                            title="Kích thước vòng tròn"
                            desc="Mỗi vòng tròn chọn ngẫu nhiên một bán kính trong khoảng này. Nếu vượt vùng bay, vòng tròn sẽ tự thu nhỏ để vừa màn hình."
                            wide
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
                    </CardGrid>
                )}

                {skill.id === "swing" && (
                    <CardGrid>
                        <WebStyleCard />
                        <Card title="Đu dây tơ từ tường" desc="Khi bám vào tường, nhân vật có thể đu sang phía đối diện.">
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
                        <Card title="Thả dây tơ từ trần" desc="Nhân vật có thể thả dây ngay; dây dài tối đa bằng 1/3 chiều cao màn hình.">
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

                {!skill.ready && (
                    <Card>
                        <div className="soon-box">
                            <span className="soon-badge">Chưa khả dụng</span>
                            <p>Hiện tại, nhân vật chỉ đi bộ. Các cài đặt cho kỹ năng này chưa khả dụng.</p>
                        </div>
                    </Card>
                )}
            </div>

            <Advanced>
                <Card title="Chạy theo con trỏ: thời gian và vùng chuột">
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
                        onCommit={(v) => h.setCursor({ chaseStillS: v })}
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
                        onCommit={(v) => h.setCursor({ chaseMinS: v, chaseMaxS: Math.max(data.chaseMaxS, v) })}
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
                        onCommit={(v) => h.setCursor({ chaseMaxS: v, chaseMinS: Math.min(data.chaseMinS, v) })}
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
                        onChange={(v, c) => h.setCursor({ cursorZonePct: v }, c)}
                    />
                </Row>
                </Card>
                {skill.id === "swing" && (
                <Card title="Tinh chỉnh tơ kéo con trỏ">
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

            <ResetSkillsCard onReset={h.resetSkillSettings} />
        </>
    );
}