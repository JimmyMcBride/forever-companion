import {test,expect,type Page} from '@playwright/test'
import type {State, Candidate} from '../src/client'

const game:Candidate={path:'C:\\Games\\World of Warcraft\\_forever_',version:'0.6.0',valid:true,problem:null}
const now = Math.floor(Date.now()/1000)
const base: State = {
  appVersion:"0.4.0-5.1",autoUpdate:false,marketHistory:false,reloadNotice:false,background:false,paused:false,startup:false,tray:true,channel:'AppImage',
  watches:[],alerts:{enabled:false,quietStart:null,quietEnd:null,rules:[]},warning:null,
  enabled:true, candidates:[game],target:null,market:'US Normal Alliance',
  observed:null,lastSuccess:null,nextCheck:null,count:null,error:null,
  legacy:false,dashboard:false,offline:false,unsupported:false
}

async function launch(page:Page, overrides:Partial<State>={}){
  await page.addInitScript(state=>{
    const calls:string[]=[]
    const listeners:Record<string, (event:unknown)=>void> = {}
    Object.assign(window,{calls,listeners,state,__TAURI_INTERNALS__:{
      transformCallback:(fn:unknown)=>fn,
      invoke:async (name:string, args:any)=>{
      if(name==='plugin:event|listen'){
        listeners[args.event]=args.handler
        return 1
      }
      calls.push(name)
      switch(name){
        case 'status': break
        case 'market_history': state.marketHistory=args.enabled; break
        case 'background':
          state.background=args.enabled
          if(!state.background) state.startup=state.paused=false
          break
        case 'startup': state.startup=args.enabled; break
        case 'pause': state.paused=args.paused; break
        case 'save_alerts':
          if(state.warning==='denied') throw Error('Notification permission denied')
          state.alerts=args.alerts
          break
        case 'check_updates': return (window as any).available ?? null
        case 'auto_update': state.autoUpdate=args.enabled; break
        case 'install_update': (window as any).installed=args; return
        case 'open_releases': break
        case 'browse': return {path:'D:\\Game\\_forever_',valid:true,version:'0.6.0',problem:null}
        case 'confirm_target': state.target={...state.candidates[0],path:args.path,valid:true,version:'0.6.0',problem:null}; break
        case 'set_enabled': state.enabled=args.enabled; break
        case 'sync_now': Object.assign(state,{observed:Date.now()/1000-1800,lastSuccess:Date.now()/1000,count:71,nextCheck:Date.now()/1000+3600,error:null,offline:false,dashboard:true}); break
        case 'reload_notice':
          if(state.warning==='denied') throw Error('Notification permission denied')
          state.reloadNotice=args.enabled
          break
        case 'open_dashboard': {
          const time=state.observed ?? 1700000000
          return {
            market:state.market,time,warning:'',groups:state.watches.length ? [{name:'Watched',items:state.watches},{name:'Farm',items:[[20,'My item']]}] : [],
            items:{4402:{ask:1500,name:'Small Flame Sac',series:[1200,0,1500],vol24:0},20:{name:'Empty',series:{}}},
            history:{4402:{daily:[[time-86400,1300]]}}
          }
        }
        case 'quit': return
        default: throw Error(name)
      }
      return structuredClone(state)
    }}})
  },{...base,...overrides})
  await page.goto('/')
}

test('explicit keyboard setup, manual sync, dashboard and disabled integration',async({page})=>{
  await launch(page)
  const confirm=page.getByRole('button',{name:'Confirm installation'})
  await expect(confirm).toBeEnabled()
  await expect.poll(()=>page.evaluate(()=>(window as any).calls)).toEqual(['status'])
  for(let i=0;i<8 && !(await confirm.evaluate(el=>el===document.activeElement));i++) await page.keyboard.press('Tab')
  await expect(confirm).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByText('Ready to sync')).toBeVisible()
  await page.getByText('Sync now',{exact:true}).click()
  await expect(page.getByText('Up to date')).toBeVisible()
  await expect(page.getByText('71',{exact:true})).toBeVisible()
  await page.getByRole('button',{name:'Open dashboard'}).click()
  await expect(page.getByRole('heading',{name:'Market dashboard'})).toBeVisible()
  await expect(page.locator('tbody')).toContainText('Small Flame Sac')
  await page.getByRole('button',{name:'Back',exact:true}).click()
  await page.getByRole('button',{name:'Settings'}).click()
  await page.getByRole('switch',{name:'Market Watch integration'}).press('Space')
  await expect(page.getByRole('switch',{name:'Market Watch integration'})).not.toBeChecked()
  await page.getByRole('button',{name:'Back',exact:true}).click()
  await expect(page.getByText('Integration off')).toBeVisible()
  await expect(page.getByRole('button',{name:'Sync now'})).toHaveCount(0)
  expect(await page.evaluate(()=>(window as any).calls)).toEqual(['status','confirm_target','sync_now','open_dashboard','set_enabled'])
})

