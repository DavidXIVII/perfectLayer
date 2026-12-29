export const tierBounds = { min: 1, max: 16 };
export const reviveBounds = { min: 0, max: 6 };
export const yieldBounds = { min: 1, max: 999 };
export const waystoneRarities = ["rare", "magic", "normal"];
export const waystoneYields = [
  { key: "itemQuantity", label: "Item Quantity", shortcut: "m q" },
  { key: "itemRarity", label: "Item Rarity", shortcut: "m rar" },
  { key: "packSize", label: "Pack Size", shortcut: "k s" },
  { key: "monsterRarity", label: "Monster Rarity", shortcut: "r rar" },
  { key: "monsterEffectiveness", label: "Monster Effectiveness", shortcut: "r ef" },
  { key: "dropChance", label: "Waystone Drop Chance", shortcut: "p c" },
];

function optionalNumber(raw, label, { min, max }) {
  if (raw === "" || raw == null) return undefined;
  const value = Number(raw);
  if (!Number.isInteger(value) || value < min || value > max) {
    throw new RangeError(`${label} must be a whole number from ${min} to ${max}.`);
  }
  return value;
}

function digitRange(min, max) {
  if (min === max) return String(min);
  if (min === 0 && max === 9) return "\\d";
  if (max === min + 1) return `[${min}${max}]`;
  return `[${min}-${max}]`;
}

function inclusiveRange(min, max) {
  const parts = [];
  if (min < 10) parts.push(digitRange(min, Math.min(max, 9)));
  if (max >= 10) parts.push(`1${digitRange(Math.max(min, 10) - 10, max - 10)}`);
  return parts.length === 1 ? parts[0] : `(${parts.join("|")})`;
}

function atLeast(minimum) {
  if (minimum === 0) return "\\d+";
  const digits = String(minimum);
  const threshold = digits.replace(/0+$/, "");
  const trailingZeros = digits.length - threshold.length;
  const parts = [];
  for (let index = threshold.length - 1; index >= 0; index--) {
    const remaining = digits.length - index - 1;
    const lower = Number(digits[index]) + (remaining > trailingZeros ? 1 : 0);
    if (lower <= 9) {
      parts.push(digits.slice(0, index) + digitRange(lower, 9) + "\\d".repeat(remaining));
    }
  }
  // Waystone headers display percentages without leading zeros.
  parts.push(`\\d{${digits.length + 1},}`);
  return `(${parts.join("|")})`;
}

function readRange(lower, upper, label, bounds) {
  const min = optionalNumber(lower, `Minimum ${label}`, bounds) ?? bounds.min;
  const max = optionalNumber(upper, `Maximum ${label}`, bounds) ?? bounds.max;
  if (min > max) throw new RangeError(`Minimum ${label} cannot exceed maximum ${label}.`);
  return min === bounds.min && max === bounds.max ? "" : inclusiveRange(min, max);
}

export function waystonePropertyClauses(properties) {
  const tier = readRange(properties.tierMin, properties.tierMax, "tier", tierBounds);
  const revives = readRange(properties.revivesMin, properties.revivesMax, "revives", reviveBounds);
  const yields = waystoneYields.flatMap(({ key, label, shortcut }) => {
    const min = optionalNumber(properties[key], label, yieldBounds);
    if (min === undefined) return [];
    const threshold = properties.roundYield ? Math.floor(min / 10) * 10 : min;
    return [`${shortcut}.*\\+${atLeast(threshold)}%`];
  });
  const yieldClauses = properties.yieldMatch === "any" && yields.length > 1 ? [yields.join("|")] : yields;
  const required = revives ? [`le: ${revives}\\b`, ...yieldClauses] : yieldClauses;
  const rarities = waystoneRarities.filter(rarity => properties[rarity]).map(rarity => rarity[0]);
  if (rarities.length && rarities.length < waystoneRarities.length) {
    const rarity = rarities.length === 1 ? rarities[0] : `[${rarities.join("")}]`;
    required.push(`y: ${rarity}`);
  }
  if (properties.corruption === "corrupted") required.push("corr");
  if (properties.corruption === "uncorrupted") required.push("!corr");
  if (properties.delirious) required.push("delir");
  return { tier, required };
}
