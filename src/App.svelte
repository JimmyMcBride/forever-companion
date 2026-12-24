<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { listen } from '@tauri-apps/api/event'
  import Dashboard from './components/Dashboard.svelte'
  import AlertSettings from './components/AlertSettings.svelte'
  import { version } from '../package.json'
  import {
    AlertTriangle, ArrowLeft, ArrowRight, Check, CheckCircle2, Clock3,
    FolderOpen, Globe2, History, LayoutDashboard, LoaderCircle, PackageOpen,
    ExternalLink, Pause, Play, Power, RefreshCw, Settings, ShieldCheck, Timer, WifiOff
  } from '@lucide/svelte'
  import { client, type Candidate, type State } from './client'
  import icon from './icon.svg'

  type Page = 'setup' | 'status' | 'settings' | 'dashboard'
  let page = $state<Page>('setup')
  let data = $state<State>()
  let selected = $state('')
  let keepUpdated = $state(false)
  const sections = ['General', 'Background', 'Alerts', 'Updates'] as const
  let section = $state<typeof sections[number]>('General')
  let updateMessage = $state('')
  let available = $state<string|null>(null)
  let dismissed = $state('')
  let checking = $state(false)
  let installError = $state('')
  let supported = $derived(data?.channel === 'AppImage' || data?.channel === 'Windows')
  let busy = $state('')
  let failure = $state('')
  let feedback = $state('')
  let now = $state(Date.now() / 1000)
  let heading: HTMLHeadingElement
  let target = $derived(data?.target)
  let usable = $derived(target?.valid && data?.enabled && !data?.unsupported)
  let outdated = $derived(data?.observed != null && now - data.observed > 7200)
  let options = $derived(data?.candidates ?? [])
  let chosen = $derived(options.find(item => item.path === selected && item.valid))
  let health = $derived(!target?.valid ? 'Check installation' : !data?.enabled ? 'Integration off'
    : data.paused ? 'Paused' : data.unsupported ? 'Unsupported market' : data.offline ? 'Offline'
    : data.error ? 'Sync issue' : outdated ? 'Stale data'
    : data.observed ? 'Up to date' : 'Ready to sync')
  let warning = $derived(!target?.valid ? target?.problem : !data?.enabled ? 'Enable Market Watch in Settings to sync prices.'
    : data.paused ? 'Resume sync to check prices and send alerts.'
    : data.unsupported ? 'Hourly data is available for US Normal Alliance only. In-game scanning still works in other markets.'
    : data.offline ? 'Check your connection and try again when the next download is available.'
    : data.error || (outdated ? 'This snapshot is over two hours old. Check for newer prices before trading.' : ''))

  function supportSummary(state: State) {
    const addon = state.target?.valid ? state.target.version : 'unavailable'
    const background = state.background ? (state.paused ? 'paused' : 'on') : 'off'
    const status = state.offline ? 'Offline' : state.unsupported ? 'Unsupported market'
      : state.error ? 'Sync error' : state.observed ? 'Snapshot loaded' : 'No snapshot'
    return [`Companion ${version}`, state.channel, `Market Watch ${addon}`,
      state.enabled ? 'Sync enabled' : 'Sync disabled', `Background ${background}`, status].join(' · ')
  }

  function localTime(seconds: number | null) {
    if (!seconds) return 'Never'
    const stamp = new Date(seconds * 1000)
    const today = stamp.toDateString() === new Date(now * 1000).toDateString()
    return stamp.toLocaleString(undefined, {
      month: today ? undefined : 'short', day: today ? undefined : 'numeric', hour: 'numeric', minute: '2-digit',
    })
  }

  function age(seconds: number | null) {
    if (!seconds) return 'No data'
    const minutes = Math.floor((now - seconds) / 60)
    if (minutes < 1) return 'Just now'
    if (minutes < 60) return minutes + ' min'
    if (minutes < 1440) return Math.floor(minutes / 60) + ' h ' + minutes % 60 + ' min'
    return Math.floor(minutes / 1440) + ' d ' + Math.floor(minutes % 1440 / 60) + ' h'
  }

  function navigate(next: Page) {
    page = next
    if (next === 'settings') section = 'General'
    failure = feedback = ''
    if (next === 'setup') selected = options.length === 1 && options[0].valid ? options[0].path : ''
    void tick().then(() => {
      heading?.focus({ preventScroll: true })
      window.scrollTo(0, 0)
    })
  }

  async function run(label: string, action: () => Promise<void>) {
    if (busy) return
    busy = label
    failure = feedback = ''
    try {
      await action()
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error)
    } finally {
      now = Date.now() / 1000
      busy = ''
    }
  }

  function refresh(initial = false) {
    return run('Checking', async () => {
      data = await client.status()
      navigate(initial ? data.target ? 'status' : 'setup' : page)
      if (!initial) feedback = page === 'setup' ? 'Search complete.' : 'Status updated.'
    })
  }

  function browse() {
    return run('Browsing', async () => {
      const candidate = await client.browse()
      if (!candidate || !data) return
      data.candidates = [candidate, ...options.filter(item => item.path !== candidate.path)]
      selected = candidate.valid ? candidate.path : ''
      if (!candidate.valid) failure = 'Choose another folder or fix the issue shown above.'
    })
  }

  function confirmTarget() {
    if (!chosen) return
    const path = chosen.path
    return run('Confirming', async () => {
      const startBackground = !target && keepUpdated
      data = await client.confirm(path)
      navigate('status')
      if (startBackground) data = await client.background(true)
    })
  }

  function sync() {
    return run('Syncing', async () => {
      const previous = data?.lastSuccess
      data = await client.sync()
      if (!data.error && !data.offline && !data.unsupported && data.observed) {
        feedback = previous === data.lastSuccess
          ? 'Checked the existing export. No new download was needed.'
          : 'Start WoW or use /reload in game to load the latest files.'
      }
    })
  }

  function pause() {
    return run('Saving', async () => { data = await client.pause(!data?.paused) })
  }

  function setSection(next: typeof section) {
    section = next
    feedback = failure = ''
  }

  async function trayUpdate(settings: boolean) {
    if (busy || (page === 'setup' && !settings)) return
    try {
      const latest = await client.status()
      if (busy || (page === 'setup' && !settings)) return
      data = latest
      if (settings && latest.target) navigate('settings')
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error)
    }
  }

  function install(automatic = false) {
    const release = available
    if (!release) return
    dismissed = ''
    installError = ''
    return run('Installing', async () => {
      try {
        await client.installUpdate(release, automatic)
      } catch (error) {
        installError = String(error)
      }
    })
  }

  async function checkUpdates(manual = false) {
    if (!supported || !target || checking || busy === 'Installing') return
    checking = true
    if (manual) updateMessage = 'Checking GitHub Releases…'
    try {
      available = await client.checkUpdates()
      updateMessage = available ? '' : 'Companion is up to date.'
      if (manual) dismissed = ''
      if (available && data?.autoUpdate && !busy) await install(true)
    } catch (error) {
      updateMessage = String(error)
    } finally {
      checking = false
    }
  }

  async function toggleUpdates() {
    const enable = !data?.autoUpdate
    await run('Saving', async () => { data = await client.autoUpdate(enable) })
    if (enable && data?.autoUpdate && available) await install(true)
  }

  onMount(() => {
    void refresh(true).then(() => checkUpdates())
    const timer = setInterval(() => { now = Date.now() / 1000 }, 15000)
    const listeners = Promise.all([
      listen('check-app-update', () => { void checkUpdates() }),
      listen('companion-refresh', () => trayUpdate(false)),
      listen('companion-dashboard', () => { if (data?.target) navigate('dashboard') }),
      listen('companion-settings', () => trayUpdate(true)),
    ]).catch(() => {
      failure = 'Could not connect to tray controls. Use Check again in Settings to refresh.'
      return []
    })
    return () => {
      clearInterval(timer)
      void listeners.then(unlisten => unlisten.forEach(stop => stop()))
    }
  })