test('multiple installations require a choice and manual browsing handles custom paths',async({page})=>{
  await launch(page,{candidates:[game,{...game,path:'D:\\WoW\\_forever_'}]})
  const confirm=page.getByText('Confirm installation')
  await expect(confirm).toBeDisabled()
  await page.getByRole('radio',{name:/World of Warcraft/}).last().check()
  await expect(confirm).toBeEnabled()
  await page.getByText('Browse',{exact:true}).click()
  await confirm.click()
  await expect(page.getByText('D:\\Game\\_forever_',{exact:true})).toBeVisible()
})
for (const [title, scenario] of Object.entries({
  'Offline':{offline:true,error:'Network unavailable'},
  'Stale data':{observed:now-8000},
  'Unsupported market':{unsupported:true},
  'Check installation':{target:{...game,valid:false,problem:'The game moved.'}}
})){
  test(title+' at 150% text',async({page})=>{
    await page.setViewportSize({width:520,height:540})
    await launch(page,{target:game,...scenario})
    await page.addStyleTag({content:'html { font-size:150% }'})
    await expect(page.getByText(title,{exact:true})).toBeVisible()
    expect(await page.evaluate(()=>document.documentElement.scrollWidth)).toBeLessThanOrEqual(520)
    if(title==='Unsupported market') await expect(page.getByText('Sync now',{exact:true})).toBeDisabled()
    if(title==='Offline'){
      await page.getByText('Sync now',{exact:true}).click()
      await expect(page.getByText('Up to date')).toBeVisible()
    }
    if(title==='Check installation'){
      await page.getByText('Change folder').click()
      await expect(page.getByText('Choose an installation')).toBeVisible()
    }
  })
}

test('no game or missing addon offers a recovery route without writing', async({page})=>{
  await launch(page,{candidates:[]})
  await expect(page.getByText('No Forever installations found')).toBeVisible()
  await expect(page.getByText('Confirm installation')).toBeDisabled()
  await page.getByText('Rescan').click()
  await expect(page.getByText('Search complete.')).toBeVisible()
  expect(await page.evaluate(()=>(window as any).calls)).toEqual(['status','status'])
})

test('legacy watcher uses existing files and settings changes can be canceled',async({page})=>{
  await launch(page,{legacy:true,target:game,observed:now-30,count:7448})
  await expect(page.getByText(/existing watcher manages/)).toBeVisible()
  await page.getByRole('button',{name:'Settings'}).click()
  await page.getByText('Change folder').click()
  await page.getByText('Cancel').click()
  await expect(page.getByText('Diagnostics')).toBeVisible()
  expect(await page.evaluate(()=>(window as any).calls)).toEqual(['status','check_updates'])
})

test('background opt-in, pause, resume and accessibility when no tray is available', async ({page})=>{
  await launch(page,{tray:false})
  await expect(page.getByRole('radio',{name:/Sync once/})).toBeChecked()
  await page.getByRole('radio',{name:/Keep updated/}).check()
  await page.getByRole('button',{name:'Confirm installation'}).click()
  await expect(page.getByText(/Minimize to keep/)).toBeVisible()
  await page.getByRole('button',{name:'Pause'}).click()
  await expect(page.getByRole('button',{name:'Sync now'})).toBeDisabled()
  await page.getByRole('button',{name:'Resume'}).click()
  await expect(page.getByRole('button',{name:'Sync now'})).toBeEnabled()
  await page.getByRole('button',{name:'Settings'}).click()
  await page.getByRole('button',{name:'Background'}).click()
  const startup=page.getByRole('switch',{name:'Start at sign-in'})
  await expect(startup).not.toBeChecked()
  await startup.press('Space')
  await expect(startup).toBeChecked()
  await page.getByRole('switch',{name:'Keep updated'}).click()
  await expect(startup).not.toBeChecked()
  await expect(startup).toBeDisabled()
  await page.getByRole('button',{name:'Quit'}).click()
  expect(await page.evaluate(()=>(window as any).calls)).toEqual(['status','confirm_target','background','pause','pause','startup','background','quit'])
})

