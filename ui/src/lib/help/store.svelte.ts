import { getSetting, setSetting } from "../api";
import { LEVELS, type HelpLevel } from "./texts";

/** The level of explanation is one choice for the whole app. */
export const help = $state({ level: "beginner" as HelpLevel });

export async function initHelp() {
  const v = await getSetting("help.level");
  if (LEVELS.some((l) => l.id === v)) help.level = v as HelpLevel;
}

export function setHelpLevel(level: HelpLevel) {
  help.level = level;
  return setSetting("help.level", level);
}
