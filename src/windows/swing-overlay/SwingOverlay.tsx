import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { webPath, type WebShape } from "../../lib/webStyle";

/** Khớp `SwingFrame` trong sim_loop.rs: đoạn dây + kiểu vẽ của model đang dùng. */
interface SwingLine {
  anchorX: number;
  anchorY: number;
  petX: number;
  petY: number;
  color: string;
  thickness: number;
  opacity: number;
  shape: WebShape;
}

export default function SwingOverlay() {
  const [line, setLine] = useState<SwingLine | null>(null);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    listen<SwingLine>("swing-line", (event) => setLine(event.payload))
      .then((stop) => {
        if (cancelled) {
          stop();
        } else {
          unlisten = stop;
        }
      })
      .catch((error) => console.error("Không nghe được sự kiện sợi tơ", error));

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  return (
    <svg className="swing-overlay" aria-hidden="true">
      {line && (
        <path
          className="swing-web"
          d={webPath(line.anchorX, line.anchorY, line.petX, line.petY, line.shape, line.thickness)}
          stroke={line.color}
          strokeWidth={line.thickness}
          strokeOpacity={line.opacity}
          strokeLinecap="round"
          strokeLinejoin="round"
          fill="none"
        />
      )}
    </svg>
  );
}