test('tray status updates, settings navigation and watcher migration',async({page})=>{
  await launch(page,{target:game,background:true})
  await expect(page.getByText('Ready to sync')).toBeVisible()
  await page.evaluate(()=>{
    const app=window as any
    app.state.paused=true
    app.listeners['companion-refresh']()
  })
  await expect(page.getByRole('button',{name:'Resume'})).toBeVisible()
  await page.evaluate(()=>{
    const app=window as any
    app.state.legacy=true
    app.listeners['companion-settings']()
  })
  await page.getByRole('button',{name:'Background'}).click()
  await expect(page.getByText(/leaves the original setup intact/)).toBeVisible()
  await expect(page.getByText(/tray or menu bar/)).toBeVisible()
})

test('watch thresholds, separate items, quiet time and removal',async({page})=>{
  await launch(page,{target:game,watches:[[13463,'Dreamfoil'],[4402,'Small Flame Sac']]})
  await page.getByRole('button',{name:'Settings'}).click()
  await page.getByRole('button',{name:'Alerts'}).click()
  const notify=page.getByRole('switch',{name:'Desktop price alerts'})
  await expect(notify).not.toBeChecked()
  await notify.click()
  const buy=page.getByRole('group',{name:'Buy at or below'})
  const sell=page.getByRole('group',{name:'Sell at or above'})
  await buy.getByLabel('Gold').fill('2')
  await buy.getByLabel('Silver').fill('3')
  await buy.getByLabel('Copper').fill('4')
  await sell.getByLabel('Gold').fill('1')
  await page.getByRole('button',{name:'Save alerts'}).click()
  await expect(page.getByRole('alert')).toHaveText(/below the sell/)
  await sell.getByLabel('Gold').fill('3')
  await page.getByLabel('Quiet hours').check()
  await page.getByLabel('From').selectOption('23')
  await page.getByLabel('Until').selectOption('6')
  await page.getByRole('button',{name:'Save alerts'}).click()
  await expect(page.getByText('Alert settings saved.')).toBeVisible()
  expect(await page.evaluate(()=>(window as any).state.alerts)).toEqual({
    enabled:true,quietStart:23,quietEnd:6,rules:[{id:13463,low:20304,high:30000}]
  })
  await page.getByLabel('Watched item').selectOption('4402')
  await expect(buy.getByLabel('Gold')).toHaveValue('')
  await buy.getByLabel('Silver').fill('70')
  await page.getByRole('button',{name:'Save alerts'}).click()
  await page.getByLabel('Watched item').selectOption('13463')
  await expect(buy.getByLabel('Gold')).toHaveValue('2')
  await page.getByRole('button',{name:'Remove alert'}).click()
  expect(await page.evaluate(()=>(window as any).state.alerts.rules)).toEqual([{id:4402,low:7000,high:null}])
})

test('empty watchlist, denied notification permission and AUR channel at 150% text',async({page})=>{
  await page.setViewportSize({width:520,height:540})
  await launch(page,{target:game,channel:'AUR',warning:'denied'})
  await page.addStyleTag({content:'html {font-size:150%}'})
  await page.getByRole('button',{name:'Settings'}).click()
  await page.getByRole('button',{name:'Alerts'}).click()
  await expect(page.getByText(/Add a watch/)).toBeVisible()
  await page.getByRole('switch',{name:'Desktop price alerts'}).click()
  await page.getByRole('button',{name:'Save alerts'}).click()
  await expect(page.getByRole('alert')).toHaveText(/permission denied/)
  await expect(page.getByRole('switch',{name:'Desktop price alerts'})).not.toBeChecked()
  await page.getByRole('button',{name:'Updates'}).click()
  await expect(page.getByText(/AUR helper/)).toBeVisible()
  await expect(page.getByRole('button',{name:'Official releases'})).toHaveCount(0)
  expect(await page.evaluate(()=>document.documentElement.scrollWidth)).toBeLessThanOrEqual(520)
})

