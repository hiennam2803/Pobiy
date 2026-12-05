import type { SkillChoice, View } from "../../lib/settingsTypes";
import WebStyleCard from "./WebStyleCard";
import { Card, PageHeader, Row, Slider, Toggle } from "../../components/ui";

// ===== Hình minh họa kỹ năng =====
/**
 * Hình minh họa hoạt hình cho từng kỹ năng (SVG + CSS keyframes, không tốn JS).
 * Animation chỉ chạy khi tile được chọn hoặc rê chuột (xem `.skill-tile` trong styles/settings.css).
 */
export type SkillId = "none" | "walk" | "swing" | "jump" | "teleport" | "fly";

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

            {id === "jump" && (
                <>
                    <ellipse className="jump-shadow" cx="32" cy="56" rx="14" ry="3" />
                    <g className="jump-body">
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

// ===== Trang Kỹ năng =====
export interface SkillHandlers {
    setSkill: (skill: SkillChoice) => void;
    setWebSwing: (enabled: boolean, chance: number, commit: boolean) => void;
    setCeilingWeb: (enabled: boolean, chance: number, breakChance: number, commit: boolean) => void;
    setCeilingEdge: (enabled: boolean, chance: number, commit: boolean) => void;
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
    { id: "jump", name: "Nhảy", desc: "Nhân vật bật lên theo đường cong rồi hạ xuống.", color: "#63d5b8", ready: false },
    { id: "teleport", name: "Dịch chuyển", desc: "Nhân vật biến mất ở vị trí hiện tại và xuất hiện ở vị trí khác.", color: "#63d5b8", ready: false },
    { id: "fly", name: "Bay", desc: "Nhân vật có thể di chuyển tự do trên màn hình.", color: "#63d5b8", ready: false },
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
                title="Kỹ năng"
                desc="Nhân vật luôn có thể đi bộ. Bạn có thể chọn thêm một kỹ năng đặc biệt."
            />

            <section className="walk-card" style={{ "--c": "#ff9f43" } as React.CSSProperties}>
                <span className="walk-art always">
                    <SkillArt id="walk" />
                </span>
                <div className="walk-text">
                    <b>Đi bộ</b>
                    <span>Nhân vật có thể đi trên sàn, tường, trần và vòng qua các góc.</span>
                </div>
                <span className="chip chip-on pulse">Luôn bật</span>
            </section>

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

                {skill.id === "swing" && (
                    <>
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
                        <WebStyleCard />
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
                    </>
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
        </>
    );
}
