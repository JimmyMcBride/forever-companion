<script lang="ts">
  import { RefreshCw, Search } from '@lucide/svelte'
  import { client, type DashboardData, type MarketRow } from '../client'
  let { now, observed }: { now:number; observed:number|null } = $props()
  let data = $state.raw<DashboardData>()
  let loading = $state(false)
  let error = $state('')
  let group = $state(0)
  let query = $state('')
  let range = $state(24)
  let page = $state(0)
  let list = $state<HTMLDivElement>()
  function changePage(next:number) {
    page = next
    if (list) list.scrollTop = 0
  }
  let serial = 0

  async function load() {
    const ticket = ++serial
    loading = true
    error = ''
    try {
      const result = await client.openDashboard()
      if (ticket !== serial) return
      const selected = data?.groups[group]?.name
      const all = data && group === data.groups.length
      data = result
      group = all || !result.groups[0]?.items.length ? result.groups.length :
        Math.max(0, result.groups.findIndex(g => g.name === selected))
      page = 0
    } catch (e) {
      if (ticket === serial) error = e instanceof Error ? e.message : String(e)
    } finally {
      if (ticket === serial) loading = false
    }
  }
  $effect(() => {
    // Re-read saved groups on entry and when the worker exports a new snapshot.
    void observed
    void load()
  })

  let market = $derived.by(() => Object.entries(data?.items ?? {}).map(([id, row]):[number,string] =>
    [Number(id), typeof row.name === 'string' && row.name || 'Item ' + id]).sort((a,b) => a[1].localeCompare(b[1])))
  let groups = $derived([...(data?.groups ?? []), {name:'All market items', items:market}])
  let matches = $derived(groups[group].items.filter(([id,name]) =>
    name.toLowerCase().includes(query.trim().toLowerCase()) || String(id).includes(query.trim())))
  const money = (amount?:number) => {
    if (!amount || amount <= 0) return '—'
    const n = Math.round(amount)
    return Math.floor(n/10000)+'g '+Math.floor(n/100)%100+'s '+n%100+'c'
  }

  function chart(model:DashboardData, id:number, item:MarketRow, hours:number) {
    const daily = hours > 168, step = daily ? 86400 : 3600
    const size = hours * 3600 / step, first = Math.floor(model.time / step) - size + 1
    const points = new Array<number>(size).fill(0)
    function add(time:number, price:number) {
      const i = Math.floor(time / step) - first
      if (i >= 0 && i < size && price > 0 && time <= model.time) points[i] = price
    }
    for (const [t,p] of model.history[id]?.[daily ? 'daily' : 'hourly'] ?? []) add(t,p)
    const series = Array.isArray(item.series) ? item.series : []
    series.forEach((p,i) => add(model.time - (series.length-1-i)*3600,p))
    if (item.ask) add(model.time,item.ask)
    const prices = points.filter(Boolean)
    const min = Math.min(...prices), max = Math.max(...prices)
    return points.map((p,i) => p ? {
      x:2+i*116/(size-1), y:min === max ? 14 : 25-22*(p-min)/(max-min),
      title:new Date((first+i)*step*1000).toISOString().slice(0,daily?10:13)+' UTC · '+money(p)
    } : null)
  }
</script>