test('manual update check and official release handoff',async({page})=>{
  await launch(page,{target:game})
  await page.getByRole('button',{name:'Settings'}).click()
  await page.getByRole('button',{name:'Updates'}).click()
  await page.getByRole('button',{name:'Check for updates'}).click()
  await expect(page.getByText('Companion is up to date.')).toBeVisible()
  await page.getByRole('button',{name:'Official releases'}).click()
  expect(await page.evaluate(()=>(window as any).calls)).toEqual(['status','check_updates','check_updates','open_releases'])
})

test('changing installations preserves opted-in background mode', async ({page})=>{
  await launch(page,{target:game,background:true,startup:true,lastDownload:now-200})
  await page.getByRole('button',{name:'Settings'}).click()
  await expect(page.getByText(/Last provider download/)).not.toContainText('None recorded')
  await page.getByRole('button',{name:'Change folder'}).click()
  await expect(page.getByRole('radio',{name:/Sync once/})).toHaveCount(0)
  await page.getByRole('button',{name:'Browse'}).click()
  await page.getByRole('button',{name:'Confirm installation'}).click()
  await expect(page.getByRole('button',{name:'Pause'})).toBeVisible()
  expect(await page.evaluate(()=>(window as any).calls)).toEqual(['status','check_updates','browse','confirm_target'])
})

test('offline, stale market with empty Lua series and no watches',async({page})=>{
  await launch(page,{target:game,dashboard:true})
  await page.context().setOffline(true)
  await page.getByText('Open dashboard').click()
  await expect(page.getByText(/Stale snapshot/)).toContainText('Stale')
  await expect(page.locator('tbody tr')).toHaveCount(2)
  await expect(page.locator('tbody tr').first().locator('td').nth(5)).toHaveText('—')
  await page.getByRole('searchbox').fill('4402')
  const row=page.locator('tbody tr')
  await expect(row).toHaveCount(1)
  await expect(row.locator('td').nth(1)).toHaveText('0g 15s 0c')
  await expect(row.locator('td').nth(5)).toHaveText('0')
  await expect(row.locator('circle')).toHaveCount(2)
  await expect(row.locator('line')).toHaveCount(0)
  await page.getByLabel('Chart range').selectOption({label:'30 days'})
  await expect(row.locator('line')).toHaveCount(1)
})

test('watch group changes preserve individual watch names',async({page})=>{
  await launch(page,{target:game,dashboard:true,watches:[[4402,'Sac']]})
  await expect(page.getByText('Open dashboard')).toBeEnabled()
  await page.evaluate(() => (window as any).listeners['companion-dashboard']({}))
  await expect(page.locator('tbody')).toContainText('Sac')
  await page.getByLabel('Watch group').selectOption({label:'Farm (1)'})
  await expect(page.locator('tbody')).toContainText('My item')
})

test('reload reminders are independent of price rules, denied permission leaves them off',async({page})=>{
  await launch(page,{target:game})
  await page.getByRole('button',{name:'Settings'}).click()
  await page.getByRole('button',{name:'Alerts'}).click()
  const toggle = page.getByRole('switch',{name:'Reload reminders'})
  await expect(toggle).not.toBeChecked()
  await toggle.click()
  await expect(toggle).toBeChecked()
  await expect(page.getByRole('switch',{name:'Desktop price alerts'})).not.toBeChecked()
  await toggle.click()
  await expect(toggle).not.toBeChecked()
  await page.evaluate(() => { (window as any).state.warning='denied' })
  await toggle.click()
  await expect(page.getByText('Notification permission denied')).toBeVisible()
  await expect(toggle).not.toBeChecked()
})

