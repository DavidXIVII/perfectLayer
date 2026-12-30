export function mountRitualRewards(panel) {
  panel.setAttribute("aria-labelledby", "identified-title");
  panel.innerHTML = `
    <header class="analyser-heading">
      <h2 id="identified-title"><span class="visually-hidden">Ritual rewards</span></h2>
      <p id="visible-count" role="status"></p>
      <button id="clear-marks" type="button" hidden>Clear highlights</button>
    </header>
    <div class="analyser-results">
      <table aria-label="Ritual reward values">
        <thead class="visually-hidden"><tr><th scope="col">Reward</th><th scope="col" aria-sort="descending">Value</th></tr></thead>
        <tbody id="prices"></tbody>
      </table>
    </div>`;
  return {
    rows: panel.querySelector("tbody"),
    clear: panel.querySelector("#clear-marks"),
    caption: panel.querySelector("#visible-count"),
  };
}

export function addRitualReward(rows, reward, select) {
  const row = rows.insertRow();
  row.dataset.reward = reward.id;
  row.toggleAttribute("data-highlighted", Boolean(reward.highlighted));
  row.toggleAttribute("data-tentative", Boolean(reward.tentative));

  const label = document.createElement("div");
  label.className = "reward-title";
  reward.icon.className = "reward-thumb";
  const name = document.createElement("button");
  name.type = "button";
  name.className = "inspect-reward";
  const rewardName = document.createElement("span");
  rewardName.className = "reward-name";
  rewardName.textContent = reward.name;
  name.append(rewardName);
  if (reward.similarity != null) {
    const confidence = document.createElement("small");
    confidence.textContent = `${reward.similarity}% match`;
    name.append(confidence);
  }
  setRitualRewardMark(row, name, Boolean(reward.marked));
  name.disabled = !select;
  if (select) row.onclick = () => select(row, name);
  label.append(reward.icon, name);
  row.insertCell().append(label);

  const value = row.insertCell();
  value.className = "value";
  const amount = document.createElement("strong");
  amount.textContent = reward.value;
  value.append(amount);
  if (reward.detail) {
    const detail = document.createElement("small");
    detail.className = "unit-price";
    detail.textContent = reward.detail;
    value.append(detail);
  }
  return row;
}

export function setRitualRewardMark(row, name, marked) {
  row.toggleAttribute("data-marked", marked);
  name.setAttribute("aria-pressed", String(marked));
}

export function showRitualMessage(rows, message) {
  const cell = rows.insertRow().insertCell();
  cell.colSpan = 2;
  cell.textContent = message;
}
