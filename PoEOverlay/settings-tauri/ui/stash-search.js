import { waystonePropertyClauses } from "./waystone-properties.js";

export const STASH_SEARCH_LIMIT = 250;

export function waystoneQuery(wanted, avoided, match, properties = {}) {
  const { tier, required } = waystonePropertyClauses(properties);
  if (tier) required.unshift(`tier ${tier}\\)`);
  return stashSearch(required, wanted, avoided, match);
}

export function stashSearch(required, wanted, avoided, match) {
  const clauses = required.map(pattern => /^!?[a-z0-9]+$/i.test(pattern) ? pattern : `"${pattern}"`);
  if (wanted.length) {
    if (match === "any") clauses.push(`"${wanted.join("|")}"`);
    else clauses.push(...wanted.map(pattern => `"${pattern}"`));
  }
  if (avoided.length) clauses.push(`"!${avoided.join("|")}"`);
  return clauses.join(" ");
}

function literal(text) {
  return text.toLowerCase().replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

export function itemClassClause(itemClass) {
  return `^item class: ${literal(itemClass)}$`;
}

export function craftClauses(itemClass, base, rarity, classBases = []) {
  const escapedBase = literal(base);
  const required = [itemClassClause(itemClass), `^rarity: ${rarity}$`];
  if (rarity === "rare") return [...required, `^${escapedBase}$`];

  const boundary = `(^| )${escapedBase}( |$)`;
  const basePattern = new RegExp(boundary, "i");
  const longerBases = classBases.filter(other =>
    other.length > base.length && basePattern.test(other));
  required.push(boundary);
  if (longerBases.length) {
    required.push(`!(^| )(${longerBases.map(literal).join("|")})( |$)`);
  }
  return required;
}