test('only the watchlist scrolls as the dashboard window resizes', async ({page}) => {
  const watches = Array.from({length:65},(_,i):[number,string] => [i+1,'Watched item '+(i+1)])
  await launch(page,{target:game,dashboard:true,watches,observed:now})
  await page.getByText('Open dashboard').click()
  const list = page.locator('.prices')
  await expect(list.locator('tbody tr')).toHaveCount(50)
  for (const [width,height] of [[890,680],[520,540],[1200,900]]) {
    await page.setViewportSize({width,height})
    await expect(page.getByRole('button',{name:'Next'})).toBeInViewport({ratio:1})
    await expect(page.getByRole('searchbox')).toBeInViewport({ratio:1})
    expect(await page.evaluate(() => document.documentElement.scrollHeight)).toBe(height)
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width)
    expect(await list.evaluate(el => el.clientHeight)).toBeGreaterThan(120)
    await list.evaluate(el => {el.scrollTop = el.scrollHeight})
    expect(await list.evaluate(el => el.scrollTop)).toBeGreaterThan(0)
    expect(await page.evaluate(() => window.scrollY)).toBe(0)
    await expect(list.locator('th').first()).toBeInViewport()
  }
  await page.getByRole('button',{name:'Next'}).click()
  await expect(list.locator('tbody tr')).toHaveCount(15)
  await expect(list.locator('tbody tr').first()).toBeInViewport()
  await page.getByRole('searchbox').fill('missing')
  await expect(page.getByText('No items in this view.')).toBeVisible()
  expect(await page.evaluate(() => document.documentElement.scrollHeight)).toBe(900)
})

test('support summary omits game paths, watch names and raw errors', async ({page}) => {
  await launch(page,{target:game,background:true,paused:true,error:'private-error',watches:[[1,'private-watch']]})
  await page.getByRole('button',{name:'Settings'}).click()
  await page.getByRole('button',{name:'Updates'}).click()
  await expect(page.locator('.support-line')).toHaveText(/^Companion [0-9.]+ · AppImage · Market Watch 0.6.0 · Sync enabled · Background paused · Sync error$/)
})

test('market-wide history requires opt-in and can be cleared',async({page})=>{
  await launch(page,{target:game})
  await page.getByRole('button',{name:'Settings',exact:true}).click()
  const toggle = page.getByRole('switch',{name:'Market-wide history'})
  await expect(toggle).not.toBeChecked()
  await toggle.click()
  await expect(toggle).toBeChecked()
  await toggle.click()
  await expect(toggle).not.toBeChecked()
})

test('preview prompt allows deferral, then manual installation',async({page})=>{
  await page.addInitScript(()=>{ (window as any).available='0.4.0-6.1' })
  await launch(page,{target:game})
  await page.getByRole('button',{name:'Later'}).click()
  expect(await page.evaluate(()=>(window as any).installed)).toBeUndefined()
  await page.getByRole('button',{name:'Settings'}).click()
  await page.getByRole('button',{name:'Updates'}).click()
  await expect(page.getByRole('switch',{name:'Automatic app updates'})).not.toBeChecked()
  await page.getByRole('button',{name:'Check for updates'}).click()
  await page.getByRole('button',{name:'Update now'}).click()
  expect(await page.evaluate(()=>(window as any).installed)).toEqual({version:'0.4.0-6.1',automatic:false})
})

test('app auto-update opt-in installs now, and can be disabled independently',async({page})=>{
  await page.addInitScript(()=>{ (window as any).available='0.4.0' })
  await launch(page,{target:game,background:false})
  await page.getByRole('button',{name:'Update and enable auto-updates'}).click()
  await expect.poll(()=>page.evaluate(()=>(window as any).installed)).toEqual({version:'0.4.0',automatic:true})
  await page.getByRole('button',{name:'Settings'}).click()
  await page.getByRole('button',{name:'Updates'}).click()
  const toggle=page.getByRole('switch',{name:'Automatic app updates'})
  await expect(toggle).toBeChecked()
  await toggle.click()
  await expect(toggle).not.toBeChecked()
  expect(await page.evaluate(()=>(window as any).state.background)).toBe(false)
})

test('automatic install runs on a scheduled check without market sync',async({page})=>{
  await launch(page,{target:game,autoUpdate:true,paused:true})
  await expect(page.getByRole('button',{name:'Settings'})).toBeVisible()
  await page.evaluate(()=>{ (window as any).available='0.5.0'; (window as any).listeners['check-app-update']({}) })
  await expect.poll(()=>page.evaluate(()=>(window as any).installed)).toEqual({version:'0.5.0',automatic:true})
})
