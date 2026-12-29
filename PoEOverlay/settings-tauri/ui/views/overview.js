import { $, esc } from "../dom.js";
export function createOverviewView({ state, activity, savePriceSettings }, desktop, priceStatus) {

  function render() {
    $("#page").innerHTML = `
      <section class="price-strip" aria-label="League and display currency">
        <div class="league-field">
          <label for="overview-league-value">League</label>
          <select id="overview-league-value" name="league" required>${leagueOptions(state.league)}</select>
          <div id="overview-price-status"></div>
        </div>
        <div class="currency-field">
          <label for="overview-currency">Display currency</label>
          <select id="overview-currency" aria-describedby="overview-currency-help">
            ${["divine", "chaos", "exalted"].map(currency => `<option value="${currency}" ${currency === state.currency ? "selected" : ""}>${currency[0].toUpperCase() + currency.slice(1)} Orb</option>`).join("")}
          </select>
          <p id="overview-currency-help">Preferred unit for price labels.</p>
        </div>
      </section>
      ${desktop ? "" : '<p class="overview-preview-note">Browser preview</p>'}`;
    const picker = $("#overview-league-value");
    const currency = $("#overview-currency");
    picker.onchange = async () => {
      if (!picker.value || picker.value === state.league || activity.applyingPriceSettings) return;
      currency.disabled = true;
      priceStatus.markRefreshing();
      try {
        await savePriceSettings({ league: picker.value }, picker);
      } catch {
        picker.value = state.league;
      } finally {
        currency.disabled = false;
        priceStatus.update();
      }
    };
    currency.onchange = async () => {
      if (currency.value === state.currency || activity.applyingPriceSettings) return;
      picker.disabled = true;
      try {
        await savePriceSettings({ currency: currency.value }, currency);
      } catch {
        currency.value = state.currency;
      } finally {
        picker.disabled = false;
        priceStatus.update();
      }
    };
  }

  function leagueOptions(selected) {
    const leagues = new Map(state.leagues);
    for (const league of [state.league, selected]) {
      if (league && !leagues.has(league)) leagues.set(league, league);
    }
    return `<option value="" disabled ${selected ? "" : "selected"}>Choose a league</option>${[...leagues].map(([value, name]) => `<option value="${esc(value)}" ${value === selected ? "selected" : ""}>${esc(name)}</option>`).join("")}`;
  }

  function updateLeagues(leagues) {
    if (!leagues.length) return;
    state.leagues = leagues;
    const picker = $("#overview-league-value");
    if (picker) picker.innerHTML = leagueOptions(picker.value);
  }

  return { render, updateLeagues };
}
