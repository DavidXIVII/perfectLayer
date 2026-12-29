import { directive, parseFilter } from "./loot-filter-model.js";

// CompanionIO starter rules. Class names follow the PoE 2 filter vocabulary.
const categories = [
  { id: "currency", label: "Currency", classes: ["Stackable Currency"], color: "240 195 109",
    sample: { BaseType: "Exalted Orb", Class: "Stackable Currency", Rarity: "Normal", StackSize: 1 } },
  { id: "endgame", label: "Waystones", classes: ["Waystones"], color: "130 206 246",
    sample: { BaseType: "Waystone (Tier 1)", Class: "Waystones", Rarity: "Normal", AreaLevel: 65, ItemLevel: 65 } },
  { id: "equipment", label: "Equipment", classes: ["Body Armours", "Boots", "Gloves", "Helmets", "Rings", "Amulets", "Belts"],
    sample: { BaseType: "Iron Ring", Class: "Rings", Rarity: "Magic", AreaLevel: 65, ItemLevel: 65 } },
];

export function createPreset(strictness) {
  const blocks = categories.map(({ id, classes, color }) => {
    const kind = id === "equipment" && strictness === "strict" ? "Hide" : "Show";
    return [kind + " # CompanionIO category: " + id,
      '    Class == "' + classes.join('" "') + '"',
      ...(color ? ["    SetTextColor " + color] : ["    Rarity <= Magic", "    AreaLevel >= 65"]),
    ].join("\n");
  });
  return parseFilter("# CompanionIO starter filter\n\n" + blocks.join("\n\n") + "\n\nShow\n");
}

export function categoryEntries(model) {
  const entries = categories.map(category => ({ ...category, rules: [] }));
  const byId = new Map(entries.map(entry => [entry.id, entry]));
  for (const rule of model.parts) {
    if (typeof rule === "string") continue;
    const explicit = rule.lines[0].match(/# CompanionIO category: (\w+)\s*$/)?.[1];
    const classes = rule.lines.slice(1).map(directive).filter(field => field?.key === "Class");
    const selector = classes.length === 1 ? classes[0].value : "";
    const names = /^==\s+"[^"]+"(?:\s+"[^"]+")*$/.test(selector) || selector === '"Currency"'
      ? [...selector.matchAll(/"([^"]+)"/g)].map(match => match[1]) : [];
    const entry = explicit ? byId.get(explicit) : names.length && entries.find(category =>
      names.every(name => category.classes.includes(name) || (category.id === "currency" && name === "Currency")));
    if (entry) entry.rules.push(rule);
  }
  return entries.filter(entry => entry.rules.length);
}

export const sampleDrops = categories.map(({ sample }) => sample);
