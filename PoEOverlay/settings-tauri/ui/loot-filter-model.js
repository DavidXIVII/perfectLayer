const disabled = "# CompanionIO disabled: ";
const header = /^(Show|Hide|Minimal)(?=\s|#|$)/;
const boundary = /^(?:Show|Hide|Minimal|Import)(?=\s|#|$)/;

export function parseFilter(source) {
  const bom = source.startsWith("\ufeff") ? "\ufeff" : "";
  const lines = source.slice(bom.length).match(/[^\r\n]*(?:\r\n|\n|\r)|[^\r\n]+$/g) ?? [];
  const parts = [];
  let section = "";
  let rule;
  let pending = [];
  let imports = false;
  function flush() {
    if (rule) parts.push(rule);
    if (pending.length) parts.push(pending.join(""));
    rule = undefined;
    pending = [];
  }
  for (const line of lines) {
    const enabled = !line.startsWith(disabled);
    const raw = enabled ? line : line.slice(disabled.length);
    const text = raw.trimStart();
    const kind = text.match(header)?.[1];
    if (kind) {
      flush();
      rule = { kind, enabled, section, lines: [raw] };
    } else if (boundary.test(text)) {
      flush();
      imports = true;
      parts.push(line);
    } else if (rule && enabled === rule.enabled && text.trim() && !text.startsWith("#")
        && pending.every(value => enabled !== value.startsWith(disabled))) {
      rule.lines.push(...pending.map(value => enabled ? value : value.slice(disabled.length)), raw);
      pending = [];
    } else {
      pending.push(line);
    }
    const heading = text.match(/^#\s*\[{1,2}\d+\]{1,2}\s+(.+?)\s*$/);
    if (heading) section = heading[1];
  }
  flush();
  return { parts, imports, bom, newline: lines.find(line => /\r|\n/.test(line))?.match(/\r\n|\r|\n/)[0] ?? "\n" };
}

export function serializeFilter({ bom, parts }) {
  return bom + parts.map(part => typeof part === "string" ? part
    : part.lines.map(line => part.enabled ? line : disabled + line).join("")).join("");
}

export function directive(line) {
  const [code, comment = ""] = splitComment(line.trimEnd());
  const match = code.match(/^(\s*)(\w+)(?:\s+(.*?))?\s*$/);
  return match ? { indent: match[1], key: match[2], value: match[3] ?? "", comment } : null;
}

function splitComment(line) {
  let quoted = false;
  for (let index = 0; index < line.length; index++) {
    if (line[index] === '"') quoted = !quoted;
    if (!quoted && line[index] === "#") {
      const code = line.slice(0, index);
      return [code, code.slice(code.trimEnd().length) + line.slice(index)];
    }
  }
  return [line];
}

export function setDirective(rule, key, value, newline, occurrence = 0) {
  const index = rule.lines.findIndex((line, offset) =>
    offset > 0 && directive(line)?.key === key && occurrence-- === 0);
  if (index === -1) {
    if (!value) return;
    if (!/[\r\n]$/.test(rule.lines.at(-1))) rule.lines[rule.lines.length - 1] += newline;
    rule.lines.push("\t" + key + " " + value + newline);
    return;
  }
  const old = rule.lines[index];
  const { indent, comment } = directive(old);
  const ending = old.match(/(?:\r\n|\r|\n)$/)?.[0] ?? "";
  if (value) rule.lines[index] = indent + key + " " + value + comment + ending;
  else if (comment) rule.lines[index] = indent + comment.trimStart() + ending;
  else rule.lines.splice(index, 1);
}

export function moveTarget(model, rule, direction) {
  if (model.imports || rule.kind === "Minimal") return -1;
  const index = model.parts.indexOf(rule);
  let target = index + direction;
  while (typeof model.parts[target] === "string" && !model.parts[target].trim()) target += direction;
  const candidate = model.parts[target];
  return candidate && typeof candidate !== "string" && candidate.kind !== "Minimal"
    && candidate.section === rule.section ? target : -1;
}

export function moveRule(model, rule, direction) {
  const target = moveTarget(model, rule, direction);
  if (target === -1) return;
  const index = model.parts.indexOf(rule);
  for (const block of [rule, model.parts[target]]) {
    if (!/[\r\n]$/.test(block.lines.at(-1))) block.lines[block.lines.length - 1] += model.newline;
  }
  [model.parts[index], model.parts[target]] = [model.parts[target], model.parts[index]];
}

const displayActions = new Set([
  "SetTextColor", "SetBorderColor", "SetBackgroundColor", "SetFontSize",
  "PlayAlertSound", "PlayAlertSoundPositional", "CustomAlertSound", "CustomAlertSoundOptional",
  "PlayEffect", "MinimapIcon", "DisableDropSound", "EnableDropSound",
  "DisableDropSoundIfAlertSound", "EnableDropSoundIfAlertSound",
]);
const rarities = ["Normal", "Magic", "Rare", "Unique"];

export function parseCopiedDrop(text, knownBases = []) {
  if (text.length > 65536 || text.includes("\0")) return undefined;
  const lines = text.split(/\r\n|\n|\r/).map(line => line.trim());
  const rarityIndex = lines.findIndex(line => /^Rarity:\s+\S/.test(line));
  const divider = lines.findIndex((line, index) => index > rarityIndex && /^-{4,}$/.test(line));
  if (rarityIndex < 0 || divider < 0) return undefined;
  const names = lines.slice(rarityIndex + 1, divider).filter(Boolean);
  if (!names.length || names.length > 2) return undefined;
  const rarity = lines[rarityIndex].slice(7).trim();
  const name = names.at(-1);
  let base = name;
  if (names.length === 1 && rarity === "Magic") {
    const words = " " + name.toLowerCase() + " ";
    const matches = knownBases.filter(candidate => words.includes(" " + candidate.toLowerCase() + " "));
    matches.sort((left, right) => right.length - left.length);
    if (matches.length && (matches.length === 1 || matches[0].length > matches[1].length)) base = matches[0];
    else base = "";
  } else if (names.length === 1 && rarity === "Normal") {
    base = name.replace(/^Superior /, "");
  }
  const item = {
    BaseType: base,
    Class: lines.slice(0, rarityIndex).find(line => line.startsWith("Item Class:"))?.slice(11).trim() ?? "",
    Rarity: rarities.includes(rarity) ? rarity : rarity === "Currency" ? "Normal" : "",
    Corrupted: lines.includes("Corrupted") ? "True" : "False",
    Mirrored: lines.includes("Mirrored") ? "True" : "False",
  };
  for (const [key, label] of [["ItemLevel", "Item Level"], ["StackSize", "Stack Size"], ["Quality", "Quality"]]) {
    const line = lines.find(line => line.startsWith(label + ":"));
    const count = line?.slice(label.length + 1).trim().match(/^\+?(\d{1,3}(?:,\d{3})+|\d+)(?=$|[%/\s])/);
    if (count) {
      const number = Number(count[1].replaceAll(",", ""));
      if (Number.isSafeInteger(number)) item[key] = number;
    }
  }
  item.Quality ??= 0;
  if (rarity === "Currency" && !lines.some(line => line.startsWith("Stack Size:"))) item.StackSize = 1;
  return item;
}

export function addItemOverride(model, { base, kind, rarity = "", min = "", max = "" }) {
  const validLevel = value => value === "" || (/^\d+$/.test(value) && Number(value) >= 1 && Number(value) <= 100);
  if (model.imports || !base || /["#\u0000-\u001f]/.test(base) || !["Show", "Hide"].includes(kind) ||
      (rarity && !rarities.includes(rarity)) || !validLevel(min) || !validLevel(max) ||
      (min !== "" && max !== "" && Number(min) > Number(max))) return undefined;
  const nl = model.newline;
  const first = model.parts.findIndex(part => typeof part !== "string");
  const lines = [kind + " # $type->companionio-item" + nl, '\tBaseType == "' + base + '"' + nl];
  if (rarity) lines.push("\tRarity " + rarity + nl);
  if (min !== "") lines.push("\tAreaLevel >= " + Number(min) + nl);
  if (max !== "") lines.push("\tAreaLevel <= " + Number(max) + nl);
  const rule = { kind, enabled: true, section: "Item overrides", lines };
  const index = first === -1 ? model.parts.length : first;
  if (index > 0 && typeof model.parts[index - 1] === "string" && !/[\r\n]$/.test(model.parts[index - 1])) {
    model.parts[index - 1] += nl;
  }
  model.parts.splice(index, 0, rule, nl);
  return rule;
}

const comparisons = {
  "==": (left, right) => left === right,
  "=": (left, right) => left === right,
  "!=": (left, right) => left !== right,
  "!": (left, right) => left !== right,
  ">": (left, right) => left > right,
  ">=": (left, right) => left >= right,
  "<": (left, right) => left < right,
  "<=": (left, right) => left <= right,
};

function matchesCondition({ key, value }, item) {
  const actual = key === "TwiceCorrupted" && item.Corrupted === "False" ? "False" : item[key];
  if (actual === undefined || actual === "") return undefined;
  const [, operator, expected] = value.match(/^(==|!=|>=|<=|=|!|>|<)?\s*(.*)$/);
  if (key === "BaseType" || key === "Class") {
    if (operator && operator !== "==" && operator !== "=") return undefined;
    if (!/^(?:"[^"]+"|[^"\s]+)(?:\s+(?:"[^"]+"|[^"\s]+))*$/.test(expected)) return undefined;
    const name = actual.toLowerCase();
    return [...expected.matchAll(/"([^"]+)"|([^\s"]+)/g)].some(([, quoted, word]) => {
      const term = (quoted ?? word).toLowerCase();
      return operator === "==" ? name === term : name.includes(term);
    });
  }
  if (key === "Rarity") {
    const targets = expected.split(/\s+/).map(rarity => rarities.indexOf(rarity));
    const rank = rarities.indexOf(actual);
    if (rank === -1 || targets.includes(-1)) return undefined;
    if (targets.length > 1) {
      return !operator || operator === "==" || operator === "=" ? targets.includes(rank) : undefined;
    }
    return comparisons[operator ?? "="](rank, targets[0]);
  }
  if (["Corrupted", "TwiceCorrupted", "Mirrored"].includes(key) && /^(True|False)$/.test(expected) && !operator) return actual === expected;
  if (typeof actual === "number" && /^\d+$/.test(expected)) {
    return comparisons[operator ?? "="](actual, Number(expected));
  }
  return undefined;
}

export function traceDrop(model, item) {
  const steps = [];
  let position = 0;
  for (const rule of model.parts) {
    if (typeof rule === "string") {
      if (/^\s*Import(?=\s|$)/m.test(rule)) return { steps, reason: "Imported filter contents are needed here." };
      continue;
    }
    position++;
    if (!rule.enabled) continue;
    const fields = rule.lines.slice(1).map(directive).filter(Boolean);
    const conditions = fields.filter(field => field.key !== "Continue" && !displayActions.has(field.key));
    const results = conditions.map(field => matchesCondition(field, item));
    if (results.includes(false)) continue;
    const unknown = conditions.filter((_, index) => results[index] === undefined);
    if (unknown.length) return { steps, position, unknown, unresolvedRule: rule };
    const continues = fields.some(field => field.key === "Continue");
    steps.push({ rule, position, continues });
    if (!continues) return { steps, visibility: rule.kind };
  }
  return { steps };
}