<div class="row">
  {#if data}
    {@const age = Math.max(0,Math.floor((now-data.time)/60))}
    <span class:attention={now-data.time > 7200} title={new Date(data.time*1000).toLocaleString()}>
      {now-data.time > 7200 ? 'Stale snapshot' : 'Snapshot'} · {age} min ago
    </span>
  {:else}<span>{loading ? 'Loading saved prices…' : 'Prices unavailable'}</span>{/if}
  <button disabled={loading} onclick={load} title="Read the latest local prices and saved watchlists"><RefreshCw class={loading?'spin':''}/>Refresh dashboard</button>
</div>
{#if error}<p role="alert" class="notice">{error}</p>{/if}
{#if data}
  {#if data.warning}<p class="notice">{data.warning}</p>{/if}
  <div class="filters">
    <select aria-label="Watch group" bind:value={group} onchange={() => changePage(0)}>
      {#each groups as g,i}<option value={i}>{g.name} ({g.items.length})</option>{/each}
    </select>
    <label><Search/><input type="search" aria-label="Search items" placeholder="Search name or item ID" bind:value={query} oninput={() => changePage(0)}/></label>
    <select aria-label="Chart range" bind:value={range}>
      {#each [24,168,720,2160] as h}<option value={h}>{h === 24 ? '24 hours' : h/24+' days'}</option>{/each}
    </select>
  </div>
  <div class="prices" bind:this={list}>
    <table>
      <thead><tr><th>Item</th><th>Lowest ask</th><th>24h</th><th>7d</th><th>Listed</th><th>Est. sales <small>24h</small></th><th>Price history</th></tr></thead>
      <tbody>
        {#each matches.slice(page*50,page*50+50) as [id,name]}
          {@const item = data.items[id] ?? {}}
          {@const points = chart(data,id,item,range)}
          <tr>
            <td title={'Item '+id}>{name}</td><td>{money(item.ask)}</td>
            {#each [item.change24,item.change7] as n}
              <td class:up={n && n>0} class:down={n && n<0}>{typeof n === 'number' ? (n>0?'+':'')+n.toFixed(1)+'%' : '—'}</td>
            {/each}
            <td>{item.listed ?? '—'}</td><td>{item.vol24 ?? '—'}</td>
            <td>
              {#if points.some(Boolean)}
                <svg viewBox="0 0 120 28" role="img" aria-label={name+' price history'}>
                  {#each points as point,i}
                    {@const prev = points[i-1]}
                    {#if point}
                      {#if prev}<line x1={prev.x} y1={prev.y} x2={point.x} y2={point.y}/>{/if}
                      <circle cx={point.x} cy={point.y} r="1.65"><title>{point.title}</title></circle>
                    {/if}
                  {/each}
                </svg>
              {:else}—{/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if !matches.length}<p class="p-4">No items in this view.</p>{/if}
  </div>
  <div class="row">
    <span>{matches.length} items · Page {page+1} of {Math.max(1,Math.ceil(matches.length/50))}</span>
    <div class="flex gap-2">
      <button disabled={!page} onclick={() => changePage(page-1)}>Previous</button>
      <button disabled={(page+1)*50>=matches.length} onclick={() => changePage(page+1)}>Next</button>
    </div>
  </div>
  <p>Save watchlist edits with /reload or logout, then refresh here. Gaps indicate missing data. Prices and sales estimates from Auction House TK.</p>
{/if}

<style>
  .filters { display:flex; gap:.65rem; flex-wrap:wrap }
  .filters select { width:auto; max-width:40%; font-size:.9rem }
  .filters select:first-child { flex:1 1 10rem }
  .filters select:last-child { min-width:7.3rem }
  @media (max-width:39rem) {
    .filters select:first-child { max-width:none }
    .filters label { order:3; flex-basis:100% }
  }
  select,label { display:flex; align-items:center; gap:.55rem; border:1px solid #435760; border-radius:.5rem; padding:.65rem; background:#15232b; min-width:0; max-width:100% }
  label { flex:2 1 13rem; color:var(--muted) }
  input { min-width:0; flex:1; color:white }
  @media (max-height:39rem) {
    .filters select,.filters label { padding:.35rem .55rem; min-height:2rem }
    .filters { gap:.4rem }
  }
  .prices { overflow:auto; border:1px solid var(--border); border-radius:.7rem; flex:1 1 0; min-height:0; overscroll-behavior:contain }
  table { width:100%; font-size:.84rem; font-variant-numeric:tabular-nums; text-align:right }
  th,td { padding:.62rem; white-space:nowrap; border-bottom:1px solid #ffffff0e }
  th { background:#20323c; color:var(--muted); position:sticky; top:0; font-weight:550 }
  td:first-child,th:first-child { text-align:left; white-space:normal; min-width:8rem }
  td:nth-child(2) {color:var(--gold)}
  tr:hover { background:#1b2c35 }
  .up,td svg { color:var(--green) }
  .down { color:#ffad97 }
  td svg { width:7.5rem; height:1.75rem; margin-left:auto; fill:currentColor; stroke:currentColor; stroke-width:1.3 }
  span { font-size:.9rem; color:var(--muted) }
</style>
