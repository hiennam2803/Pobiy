import SkillArt, { type SkillId } from "./SkillArt";
import type { ActivityLevel, SkillChoice, View } from "./settingsTypes";
import { Card, ChoiceCards, PageHeader, Row, Slider, Toggle } from "./ui";

export interface SkillHandlers {
    setSkill: (skill: SkillChoice) => void;
    setActivityLevel: (level: ActivityLevel) => void;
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
    { id: "none", name: "Không dùng", desc: "Nhân vật chỉ đi bộ, không có kỹ năng đặc biệt. Hợp với bò, chó, gà.", color: "#9aa3b8", ready: true },
    { id: "swing", name: "Đu tơ", desc: "Đu giữa hai tường, thả dây từ trần, bắn tơ lên trần. Hợp với nhện, khỉ.", color: "#9a7bff", ready: true },
    { id: "jump", name: "Nhảy", desc: "Phóng theo đường cong rồi tiếp đất. Hợp với mèo, thỏ, slime.", color: "#ff9f43", ready: false },
    { id: "teleport", name: "Dịch chuyển", desc: "Mờ dần ở điểm này, hiện ra ở điểm khác. Hợp với ma, phù thủy, robot.", color: "#ff6bb5", ready: false },
    { id: "fly", name: "Bay", desc: "Di chuyển không chịu trọng lực. Hợp với chim, rồng, dơi.", color: "#38d6f5", ready: false },
];

export default function SkillsPage({ data, h }: { data: View; h: SkillHandlers }) {
    const skill = SKILLS.find((s) => s.id === data.skill) ?? SKILLS[0];

    return (
        <>
            <PageHeader
                title="Kỹ năng"
                desc="Đi bộ luôn bật. Ngoài ra bạn chọn MỘT kỹ năng đặc biệt cho nhân vật: nhện đu tơ, mèo nhảy, ma dịch chuyển, bò thì không cần."
            />

            <section className="walk-card" style={{ "--c": "#4ade80" } as React.CSSProperties}>
                <span className="walk-art always">
                    <SkillArt id="walk" />
                </span>
                <div className="walk-text">
                    <b>Đi bộ</b>
                    <span>Đi dọc sàn, tường và trần, vòng qua góc. Kỹ năng nền, luôn bật.</span>
                </div>
                <span className="chip chip-on pulse">Luôn bật</span>
            </section>

            <Card title="Mức hoạt động" desc="Thời gian pet nghỉ giữa các lần đi lại.">
                <ChoiceCards<ActivityLevel>
                    label="Mức hoạt động"
                    value={data.activityLevel}
                    onChange={h.setActivityLevel}
                    options={[
                        { value: "high", title: "Nhiều", desc: "Nghỉ ngắn nhất" },
                        { value: "normal", title: "Bình thường", desc: "Nghỉ gấp 2" },
                        { value: "lazy", title: "Lười", desc: "Nghỉ gấp 4" },
                    ]}
                />
            </Card>

            <h2 className="group-title">Kỹ năng đặc biệt · chọn một</h2>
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
                                <span className="chip">Bấm để chọn</span>
                            ) : (
                                <span className="chip chip-soon">Sắp có</span>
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
                            <p>Nhân vật sẽ không đu tơ, nhảy, dịch chuyển hay bay.</p>
                        </div>
                    </Card>
                )}

                {skill.id === "swing" && (
                    <>
                        <Card title="Đu tơ từ tường" desc="Nhện bám tường có thể đu về phía bên kia.">
                            <Row label="Cho phép đu tơ">
                                <Toggle
                                    label="Cho phép đu tơ từ tường"
                                    checked={data.webSwingEnabled}
                                    onChange={(v) => h.setWebSwing(v, data.webSwingChance, true)}
                                />
                            </Row>
                            <Row label="Xác suất" disabled={!data.webSwingEnabled}>
                                <Slider
                                    label="Xác suất đu tơ"
                                    min={0}
                                    max={100}
                                    unit="%"
                                    value={data.webSwingChance}
                                    disabled={!data.webSwingEnabled}
                                    onChange={(v, c) => h.setWebSwing(data.webSwingEnabled, v, c)}
                                />
                            </Row>
                        </Card>
                        <Card title="Thả tơ từ trần" desc="Không chờ trước khi thả; dây dài tối đa 1/3 chiều cao màn hình.">
                            <Row label="Cho phép thả tơ">
                                <Toggle
                                    label="Cho phép thả tơ từ trần"
                                    checked={data.ceilingWebEnabled}
                                    onChange={(v) =>
                                        h.setCeilingWeb(v, data.ceilingWebChance, data.ceilingWebBreakChance, true)
                                    }
                                />
                            </Row>
                            <Row label="Xác suất" disabled={!data.ceilingWebEnabled}>
                                <Slider
                                    label="Xác suất thả tơ từ trần"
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
                            <Row label="Tỷ lệ đứt dây" disabled={!data.ceilingWebEnabled}>
                                <Slider
                                    label="Tỷ lệ đứt dây"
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
                            title="Bắn tơ từ sàn lên trần"
                            desc="Điểm neo ngẫu nhiên trên trần, lệch ngang tối đa 0,6 lần khoảng cách dọc từ pet lên trần để dây không kéo pet xuống sàn."
                        >
                            <Row label="Cho phép bắn tơ">
                                <Toggle
                                    label="Cho phép bắn tơ từ sàn lên trần"
                                    checked={data.ceilingEdgeSwingEnabled}
                                    onChange={(v) => h.setCeilingEdge(v, data.ceilingEdgeSwingChance, true)}
                                />
                            </Row>
                            <Row label="Xác suất" disabled={!data.ceilingEdgeSwingEnabled}>
                                <Slider
                                    label="Xác suất bắn tơ lên trần"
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
                            <span className="soon-badge">Sắp có</span>
                            <p>Kỹ năng này chưa hoạt động nên nhân vật tạm thời chỉ đi bộ. Chưa có tùy chọn nào để chỉnh.</p>
                        </div>
                    </Card>
                )}
            </div>
        </>
    );
}
