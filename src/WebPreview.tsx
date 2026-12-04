import { useEffect, useState } from "react";
import { webPath, type WebShape } from "./webStyle";

interface Props {
  color: string;
  thickness: number;
  opacity: number;
  shape: WebShape;
}

const W = 320;
const H = 110;
const ANCHOR_X = W / 2;
const ANCHOR_Y = 10;
const LENGTH = 74;
const MAX_ANGLE = (38 * Math.PI) / 180;
const PERIOD_MS = 2600;

/** Xem trước sợi tơ: một con lắc nhỏ đung đưa để thấy rõ hình dáng khi dây chuyển động. */
export default function WebPreview({ color, thickness, opacity, shape }: Props) {
  const [angle, setAngle] = useState(0.5);

  useEffect(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    let raf = 0;
    const start = performance.now();
    const tick = (now: number) => {
      setAngle(Math.sin(((now - start) / PERIOD_MS) * Math.PI * 2) * MAX_ANGLE);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, []);

  const px = ANCHOR_X + Math.sin(angle) * LENGTH;
  const py = ANCHOR_Y + Math.cos(angle) * LENGTH;

  return (
    <div className="web-preview" aria-hidden="true">
      <svg viewBox={`0 0 ${W} ${H}`} width="100%" height={H}>
        <line className="wp-ceiling" x1="0" y1="4" x2={W} y2="4" />
        <circle className="wp-anchor" cx={ANCHOR_X} cy={ANCHOR_Y - 4} r="4" />
        <path
          d={webPath(ANCHOR_X, ANCHOR_Y - 4, px, py, shape, thickness)}
          stroke={color}
          strokeWidth={thickness}
          strokeOpacity={opacity}
          strokeLinecap="round"
          strokeLinejoin="round"
          fill="none"
        />
        <g transform={`translate(${px} ${py + 10})`}>
          <circle r="11" className="wp-body" />
          <circle cx="-4" cy="-2" r="2.4" fill="#fff" />
          <circle cx="4" cy="-2" r="2.4" fill="#fff" />
          <circle cx="-3.5" cy="-1.8" r="1.1" fill="#12142b" />
          <circle cx="4.5" cy="-1.8" r="1.1" fill="#12142b" />
        </g>
      </svg>
    </div>
  );
}