</script>

<header class="flex items-center justify-between gap-3">
  <div class="brand flex items-center gap-3"><img src={icon} alt="" />Forever Companion</div>
  <nav class="flex items-center gap-2" aria-label="Application">
    {#if page === 'status'}
      <button class="plain" disabled={!!busy} onclick={() => navigate('settings')} aria-label="Settings" title="Settings"><Settings /><span>Settings</span></button>
    {:else if page === 'settings' || page === 'dashboard'}
      <button class="plain" disabled={!!busy} onclick={() => navigate('status')} aria-label="Back" title="Back"><ArrowLeft /><span>Back</span></button>
    {/if}
    <button class="plain" disabled={!!busy} onclick={() => run('Quitting', client.quit)} aria-label="Quit" title="Quit"><Power /><span>Quit</span></button>
  </nav>
</header>

<main>
  <div class="hero" class:compact={page === 'settings' || page === 'dashboard'}>
    <div class="wrap">
      <div class="eyebrow">Forever Market Watch</div>
      <h1 tabindex="-1" bind:this={heading}>{page === 'setup' ? 'Connect your game' : page === 'settings' ? 'Settings' : page === 'dashboard' ? 'Market dashboard' : 'Market overview'}</h1>
      <div class="market flex items-center gap-2"><Globe2 />{page === 'setup' ? 'Hourly prices for US Normal Alliance' : data?.market}</div>
    </div>
  </div>

  <section class="wrap content" class:wide={page === 'dashboard'} aria-label={page === 'setup' ? 'Installation' : page === 'settings' ? 'Preferences' : page === 'dashboard' ? 'Dashboard' : 'Sync health'}>
    {#if available && available !== dismissed && page !== 'dashboard'}
      <aside class="update-banner" aria-label="App update">
        <h2>Forever Companion {available} is available</h2>
        {#if busy === 'Installing'}
          <p role="status">Downloading and verifying the update. Companion will restart…</p>
        {:else}
          <p>Companion will restart after installation. WoW stays open.</p>
          {#if installError}<p role="alert" class="attention">{installError}</p>{/if}
          <div class="flex flex-wrap gap-2">
            <button class="primary" disabled={!!busy} onclick={() => install()}>Update now</button>
            {#if !data?.autoUpdate}
              <button disabled={!!busy} onclick={toggleUpdates}>Update and enable auto-updates</button>
            {/if}
            <button class="plain" disabled={!!busy} onclick={() => dismissed = available ?? ''}>Later</button>
          </div>
        {/if}
      </aside>
    {/if}
    {#if !data}
      {#if busy}
        <p role="status" class="flex items-center gap-2"><LoaderCircle class="spin" />Looking for World of Warcraft…</p>
      {:else}
        <h2>Couldn’t load Companion</h2>
        <button onclick={() => refresh(true)}><RefreshCw />Check again</button>
      {/if}
    {:else if page === 'setup'}
      <div class="row">
        <h2>Choose an installation</h2>
        <button class="plain" disabled={!!busy} onclick={() => refresh()}><RefreshCw class={busy === 'Checking' ? 'spin' : ''} />Rescan</button>
      </div>
      {#if options.length > 0}
        <fieldset class="grid gap-3" disabled={!!busy}>
          <legend class="sr-only">World of Warcraft installations</legend>
          {#each options as item (item.path)}
            <label class="candidate" class:chosen={chosen === item} class:invalid={!item.valid}>
              <input type="radio" name="installation" bind:group={selected} value={item.path} disabled={!item.valid}/>
              <span class="grid gap-1 min-w-0">
                <strong>World of Warcraft Forever</strong>
                <span class="path">{item.path}</span>
                {#if item.problem}
                  <span class="problem"><AlertTriangle />{item.problem}</span>
                {:else}
                  <span class="good"><CheckCircle2 />Market Watch {item.version ? 'v' + item.version : 'detected'}</span>
                {/if}
              </span>
            </label>
          {/each}
        </fieldset>
      {:else}
        <div class="empty">
          <FolderOpen />
          <div><strong>No Forever installations found</strong>
          <p>Browse to your <code>_forever_</code> folder, including inside a Wine prefix. Check that Forever Market Watch is installed.</p></div>
        </div>
      {/if}
      {#if !target && chosen}
        <fieldset class="modes" disabled={!!busy}>
          <legend class="sr-only">Update mode</legend>
          <label>
            <input type="radio" name="mode" bind:group={keepUpdated} value={false} />
            <span><strong>Sync once</strong>Choose Sync now when ready.</span>
          </label>
          <label>
            <input type="radio" name="mode" bind:group={keepUpdated} value={true} />
            <span><strong>Keep updated</strong>Check hourly in the background.</span>
          </label>
        </fieldset>
      {/if}
      <div class="note"><ShieldCheck />{keepUpdated && !target ? 'Starts after confirmation. Start at sign-in stays off.' : 'Your in-game settings and watchlists stay untouched.'}</div>
      <div class="row actions">
        <button disabled={!!busy} onclick={browse}><FolderOpen />Browse</button>
        <div class="flex flex-wrap gap-2">
          {#if target}<button class="plain" disabled={!!busy} onclick={() => navigate('settings')}>Cancel</button>{/if}
          <button class="primary" disabled={!chosen || !!busy} onclick={confirmTarget}>{busy === 'Confirming' ? 'Confirming…' : 'Confirm installation'}<ArrowRight /></button>
        </div>
      </div>
    {:else if page === 'dashboard'}
      <Dashboard {now} observed={data.observed} />
    {:else if target && page === 'status'}
      <div class="row">
        <h2>Sync status</h2>
        <div class="health" class:attention={!!warning} role="status">
          {#if busy === 'Syncing'}<LoaderCircle class="spin" />Syncing…
          {:else}{#if data.offline}<WifiOff />{:else if warning}<AlertTriangle />{:else}<CheckCircle2 />{/if}{health}{/if}
        </div>
      </div>
      <dl class="metrics">
        <div><dt><History />Last success</dt><dd>{localTime(data.lastSuccess)}</dd></div>
        <div><dt><Clock3 />Data age</dt><dd>{age(data.observed)}</dd></div>
        <div><dt><Timer />Next check</dt><dd>{!usable || data.paused ? 'Paused' : data.nextCheck && data.nextCheck > now ? localTime(data.nextCheck) : 'Available now'}</dd></div>
        <div><dt><PackageOpen />Items</dt><dd>{data.count?.toLocaleString() ?? '—'}</dd></div>
      </dl>
      {#if warning}<p class="notice">{warning}</p>{/if}
      {#if data.warning}<p class="notice">{data.warning}</p>{/if}
      {@render location(target)}
      {#if data.legacy}
        <p class="note"><Clock3 />Your existing watcher manages hourly downloads. Sync now checks its local files.</p>
      {:else if usable && data.background && !data.paused}
        <p class="note"><Clock3 />Hourly checks are on. {data.tray ? 'Close to the tray or menu bar. Quit stops the worker.' : 'Minimize to keep checking. Quit stops the worker.'}</p>
      {:else if usable && !data.paused}
        <p class="note"><Clock3 />Manual sync. The next check is the earliest time you can download hourly prices again.</p>
      {/if}
      <div class="row actions">
        <button disabled={!data.dashboard || !!busy} onclick={() => navigate('dashboard')}><LayoutDashboard />Open dashboard</button>
        {#if !target.valid}
          <button class="primary" disabled={!!busy} onclick={() => navigate('setup')}>Change folder<ArrowRight /></button>
        {:else if !data.enabled}
          <button class="primary" disabled={!!busy} onclick={() => navigate('settings')}>Manage integration<ArrowRight /></button>
        {:else}
          <div class="flex gap-2 flex-wrap">
            {#if data.background || data.paused}
              <button disabled={!!busy} onclick={pause}>{#if data.paused}<Play />Resume{:else}<Pause />Pause{/if}</button>
            {/if}
            <button class="primary" disabled={!usable || !!busy || data.paused} onclick={sync}><RefreshCw class={busy === 'Syncing' ? 'spin' : ''} />Sync now</button>
          </div>
        {/if}
      </div>
    {:else if target}
      <nav class="sections" aria-label="Settings sections">
        {#each sections as name}
          <button aria-current={section === name ? 'page' : undefined} disabled={!!busy}
            onclick={() => setSection(name)}>{name}</button>
        {/each}
      </nav>
      {#if section === 'General'}
        <div class="row">
          <h2>Market Watch integration</h2>
          <button role="switch" aria-checked={data.enabled} aria-label="Market Watch integration" disabled={!!busy}
            onclick={() => run('Saving', async () => { data = await client.setEnabled(!data?.enabled) })}>
            {#if data.enabled}<Check />On{:else}Off{/if}
          </button>
        </div>
        <p>Turning this off pauses Companion for this game. Local auction scans and separate desktop tools keep working.</p>
        {@render location(target)}
        <div class="row">
          <button disabled={!!busy} onclick={() => navigate('setup')}><FolderOpen />Change folder</button>
          <button class="plain" disabled={!!busy} onclick={() => refresh()}><RefreshCw class={busy === 'Checking' ? 'spin' : ''} />Check again</button>
        </div>
        <div class="row">
          <h2>Market-wide history</h2>
          <button role="switch" aria-label="Market-wide history" aria-checked={data.marketHistory}
            disabled={!!busy || !usable}
            onclick={() => run('Saving', async () => { data = await client.marketHistory(!data?.marketHistory) })}>
            {#if data.marketHistory}<Check />On{:else}Off{/if}
          </button>
        </div>
        <p>Save all item prices on this computer for 7 days hourly and 90 days daily. Uses extra disk space and game memory. Turning off deletes this archive and keeps watchlist history.</p>
        {#if data.marketHistory}<p>Sync regularly and reload WoW to see charts in Market Watch.</p>{/if}
        <div class="diagnostics">
          <h2>Diagnostics</h2>
          <p>{target.valid ? 'Game folder verified.' : target.problem} {data.legacy ? 'Existing watcher detected.' : 'No existing watcher detected.'}</p>
          <p>{data.market} · {data.observed ? 'Snapshot ' + new Date(data.observed * 1000).toLocaleString() : 'No snapshot loaded'}</p>
          <p>Last provider download · {data.lastDownload ? new Date(data.lastDownload * 1000).toLocaleString() : 'None recorded'}</p>
          {#if data.error || warning}<p class="attention">{data.error || warning}</p>{/if}
          {#if data.warning}<p class="attention">{data.warning}</p>{/if}
        </div>
      {:else if section === 'Background'}
        <div class="row">
          <h2>Keep updated</h2>
          <button role="switch" aria-label="Keep updated" aria-checked={data.background}
            disabled={!!busy || (!data.background && !usable)}
            onclick={() => run('Saving', async () => { data = await client.background(!data?.background) })}>
            {#if data.background}<Check />On{:else}Off{/if}
          </button>
        </div>
        <p>Check prices every hour while Companion is running. Quit always stops the worker.
          {data.tray ? 'In background mode, closing the window leaves the app in your tray or menu bar.' : 'No tray available. Minimize the window to keep the worker running.'}
        </p>
        {#if data.background}
          <div class="row">
            <p>{data.paused ? 'Checks and alerts paused.' : data.legacy ? 'Waiting for the existing watcher.' : 'Hourly checks enabled.'}</p>
            <button disabled={!!busy} onclick={pause}>{#if data.paused}<Play />Resume{:else}<Pause />Pause{/if}</button>
          </div>
        {/if}
        <div class="row diagnostics">
          <h2>Start at sign-in</h2>
          <button role="switch" aria-label="Start at sign-in" aria-checked={data.startup}
            disabled={!!busy || (!data.background && !data.startup)}
            onclick={() => run('Saving', async () => { data = await client.startup(!data?.startup) })}>
            {#if data.startup}<Check />On{:else}Off{/if}
          </button>
        </div>
        <p>Requires Keep updated. Turn this off before removing the app.</p>
        {#if data.legacy}
          <p class="notice">Your existing watcher still handles downloads. To switch, stop that watcher and disable its automatic startup, then choose Check again in General. Companion leaves the original setup intact.</p>
        {/if}
      {:else if section === 'Alerts'}
        {#if !usable}
          <p class="notice">{warning || 'Check your installation and enable Market Watch to manage alerts.'}</p>
        {:else}
          <div class="row">
            <h2>Reload reminders</h2>
            <button role="switch" aria-label="Reload reminders" aria-checked={data.reloadNotice}
              disabled={!!busy} onclick={() => run('Saving', async () => {
                data = await client.reloadNotice(!data?.reloadNotice)
                feedback = data.reloadNotice ? 'Reload reminders enabled.' : 'Reload reminders off.'
              })}>
              {#if data.reloadNotice}<Check />On{:else}Off{/if}
            </button>
          </div>
          <p>Get a desktop notification when newer prices are ready to load in WoW. Quiet hours apply.</p>
          <AlertSettings watches={data.watches} settings={data.alerts} busy={!!busy}
          save={alerts => run('Saving', async () => {
            data = await client.alerts(alerts)
            feedback = data.warning || 'Alert settings saved.'
          })} />
        {/if}
      {:else}
        <div class="row">
          <h2>Forever Companion {data.appVersion}</h2>
          <span class="channel">{data.channel}</span>
        </div>
        {#if supported}
          <div class="row">
            <h2>Automatic app updates</h2>
            <button role="switch" aria-label="Automatic app updates" aria-checked={data.autoUpdate}
              disabled={!!busy || checking} onclick={toggleUpdates}>
              {#if data.autoUpdate}<Check />On{:else}Off{/if}
            </button>
          </div>
          <p>Checks GitHub at launch and every six hours for {data.appVersion.includes('-') ? 'signed previews and stable releases' : 'signed stable releases'}.
            {data.autoUpdate ? 'Companion installs updates and restarts automatically.' : 'You choose when to install. Turning this on installs any available update and restarts Companion.'}</p>
        {:else if data.channel === 'AUR'}
          <p>Use your AUR helper or rebuild the AUR package to update.</p>
        {:else}
          <p>Use the official release page to update this installation.</p>
        {/if}
        <div class="row">
          {#if supported}
            <button disabled={!!busy || checking} onclick={() => checkUpdates(true)}><RefreshCw class={checking ? 'spin' : ''} />Check for updates</button>
          {/if}
          {#if data.channel !== 'AUR'}
            <button disabled={!!busy} onclick={() => run('Opening', client.releases)}><ExternalLink />Official releases</button>
          {/if}
        </div>
        <p role="status">{updateMessage}</p>
        <div class="diagnostics">
          <h2>Addon compatibility</h2>
          <p>{target.valid ? 'Forever Market Watch ' + (target.version ?? '') + ' is compatible with this version.' : target.problem}</p>
          {#if data.warning || data.error}<p class="attention">{data.warning || data.error}</p>{/if}
        </div>
        <div class="diagnostics">
          <h2>Support summary</h2>
          <p>Select this line to share versions and sync status without personal details.</p>
          <p class="support-line">{supportSummary(data)}</p>
        </div>
      {/if}
    {/if}
    {#if failure}<p role="alert" class="notice">{failure}</p>{/if}
    <p role="status" class="feedback">{feedback}</p>
  </section>
</main>

{#snippet location(item: Candidate)}
  <div class="location">
    <FolderOpen />
    <div class="min-w-0"><strong>World of Warcraft Forever</strong>
      {#if item.version}<span class="version">Market Watch v{item.version}</span>{/if}
      <p class="path">{item.path}</p>
    </div>
  </div>
{/snippet}
