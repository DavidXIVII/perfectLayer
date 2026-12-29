const omen = (name, effect) => ({
  name: `Omen of ${name}`,
  type: "Omen",
  info: ["Stack Size: 1 / 10"],
  effects: [effect],
  usage: "Right-click in your inventory to activate. Consumed when triggered. Shift-click to unstack.",
});

const smallRewardDetails = [
  omen("Whittling", "While active in your inventory, your next Chaos Orb removes the lowest-level modifier."),
  omen("Amelioration", "While active in your inventory, prevents 75% of experience loss the next time you die."),
  omen("Dextral Exaltation", "While active in your inventory, your next Exalted Orb adds only suffix modifiers."),
  omen("Sinistral Crystallisation", "Your next Alloy, Perfect Essence, or Corrupted Essence removes only prefix modifiers."),
  omen("Chaotic Rarity", "Your next Chaos Orb replaces all modifiers on a Waystone with modifiers that do not grant item rarity."),
  {
    name: "An Audience with the King", type: "Fragment",
    effects: ["Reveals the Crux of Nothingness on the Atlas."],
  },
];

// User-supplied PoE2DB screenshot. Keep this example separate from archived market records.
export const guidingPalmReference = {
  name: "Guiding Palm of the Eye", type: "Shrine Sceptre",
  category: "Sceptres", unique: true, size: [2, 3],
  properties: ["Quality: +20%", "Spirit: 100"],
  accentedProperties: ["Quality"],
  requirements: ["Level 65", "17 Str", "38 Int"],
  skills: ["Purity of Ice"], skillIcon: "purity-of-ice.png",
  explicit: [
    "50% reduced Spirit",
    "Allies in your Presence deal (15–23) to (28–35) added Attack Cold Damage",
    "Gain 25% of Damage as Extra Cold Damage",
    "50% of your Base Life Regeneration is granted to Allies in your Presence",
    "+(20–30) to Intelligence", "25% increased Light Radius", "Grants effect of Guided Freezing Shrine",
  ],
  flavour: "“With piercing eyes, you saw through the Stillness.\nUndulating as one, you gloriously covered all in white.\nBut… I can bear you no longer.”\nThe Dreamer whispered with fogging breath, ice creeping down his hand.",
  reference: "https://poe2db.tw/us/Guiding_Palm_of_the_Eye",
};

export const briskwrapReference = {
  name: "Briskwrap", type: "Rhoahide Coat",
  category: "Ezomyte Body Armours", unique: true, size: [2, 3],
  properties: ["Quality: +20%", "Evasion Rating: (322–403)"],
  accentedProperties: ["Quality", "Evasion Rating"],
  requirements: ["Level 22", "37 Dex"],
  explicit: [
    "(60–100)% increased Evasion Rating",
    "Gain Deflection Rating equal to (20–30)% of Evasion Rating",
    "+(20–30) to Dexterity", "+(20–30)% to Cold Resistance",
    "Consume a Corpse in your Presence every 3 seconds",
    "25% chance to gain a Frenzy Charge when you consume a Corpse",
    "Gain (1–3) Life Flask Charges when you consume a Corpse",
    "Gain (1–3) Mana Flask Charges when you consume a Corpse",
  ],
  flavour: "“I carry neither food nor drink. I rely on the charity\nof my fellow wayfarers. Dead men are generous men.”\n— Taruk of the Wildmen",
  reference: "https://poe2db.tw/us/Briskwrap",
};

// The supplied 1.0 item screenshot depicts a different Redbeak from the price archive.
export function redbeakSample(archived) {
  return {
    name: archived.name, type: archived.type, size: archived.size, icon: archived.icon,
    unique: true, sourceId: archived.sourceId, marketCategory: archived.category,
    category: "Ezomyte One Hand Swords",
    properties: [
      "Quality: +20%", "Physical Damage: (23–26) to (36–40)", "Critical Hit Chance: 5%",
      "Attacks per Second: 1.705", "Weapon Range: 1.3",
    ],
    accentedProperties: ["Quality", "Physical Damage", "Attacks per Second"],
    requirements: ["Level 1"],
    skills: ["Parry"],
    explicit: [
      "Adds (13–16) to (21–24) Physical Damage", "+5% to Critical Hit Chance",
      "10% increased Attack Speed",
      "You count as on Low Life if you reached Low Life in the past 20 seconds",
      "100% increased Damage while on Low Life",
    ],
    flavour: "“Hear me, great Saqawal! Your skies blacken with the smoke of conquest. Lend us the strength to cast off our oppressors, so that we warriors of Ezomyr might fly free once more!”\n— Count Lachlann",
    reference: "https://poe2db.tw/us/Redbeak",
    referenceLeague: "Conquerors of Wraeclast",
  };
}

