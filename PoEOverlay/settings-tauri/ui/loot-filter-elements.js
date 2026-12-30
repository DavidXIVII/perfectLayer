import { element } from "./dom.js";
import { directive } from "./loot-filter-model.js";

export const dropColors = {
  SetTextColor: "#eee6d9",
  SetBackgroundColor: "#151313",
  SetBorderColor: "#66503a",
};

export function button(text, click) {
  const node = element("button", text, "secondary");
  node.type = "button";
  node.onclick = click;
  return node;
}

export const range = (value, min, max) => /^\d+$/.test(value) && Number(value) >= min && Number(value) <= max;
export const color = value => {
  const channels = value.trim().split(/\s+/);
  return [3, 4].includes(channels.length) && channels.every(channel => range(channel, 0, 255));
};
export function styleDrop(node, values) {
  for (const [key, property] of [["SetTextColor", "color"], ["SetBorderColor", "borderColor"], ["SetBackgroundColor", "backgroundColor"]]) {
    const value = values.get(key);
    const channels = value && color(value) ? value.trim().split(/\s+/) : [];
    node.style[property] = channels.length
      ? "rgba(" + channels.slice(0, 3).join(",") + "," + Number(channels[3] ?? 255) / 255 + ")"
      : dropColors[key];
  }
  node.style.fontSize = Math.min(Math.max(Number(values.get("SetFontSize")) || 28, 18), 45) + "px";
}

export function ruleStyles(rules) {
  const values = new Map();
  for (const rule of rules) for (const line of rule.lines.slice(1)) {
    const field = directive(line);
    if (field) values.set(field.key, field.value);
  }
  return values;
}
