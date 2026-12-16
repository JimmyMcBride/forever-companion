<script lang="ts">
  import { untrack } from 'svelte'
  import { Bell, Check, Trash2 } from '@lucide/svelte'
  import type { Alerts, Rule } from '../client'

  let { watches, settings, busy, save }: {
    watches: [number, string][]
    settings: Alerts
    busy: boolean
    save: (settings: Alerts) => Promise<void>
  } = $props()

  // Keep drafts separate from status events arriving from the tray.
  const initial = untrack(() => settings)
  let enabled = $state(initial.enabled)
  let quiet = $state(initial.quietStart !== null)
  let start = $state(initial.quietStart ?? 22)
  let end = $state(initial.quietEnd ?? 7)
  let id = $state<number | undefined>(untrack(() => watches[0]?.[0]))
  let editing = $derived(watches.some(([key]) => key === id))
  let rule = $derived(settings.rules.find(item => item.id === id))
  let amounts = $state(untrack(() => coins(rule)))
  let error = $state('')
  const hours = Array.from({ length: 24 }, (_, hour) => hour)

  function coins(item?: Rule) {
    return [item?.low, item?.high].map(price => price
      ? [Math.floor(price / 10000), Math.floor(price / 100) % 100, price % 100]
      : [undefined, undefined, undefined])
  }

  function selectItem(key: number) {
    error = ''
    id = key
    amounts = coins(rule)
  }

  async function submit(remove = false) {
    error = ''
    const rules = $state.snapshot(settings.rules).filter(item => item.id !== id && watches.some(([key]) => key === item.id))
    if (editing && id !== undefined && !remove) {
      const [low, high] = amounts.map(([gold = 0, silver = 0, copper = 0]) =>
        gold * 10000 + silver * 100 + copper || null)
      if (low && high && low >= high) {
        error = 'Set the buy price below the sell price.'
        return
      }
      if (low || high) rules.push({ id, low, high })
    }
    if (quiet && start === end) {
      error = 'Choose different hours for the start and end of quiet time.'
      return
    }
    await save({ enabled, quietStart: quiet ? start : null, quietEnd: quiet ? end : null, rules })
    // A denied permission must leave the switch in its saved state.
    enabled = settings.enabled
    if (remove && !rule) amounts = coins()
  }
</script>

<form class="preferences" onsubmit={(event) => { event.preventDefault(); void submit() }}>
  <div class="row">
    <h2>Desktop price alerts</h2>
    <button type="button" role="switch" aria-label="Desktop price alerts" aria-checked={enabled}
      disabled={busy} onclick={() => enabled = !enabled}>
      {#if enabled}<Check />On{:else}Off{/if}
    </button>
  </div>
  <p>Receive one alert per direction per hour when a price crosses your target. In-game alerts use local prices. Save each item before switching.</p>
  {#if watches.length}
    <label class="control">Watched item
      <select value={id} disabled={busy} onchange={event => selectItem(Number(event.currentTarget.value))}>
        {#if !editing}<option value="">Select a watched item</option>{/if}
        {#each watches as [key, name]}
          <option value={key}>{name}{settings.rules.some(item => item.id === key) ? ' · Alert set' : ''}</option>
        {/each}
      </select>
    </label>
    <div class="coin-grid">
      {#each ['Buy at or below', 'Sell at or above'] as direction, side}
        <fieldset disabled={!editing || busy}>
          <legend>{direction}</legend>
          <div class="coin-fields">
            {#each ['Gold', 'Silver', 'Copper'] as coin, index}
              <label class="control">{coin}
                <input type="number" inputmode="numeric" min="0" step="1" max={index ? 99 : 99999999}
                  placeholder="0" bind:value={amounts[side][index]} />
              </label>
            {/each}
          </div>
        </fieldset>
      {/each}
    </div>
    <p class="note">Enter a price per unit. Leave a threshold blank to turn that direction off.</p>
  {:else}
    <p class="notice">Add a watch in Market Watch, then use /reload or log out of WoW. Check again after the watchlist is saved.</p>
  {/if}
  <div class="row">
    <label class="check"><input type="checkbox" bind:checked={quiet} disabled={busy} />Quiet hours</label>
    {#if quiet}
      <div class="hour-fields">
        <label>From
          <select bind:value={start} disabled={busy}>
            {#each hours as hour}<option value={hour}>{String(hour).padStart(2, '0')}:00</option>{/each}
          </select>
        </label>
        <label>Until
          <select bind:value={end} disabled={busy}>
            {#each hours as hour}<option value={hour}>{String(hour).padStart(2, '0')}:00</option>{/each}
          </select>
        </label>
        <span>Local time</span>
      </div>
    {/if}
  </div>
  {#if error}<p class="notice" role="alert">{error}</p>{/if}
  <div class="row">
    <button class="primary" type="submit" disabled={busy}><Bell />Save alerts</button>
    {#if rule}
      <button type="button" disabled={busy} onclick={() => submit(true)}><Trash2 />Remove alert</button>
    {/if}
  </div>
</form>