export function itemDisplayText(text) {
  return text.replace(/\[([^|\]]+)(?:\|([^\]]+))?\]/g, (match, tag, label) => label ?? tag);
}

// The full grid is visible in the supplied screenshots. Replay positions cover its occupied left side.
const gridWidth = 12;
const gridHeight = 10;
const largeFootprints = [[4, 4], [4, 3]];

const uniqueNinjaSections = [
  ["unique-weapons", [
    "[Bow]", "[Crossbow]", "[Dagger]", "[Mace|One Hand Mace]", "[Mace|Two Hand Mace]",
    "[Quarterstaff]", "[Sceptre]", "[Spear]", "[Staff]", "[Sword|One Hand Sword]",
    "[Talisman]", "[Wand]", "Sceptres",
  ]],
  ["unique-armours", [
    "[Buckler]", "[Focus]", "[Quiver]", "[Shield]", "Body Armour", "Boots",
    "Gloves", "Helmet", "Ezomyte Body Armours",
  ]],
  ["unique-accessories", ["Amulet", "Belt", "Ring"]],
  ["unique-flasks", ["[Flask]"]],
  ["unique-charms", ["Charm"]],
  ["unique-jewels", ["[Jewel]"]],
  ["unique-relics", ["Relic"]],
  ["unique-tablets", ["Tablet"]],
];

