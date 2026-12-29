// Gameplay terms cross-checked against https://poe2db.tw/us/Keywords.
const keywords = [
  ["Accuracy Rating", "Improves an attack’s chance to hit a target that can evade it. Accuracy for player attacks falls off with distance.", ["Accuracy"]],
  ["Ailments", "A group of debuffs that includes Bleeding, Ignite, Chill, Freeze, Shock, Electrocute and Poison.", ["Ailment"]],
  ["Armour", "Reduces physical damage taken from hits by default. It is more effective against smaller hits."],
  ["Armour Break", "Lowers the target’s Armour. When an enemy’s Armour is fully broken, the enemy takes additional physical damage from hits.", ["Fully Broken Armour"]],
  ["Attributes", "Strength, Dexterity and Intelligence help you meet equipment and skill requirements. Each also grants an inherent bonus.", ["Attribute"]],
  ["Bleeding", "An ailment that deals physical damage over time directly to Life. Moving or Aggravated targets take more bleed damage.", ["Bleed"]],
  ["Block", "Prevents the damage from a hit. A blocked hit can still cause a stun.", ["Block Chance", "Chance to Block"]],
  ["Chain", "A chaining effect redirects to another target after it hits an enemy.", ["Chains", "Chaining"]],
  ["Chaos Damage", "Chaos Resistance reduces this damage type. It depletes twice as much Energy Shield as other damage types would for the same damage taken."],
  ["Chill", "An ailment that slows the target. Cold hits can inflict it.", ["Chilled"]],
  ["Cold Damage", "Cold Resistance reduces this damage type. Cold hits can Chill and build up Freeze."],
  ["Corpses", "Slain enemies can leave corpses for skills and effects to use. Unique monster corpses cannot be consumed.", ["Corpse"]],
  ["Critical Hit Chance", "The chance for a hit to deal critical damage. Attacks usually use the weapon’s base chance, while spells usually have their own."],
  ["Critical Hits", "Critical hits deal twice normal damage by default. Critical Damage Bonus modifiers change this multiplier.", ["Critical Hit"]],
  ["Critical Damage Bonus", "The extra damage a critical hit deals. Its default value is +100%."],
  ["Dexterity", "An attribute used for equipment and skill requirements. Each point grants 6 Accuracy Rating."],
  ["Elemental Resistances", "Fire, Cold and Lightning Resistances each reduce damage of their own type.", ["Elemental Resistance"]],
  ["Cold Resistance", "Reduces cold damage taken, up to your maximum Cold Resistance."],
  ["Fire Resistance", "Reduces fire damage taken, up to your maximum Fire Resistance."],
  ["Lightning Resistance", "Reduces lightning damage taken, up to your maximum Lightning Resistance."],
  ["Chaos Resistance", "Reduces chaos damage taken, up to your maximum Chaos Resistance."],
  ["Energy Shield", "Absorbs damage before Life and can recharge after a short delay. Bleeding and Poison bypass it."],
  ["Evasion Rating", "Gives a chance to avoid enemy hits. The attacker’s Accuracy affects that chance.", ["Evasion"]],
  ["Deflection Rating", "Gives a chance to reduce damage from a hit. The attacker’s Accuracy affects that chance.", ["Deflection"]],
  ["Fire Damage", "Fire Resistance reduces this damage type. Fire hits build Flammability, which gives a chance to Ignite."],
  ["Fork", "A projectile that forks splits into two after it hits an enemy, provided it did not split or pierce that enemy.", ["Forks", "Forking"]],
  ["Freeze", "An ailment that prevents the target from moving or acting. Cold hits can build up Freeze.", ["Frozen"]],
  ["Frenzy Charges", "Temporary charges that some skills and effects can spend. The charges provide no inherent benefit.", ["Frenzy Charge"]],
  ["Endurance Charges", "Temporary charges that some skills and effects can spend. The charges provide no inherent benefit.", ["Endurance Charge"]],
  ["Power Charges", "Temporary charges that some skills and effects can spend. The charges provide no inherent benefit.", ["Power Charge"]],
  ["Ignite", "An ailment that deals fire damage over time. Flammability on the target affects the chance to Ignite.", ["Ignited"]],
  ["Intelligence", "An attribute used for equipment and skill requirements. Each point increases maximum Mana."],
  ["Irradiated", "An Irradiated area has one additional monster level.", ["Irradiation"]],
  ["Life Leech", "Recovers Life over time based on damage dealt by a hit."],
  ["Life Regeneration", "Recovers Life continuously over time."],
  ["Mana Leech", "Recovers Mana over time based on damage dealt by a hit."],
  ["Light Radius", "Affects how far your character illuminates dark areas and reveals nearby terrain and points of interest."],
  ["Lightning Damage", "Lightning Resistance reduces this damage type. Lightning hits can Shock."],
  ["Low Life", "A character or monster is on Low Life at 35% of maximum Life or below."],
  ["Physical Damage", "Armour can reduce physical damage from hits. Bleeding is a source of physical damage over time."],
  ["Poison", "An ailment that deals chaos damage over time and bypasses Energy Shield.", ["Poisoned"]],
  ["Presence", "The area around your character where certain effects apply. Its default radius is four metres."],
  ["Quality", "Improves specific item stats according to the item type, such as defences on armour or recovery on flasks."],
  ["Runic Ward", "Absorbs damage that would otherwise kill you after your Life drops to 1. Runic Ward regenerates over time."],
  ["Rogue Exiles", "Hostile wanderers that can appear in Wraeclast and endgame maps.", ["Rogue Exile"]],
  ["Shock", "An ailment that increases damage the affected target takes. Lightning hits can inflict Shock.", ["Shocked"]],
  ["Spirit", "A resource used to reserve effects such as persistent buffs and permanent minions."],
  ["Strength", "An attribute used for equipment and skill requirements. Each point grants 2 maximum Life."],
  ["Strongboxes", "Locked reward chests that release packs of monsters when you try to open them. Defeat those monsters to claim the contents.", ["Strongbox"]],
  ["Stun Threshold", "A higher Stun Threshold makes a hit less likely to stun you."],
  ["Desecrated Modifiers", "Modifiers added by Desecration stay unrevealed until you reveal them at the Well of Souls.", ["Desecrated Modifier", "Desecration", "Desecrate"]],
  ["Prefix Modifiers", "One category of explicit item modifiers. A Rare item can have up to three prefixes.", ["Prefix Modifier", "Prefixes", "Prefix"]],
  ["Suffix Modifiers", "One category of explicit item modifiers. A Rare item can have up to three suffixes.", ["Suffix Modifier", "Suffixes", "Suffix"]],
  ["Implicit Modifiers", "Modifiers granted by an item’s base type or other properties, separate from its explicit prefixes and suffixes.", ["Implicit Modifier"]],
  ["Pack Size", "Affects how many monsters appear in a pack."],
  // https://poe2db.tw/us/Ritual
  ["Tribute", "Earned by completing Ritual encounters and spent on Favours at Ritual Altars."],
  ["Waystones", "Items used on the Atlas to open endgame maps. The Waystone’s tier determines the level of the map’s monsters.", ["Waystone"]],
  ["Purity of Ice", "An aura that increases Cold Resistance for you and allies in your Presence."],
  ["Attack Speed", "Determines how quickly you perform attacks. Weapon attacks use the weapon’s attack rate as their starting point."],
  // https://poe2db.tw/us/Parry
  ["Parry", "Readies a parry that can block a hit and retaliate, leaving the enemy vulnerable to attack damage."],
  // https://poe2db.tw/us/Guided_Freezing_Shrine
  ["Guided Freezing Shrine", "Fires a spiral of freezing shards around you when enemies are nearby."],
  ["Flasks", [
    "Life and Mana Flasks restore their respective resource. Using a Flask spends charges, and defeating enemies replenishes them.",
    "Normal enemies grant charges equal to half their Power. Magic enemies grant charges equal to their Power. Rare and Unique enemies grant twice their Power in charges.",
    "Activating a Checkpoint or Well refills Flasks completely. A Flask must be equipped in a Flask slot to hold charges.",
  ].join("\n\n"), ["Flask"]],
];

