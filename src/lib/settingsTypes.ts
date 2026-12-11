export type Mode = "bounce" | "stick";
export type SkillChoice = "none" | "swing" | "teleport" | "fly";
export type FlyStyle = "arc" | "sine" | "circle";
export type ActivityLevel = "high" | "normal" | "lazy";
export interface Insets { left: number; right: number; top: number; bottom: number }
/** Thông số chỉnh được của tơ kéo con trỏ (khớp `PullTuning` bên Rust). */
export interface PullTune {
    speedPxS: number;
    minS: number;
    maxS: number;
    shootMs: number;
    rampS: number;
    slowZonePx: number;
    breakPx: number;
    breakSpeed: number;
    flingScale: number;
    dodgePx: number;
    startMaxSpeed: number;
    stiffness: number;
}
export interface View {
    mode: Mode;
    insets: Insets;
    screenW: number;
    screenH: number;
    petW: number;
    petH: number;
    petSize: number;
    skill: SkillChoice;
    activityLevel: ActivityLevel;
    webSwingEnabled: boolean;
    webSwingChance: number;
    /** Khả năng cất cánh của kỹ năng Bay (% mỗi lần nhân vật nghỉ xong). */
    flyChance: number;
    /** Tốc độ bay (%), áp dụng cho mọi kiểu bay. */
    flySpeedPct: number;
    flyOrbitLoops: number;
    flyTrailStyle: number;
    flyTrailColor: number;
    throwWallStop: boolean;
    flyArcChance: number;
    flySineChance: number;
    flyCircleChance: number;
    flyCursorOrbitChance: number;
    flyCircleRadiusMinPx: number;
    flyCircleRadiusMaxPx: number;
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
    greetEnabled: boolean;
    greetAwayMin: number;
    /** Chạy tới nút thu nhỏ (–) của ứng dụng đang phóng to rồi bấm (mặc định tắt) và xác suất % mỗi lần hết nghỉ. */
    minimizeEnabled: boolean;
    minimizeChance: number;
    /** Thời gian hồi cố định (giây) sau mỗi lần bấm; 0 = không hồi. */
    minimizeCdS: number;
    chaseEnabled: boolean;
    chaseChance: number;
    chaseMinS: number;
    chaseMaxS: number;
    /** Con trỏ phải đứng yên bao lâu (giây) thì nhân vật mới chạy lại gần. */
    chaseStillS: number;
    startleEnabled: boolean;
    webPullEnabled: boolean;
    webPullChance: number;
    cursorZonePct: number;
    pullTune: PullTune;
    /** Nghỉ giữa các phản ứng (ngạc nhiên khi bấm, giật mình): ngẫu nhiên trong [min, max] giây; 0 = không nghỉ. */
    reactionCdMinS: number;
    reactionCdMaxS: number;
}

/** Nhóm cài đặt con trỏ chuột (đuổi theo, giật mình, tơ kéo con trỏ) lưu cùng một lệnh. */
export type CursorPatch = Partial<
    Pick<View, "chaseEnabled" | "chaseChance" | "chaseMinS" | "chaseMaxS" | "chaseStillS" | "startleEnabled" | "webPullEnabled" | "webPullChance" | "cursorZonePct">
>;