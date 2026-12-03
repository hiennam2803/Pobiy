/**
 * Hình minh họa hoạt hình cho từng kỹ năng (SVG + CSS keyframes, không tốn JS).
 * Animation chỉ chạy khi tile được chọn hoặc rê chuột (xem `.skill-tile` trong styles.css).
 */
export type SkillId = "none" | "walk" | "swing" | "jump" | "teleport" | "fly";

export default function SkillArt({ id }: { id: SkillId }) {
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