// These descriptions give the base effect of the named currency. The item's own modifier
// still explains how it changes that effect. References: https://poe2db.tw/us/Currency.
const currencies = [
  ["Chaos Orb", "Replaces a random modifier on a Rare item with a new random modifier."],
  ["Divine Orb", "Rolls new values for an item’s existing modifiers."],
  ["Exalted Orb", "Adds a random modifier to a Rare item that has room for one."],
  ["Orb of Alchemy", "Upgrades a Normal item to Rare and gives it four random modifiers."],
  ["Orb of Annulment", "Removes one random modifier from a Magic or Rare item."],
  ["Orb of Chance", "Either upgrades a Normal item to Unique rarity or destroys it."],
  ["Regal Orb", "Upgrades a Magic item to Rare and adds one random modifier."],
  ["Vaal Orb", "Corrupts the item and may change its properties unpredictably."],
];

export const statTerms = Object.fromEntries([...keywords, ...currencies].flatMap(
  ([title, explanation, aliases = []]) => [title, ...aliases].map(
    label => [label.toLowerCase(), { title, explanation }],
  ),
));

// Longer phrases take precedence so, for example, "Armour Break" opens its own definition.
const names = Object.keys(statTerms).sort((a, b) => b.length - a.length).join("|");
export const statToken = new RegExp(
  "(\\b(?:" + names + ")\\b|[+-]?\\(\\d+(?:\\.\\d+)?\\s*[–—-]\\s*\\d+(?:\\.\\d+)?\\)|[+-]?\\d+(?:\\.\\d+)?)",
  "gi",
);
