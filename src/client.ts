import { invoke } from '@tauri-apps/api/core'
export type Candidate = { path:string; version:string|null; valid:boolean; problem:string|null }
export type Rule = { id:number; low:number|null; high:number|null }
export type Alerts = { enabled:boolean; quietStart:number|null; quietEnd:number|null; rules:Rule[] }
export type MarketRow = {name?:string; ask?:number; change24?:number; change7?:number; listed?:number; vol24?:number; series?:number[]}
export type DashboardData = {
  market:string; time:number; warning:string; items:Record<string,MarketRow>
  groups:{name:string;items:[number,string][]}[]
  history:Record<string,{hourly?:[number,number][];daily?:[number,number][]}>
}
export type State = {
  appVersion:string; autoUpdate:boolean; marketHistory:boolean; background:boolean; paused:boolean; startup:boolean; tray:boolean; channel:string;
  reloadNotice:boolean; watches:[number,string][]; alerts:Alerts; warning:string|null;
  target:Candidate|null; enabled:boolean; candidates:Candidate[]; market:string;
  observed:number|null; lastDownload?:number|null; lastSuccess:number|null; nextCheck:number|null; count:number|null;
  error:string|null; legacy:boolean; dashboard:boolean; offline:boolean; unsupported:boolean
}
export const client = {
  status: () => invoke<State>('status'),
  browse: () => invoke<Candidate|null>('browse'),
  confirm: (path:string) => invoke<State>('confirm_target',{path}),
  setEnabled: (enabled:boolean) => invoke<State>('set_enabled',{enabled}),
  sync: () => invoke<State>('sync_now'),
  openDashboard: () => invoke<DashboardData>('open_dashboard'),
  reloadNotice: (enabled:boolean) => invoke<State>('reload_notice',{enabled}),
  marketHistory: (enabled:boolean) => invoke<State>('market_history',{enabled}),
  background: (enabled:boolean) => invoke<State>('background',{enabled}),
  startup: (enabled:boolean) => invoke<State>('startup',{enabled}),
  pause: (paused:boolean) => invoke<State>('pause',{paused}),
  alerts: (alerts:Alerts) => invoke<State>('save_alerts',{alerts}),
  checkUpdates: () => invoke<string|null>('check_updates'),
  autoUpdate: (enabled:boolean) => invoke<State>('auto_update',{enabled}),
  installUpdate: (version:string, automatic:boolean) => invoke<void>('install_update',{version,automatic}),
  releases: () => invoke<void>('open_releases'),
  quit: () => invoke<void>('quit')
}