export function rewardSourceLinks(item, league) {
  const wikiName = item.name.replace(/['’]/g, "").replaceAll(" ", "_");
  const wiki = item.reference ?? `https://poe2db.tw/us/${encodeURIComponent(wikiName)}`;

  const leaguePath = encodeURIComponent((item.referenceLeague ?? league).toLowerCase().replaceAll(" ", ""));
  const economy = `https://poe.ninja/poe2/economy/${leaguePath}`;
  const section = item.marketSection ?? (item.unique
    ? uniqueNinjaSections.find(([, categories]) => categories.includes(item.marketCategory ?? item.category))?.[0]
    : "omens");
  const marketName = item.unique ? `${item.name} ${item.type}` : item.name;
  const itemId = item.sourceId ?? marketName.normalize("NFKD").replace(/\p{Mark}/gu, "")
    .toLowerCase().replace(/['’]/g, "").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
  const ninja = section && itemId ? `${economy}/${section}/${encodeURIComponent(itemId)}` : economy;
  return [["Wiki", wiki], ["poe.ninja", ninja]];
}

// Item effects from https://poe2db.tw/us/Omen and https://poe2db.tw/us/Desecrated_Modifiers.
const extraOmenEffects = {
  "Omen of Refreshment": "When you reach Low Life, fully recover your flask and charm charges.",
  "Omen of Resurgence": "When you reach Low Life, fully recover your Life, Mana and Energy Shield.",
  "Omen of Sinistral Erasure": "Your next Chaos Orb removes only prefix modifiers.",
  "Omen of Dextral Erasure": "Your next Chaos Orb removes only suffix modifiers.",
  "Omen of Sinistral Coronation": "Your next Regal Orb adds only prefix modifiers.",
  "Omen of Dextral Coronation": "Your next Regal Orb adds only suffix modifiers.",
  "Omen of Sinistral Alchemy": "While active in your inventory, your next Orb of Alchemy rolls the maximum number of prefix modifiers.",
  "Omen of Dextral Alchemy": "While active in your inventory, your next Orb of Alchemy rolls the maximum number of suffix modifiers.",
  "Omen of Sinistral Exaltation": "Your next Exalted Orb adds only prefix modifiers.",
  "Omen of Greater Exaltation": "Your next Exalted Orb adds two modifiers.",
  "Omen of Greater Annulment": "Your next Orb of Annulment removes two modifiers.",
  "Omen of Sinistral Annulment": "Your next Orb of Annulment removes only prefix modifiers.",
  "Omen of Dextral Annulment": "Your next Orb of Annulment removes only suffix modifiers.",
  "Omen of Chaotic Quantity": "Your next Chaos Orb replaces a Waystone's modifiers with ones that do not grant pack size.",
  "Omen of Chaotic Monsters": "Your next Chaos Orb replaces a Waystone's modifiers with ones that do not grant monster rarity.",
  "Omen of Chaotic Effectiveness": "Your next Chaos Orb replaces a Waystone's modifiers with ones that do not grant monster effectiveness.",
  "Omen of the Blessed": "Your next Divine Orb rerolls only implicit modifiers.",
  "Omen of Sanctification": "Your next Divine Orb used on a rare item Sanctifies it.",
  "Omen of Corruption": "Your next Vaal Orb always changes the item.",
  "Omen of Chance": "Your next Orb of Chance cannot destroy the item.",
  "Omen of Abyssal Echoes": "The next time you reveal Desecrated modifiers, you can reroll the choices once.",
  "Omen of Answered Prayers": "The next Shrine you activate grants one extra effect.",
  "Omen of Dextral Crystallisation": "Your next Alloy, Perfect Essence, or Corrupted Essence removes only suffix modifiers.",
  "Omen of Gambling": "Your next gamble has a 50% chance to cost no Gold and leave this Omen unspent.",
  "Omen of Light": "Your next Orb of Annulment can remove only Desecrated modifiers.",
  "Omen of Reinforcements": "The next Rogue Exile you encounter calls in an ally.",
  "Omen of Secret Compartments": "You can open the next Strongbox you interact with again.",
  "Omen of Sinistral Necromancy": "Your next Desecration adds only prefix modifiers.",
  "Omen of the Hunt": "The next Possessed monster you kill releases every Azmeri Spirit possessing it.",
  "Omen of Bartering": "The Vendor misjudges the Gold value of the next item you sell.",
  "Omen of Catalysing Exaltation": "Your next Exalted Orb spends all Catalyst Quality to favour a modifier of the corresponding type.",
  "Omen of Dextral Necromancy": "Your next Desecration adds only suffix modifiers.",
  "Omen of Putrefaction": "Your next Desecration replaces all modifiers with up to six unrevealed modifiers and corrupts the item.",
  "Omen of the Ancients": "Your next Orb of Chance upgrades the item to a random Unique of the same item class.",
  "Omen of the Blackblooded": "Your next Weapon or Jewellery Desecration guarantees a random Kurgal modifier.",
  "Omen of the Liege": "Your next Weapon or Jewellery Desecration guarantees a random Amanamu modifier.",
  "Omen of the Sovereign": "Your next Weapon or Jewellery Desecration guarantees a random Ulaman modifier.",
};

export async function loadRitualCatalog() {
  const response = await fetch(new URL("./ritual-reward-catalog.json", import.meta.url));
  if (!response.ok) throw new Error("Reward catalog unavailable");
  return response.json();
}

export function archivedRewardPool(catalog) {
  const known = new Map(smallRewardDetails.map(item => [item.name, item]));
  return catalog.small.map(item => {
    const details = known.get(item.name);
    const effect = extraOmenEffects[item.name];
    if (details) return { ...details, ...item };
    if (!effect) return item;
    return { ...item, effects: [effect] };
  });
}

export function rerollRewards(small, uniques, previousLarge = [], reference) {
  const used = new Set();
  const occupied = new Set();
  const offer = [];
  const randomIndex = length => Math.floor(Math.random() * length);
  function pick(pool) {
    const eligible = pool.filter(item => !used.has(item.name));
    const item = eligible[randomIndex(eligible.length)];
    if (item) used.add(item.name);
    return item;
  }

  function cellsFor(x, y, width, height) {
    const cells = [];
    for (let row = y; row < y + height; row++) {
      for (let column = x; column < x + width; column++) cells.push((row - 1) * gridWidth + column - 1);
    }
    return cells;
  }

  for (const [index, [width, height]] of largeFootprints.entries()) {
    const available = uniques.filter(({ size: [w, h] }) => w <= width && h <= height && w * h > 1);
    const item = index === 0 && reference ? reference
      : pick(available.filter(item => !previousLarge.includes(item.name))) ?? pick(available);
    if (!item) continue;
    const [w, h] = item.size;
    let position;
    for (let x = 1; !position && x <= gridWidth - w + 1; x++) {
      for (let y = 1; y <= gridHeight - h + 1; y++) {
        if (cellsFor(x, y, w, h).every(cell => !occupied.has(cell))) {
          position = [x, y];
          break;
        }
      }
    }
    if (!position) continue;
    const [x, y] = position;
    for (const cell of cellsFor(x, y, w, h)) occupied.add(cell);
    used.add(item.name);
    offer.push([item, [x, y, w, h]]);
  }

  const singleUniques = uniques.filter(({ size: [w, h] }) => w === 1 && h === 1);
  const free = [];
  for (let x = 1; x <= gridWidth; x++) {
    for (let y = 1; y <= gridHeight; y++) {
      if (!occupied.has((y - 1) * gridWidth + x - 1)) free.push([x, y]);
    }
  }
  // Simulate 16–26 offerings; 26 was observed in the complete replay.
  const count = 16 + randomIndex(11);
  const largeCount = offer.length;
  const repeatableOmens = [];
  for (let index = largeCount; index < Math.min(count, largeCount + free.length); index++) {
    const repeat = index >= 5 && repeatableOmens.length > 0 && randomIndex(5) === 0;
    const item = repeat ? repeatableOmens.splice(randomIndex(repeatableOmens.length), 1)[0]
      : pick(index < 5 ? singleUniques : small) ?? pick(small);
    if (!item) break;
    if (!repeat && item.type === "Omen") repeatableOmens.push(item);
    offer.push([item, free[index - largeCount]]);
  }
  return offer.sort(([, [ax, ay]], [, [bx, by]]) => ay - by || ax - bx);
}

export function rewardVisibility(item, { minimum, maximum = Infinity, highlight, hide }) {
  const visible = !(item.divine < minimum || item.divine > maximum || item.exalted < hide);
  return { visible, highlighted: visible && item.exalted >= highlight };
}

export function rewardPrice(item, cache) {
  if (!cache) return {};
  const { uniques, exchange } = cache;
  return (item.unique ? uniques[item.sourceId]
    : exchange[item.sourceId] ?? exchange[item.name.toLowerCase()]) ?? {};
}

// Match the in-game analyser's denomination and rounding for an exact quantity.
export function formatRitualPrice({ divine, exalted }, count = 1) {
  const divineTotal = divine * count;
  const useExalted = !(divineTotal >= 1) && exalted > 0;
  const amount = useExalted ? exalted * count : divineTotal;
  const unit = useExalted ? "e" : "d";
  if (!Number.isFinite(amount) || amount <= 0) return "—";
  if (amount < 0.00000001) return `<0.00000001${unit}`;
  const decimals = Math.min(8, Math.max(0, 3 - Math.floor(Math.log10(amount))));
  const fixed = amount.toFixed(decimals);
  return `${decimals ? fixed.replace(/0+$/, "").replace(/\.$/, "") : fixed}${unit}`;
}

export function summarizeRewards(rewards, thresholds, priceFor) {
  const entries = rewards.map(reward => {
    const price = priceFor(reward);
    return { reward, price, ...rewardVisibility(price, thresholds) };
  });
  const groups = new Map();
  for (const entry of entries) {
    if (!entry.visible) continue;
    const { reward } = entry;
    const key = reward.item.sourceId ?? reward.item.name;
    if (!groups.has(key)) groups.set(key, { ...entry, rewards: [], quantity: 0 });
    const group = groups.get(key);
    group.rewards.push(reward);
    group.quantity += reward.quantity ?? 1;
  }
  const value = ({ price, quantity }) => (price.divine ?? 0) * quantity;
  const visible = [...groups.values()].sort((a, b) => value(b) - value(a));
  let total = 0;
  let unpriced = 0;
  for (const entry of visible) {
    total += value(entry);
    if (!(entry.price.divine > 0 || entry.price.exalted > 0)) unpriced++;
  }
  return { entries, visible, total, unpriced };
}
