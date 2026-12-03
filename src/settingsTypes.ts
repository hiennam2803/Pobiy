export type Mode = "bounce" | "stick";
export type SkillChoice = "none" | "swing" | "jump" | "teleport" | "fly";
export type ActivityLevel = "high" | "normal" | "lazy";
export interface Insets { left: number; right: number; top: number; bottom: number }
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
}
