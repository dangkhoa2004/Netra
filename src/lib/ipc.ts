import { invoke } from '@tauri-apps/api/core'
import { z } from 'zod'
import type { TimeRange } from './range'

/* Contracts mirror apps/desktop/src-tauri/src/commands.rs and the collector's
   IPC JSON. Every response is parsed; a mismatch surfaces as IpcError. */

export class IpcError extends Error {
  readonly code: string
  constructor(code: string, message: string) {
    super(message)
    this.code = code
  }
}

const CmdErrorSchema = z.object({ code: z.string(), message: z.string() })

async function call<T>(cmd: string, schema: z.ZodType<T>, args?: Record<string, unknown>): Promise<T> {
  let raw: unknown
  try {
    raw = await invoke(cmd, args)
  } catch (e) {
    const parsed = CmdErrorSchema.safeParse(e)
    if (parsed.success) throw new IpcError(parsed.data.code, parsed.data.message)
    throw new IpcError('ipc', typeof e === 'string' ? e : 'Command failed')
  }
  const result = schema.safeParse(raw)
  if (!result.success) {
    console.error(`Contract mismatch in ${cmd}`, result.error.issues)
    throw new IpcError('contract', `Unexpected response from ${cmd}`)
  }
  return result.data
}

export const isTauri = () => '__TAURI_INTERNALS__' in window

/* ---- collector ---------------------------------------------------------- */

export const MonitorStateSchema = z.enum([
  'active',
  'paused',
  'degraded',
  'permission_required',
  'error',
  'not_running',
])
export type MonitorState = z.infer<typeof MonitorStateSchema>

const CapabilitySchema = z.enum(['active', 'permission_required', 'disabled', 'unavailable'])

export const CollectorStatusSchema = z.object({
  ok: z.boolean(),
  state: MonitorStateSchema,
  version: z.string().optional(),
  started_at: z.number().optional(),
  locked: z.boolean().optional(),
  capabilities: z
    .object({
      usage: z.boolean(),
      connections: z.boolean(),
      network_bytes: CapabilitySchema,
      dns_evidence: CapabilitySchema,
    })
    .optional(),
  accuracy: z.object({ tunnel_interfaces: z.array(z.string()) }).optional(),
  writer: z
    .object({
      batches: z.number(),
      records: z.number(),
      errors: z.number(),
      last_error: z.string().nullable(),
    })
    .optional(),
  records_dropped: z.number().optional(),
  settings: z.object({ paused: z.boolean() }).loose().optional(),
})
export type CollectorStatus = z.infer<typeof CollectorStatusSchema>

export const LiveSchema = z.object({
  ok: z.boolean(),
  state: MonitorStateSchema.optional(),
  at: z.number().optional(),
  foreground: z
    .object({
      identity_key: z.string(),
      display_name: z.string(),
      pid: z.number(),
      session_started_at: z.number().nullable(),
    })
    .nullable()
    .optional(),
  apps: z
    .array(
      z.object({
        identity_key: z.string(),
        display_name: z.string(),
        is_tunnel: z.boolean(),
        down_bps: z.number(),
        up_bps: z.number(),
      }),
    )
    .optional(),
  /** Per-adapter rates (no elevation needed). Physical and VPN overlap. */
  interfaces: z
    .array(
      z.object({
        key: z.string(),
        name: z.string(),
        kind: z.enum(['physical', 'vpn']),
        down_bps: z.number(),
        up_bps: z.number(),
      }),
    )
    .optional(),
})
export type Live = z.infer<typeof LiveSchema>

export const getCollectorStatus = () => call('collector_status', CollectorStatusSchema)
export const getLive = () => call('collector_live', LiveSchema)
export const controlCollector = (action: 'pause' | 'resume') =>
  call('collector_control', CollectorStatusSchema, { action })
export const startCollector = () => call('start_collector', z.null())

/* ---- history ------------------------------------------------------------ */

const AppUsageSchema = z.object({
  application_id: z.number(),
  display_name: z.string(),
  active_ms: z.number(),
})
const SessionSchema = z.object({
  application_id: z.number(),
  display_name: z.string(),
  started_at: z.number(),
  ended_at: z.number(),
})
const AppNetworkSchema = z.object({
  application_id: z.number(),
  display_name: z.string(),
  is_tunnel: z.boolean(),
  bytes_sent: z.number(),
  bytes_recv: z.number(),
})
const ConnectionSchema = z.object({
  display_name: z.string(),
  remote_address: z.string(),
  remote_port: z.number(),
  first_seen_at: z.number(),
  last_seen_at: z.number(),
  state: z.number(),
  host: z.object({ hostname: z.string(), source: z.string(), same_app: z.boolean() }).nullable(),
})
export type ConnectionView = z.infer<typeof ConnectionSchema>

/** Adapter totals over a range. kind 'physical' carries all traffic (VPN
    included, encrypted); 'vpn' is the traffic routed through the tunnel. */
export const InterfaceTotalSchema = z.object({
  iface_key: z.string(),
  name: z.string(),
  kind: z.enum(['physical', 'vpn']),
  bytes_sent: z.number(),
  bytes_recv: z.number(),
})
export type InterfaceTotal = z.infer<typeof InterfaceTotalSchema>

export const OverviewSchema = z.object({
  db_available: z.boolean(),
  total_active_ms: z.number(),
  apps: z.array(AppUsageSchema),
  sessions: z.array(SessionSchema),
  bytes_sent: z.number(),
  bytes_recv: z.number(),
  network_apps: z.array(AppNetworkSchema),
  network_series: z.array(
    z.object({ bucket_start: z.number(), bytes_sent: z.number(), bytes_recv: z.number() }),
  ),
  connection_count: z.number(),
  recent_connections: z.array(ConnectionSchema),
  interfaces: z.array(InterfaceTotalSchema),
})
export type Overview = z.infer<typeof OverviewSchema>

export const getOverview = (range: TimeRange, bucketMs: number) =>
  call('overview', OverviewSchema, { range, bucketMs })

/* ---- Phase 6 pages ------------------------------------------------------- */

const HostSchema = z.object({ hostname: z.string(), source: z.string(), same_app: z.boolean() }).nullable()

export const BucketSchema = z.object({
  start: z.number(),
  end: z.number(),
  active_ms: z.number(),
  bytes_sent: z.number(),
  bytes_recv: z.number(),
})
export type Bucket = z.infer<typeof BucketSchema>

export const AppSummarySchema = z.object({
  application_id: z.number(),
  display_name: z.string(),
  exe_name: z.string(),
  is_tunnel: z.boolean(),
  active_ms: z.number(),
  bytes_sent: z.number(),
  bytes_recv: z.number(),
  connections: z.number(),
  last_activity_at: z.number().nullable(),
})
export type AppSummary = z.infer<typeof AppSummarySchema>

export const SessionRowSchema = z.object({
  application_id: z.number(),
  display_name: z.string(),
  pid: z.number(),
  started_at: z.number(),
  ended_at: z.number(),
})
export type SessionRow = z.infer<typeof SessionRowSchema>

const ProtocolTotalSchema = z.object({
  protocol: z.enum(['tcp', 'udp']),
  bytes_sent: z.number(),
  bytes_recv: z.number(),
})
export type ProtocolTotal = z.infer<typeof ProtocolTotalSchema>

export const DestinationSchema = z.object({
  remote_address: z.string(),
  ports: z.array(z.number()),
  connections: z.number(),
  apps: z.number(),
  first_seen_at: z.number(),
  last_seen_at: z.number(),
  host: HostSchema,
})
export type Destination = z.infer<typeof DestinationSchema>

const ActivitySchema = z.object({
  total_active_ms: z.number(),
  apps: z.array(AppUsageSchema),
  series: z.array(BucketSchema),
  sessions: z.array(SessionRowSchema),
})
export type Activity = z.infer<typeof ActivitySchema>

const AppDetailSchema = z.object({
  info: z.object({
    application_id: z.number(),
    display_name: z.string(),
    exe_name: z.string(),
    exe_path: z.string().nullable(),
    publisher: z.string().nullable(),
    is_tunnel: z.boolean(),
    first_seen_at: z.number(),
    last_seen_at: z.number(),
  }),
  summary: AppSummarySchema.nullable(),
  series: z.array(BucketSchema),
  sessions: z.array(SessionRowSchema),
  protocols: z.array(ProtocolTotalSchema),
  destinations: z.array(DestinationSchema),
})
export type AppDetail = z.infer<typeof AppDetailSchema>

const NetworkPageSchema = z.object({
  bytes_sent: z.number(),
  bytes_recv: z.number(),
  series: z.array(BucketSchema),
  apps: z.array(AppSummarySchema),
  protocols: z.array(ProtocolTotalSchema),
  destinations: z.array(DestinationSchema),
  recent: z.array(ConnectionSchema),
  interfaces: z.array(InterfaceTotalSchema),
  interface_series: z.array(
    z.object({
      start: z.number(),
      end: z.number(),
      physical_sent: z.number(),
      physical_recv: z.number(),
      vpn_sent: z.number(),
      vpn_recv: z.number(),
    }),
  ),
})
export type NetworkPage = z.infer<typeof NetworkPageSchema>

export const ConnectionRowSchema = z.object({
  id: z.number(),
  application_id: z.number(),
  display_name: z.string(),
  pid: z.number(),
  protocol: z.enum(['tcp', 'udp']),
  local_address: z.string(),
  local_port: z.number(),
  remote_address: z.string(),
  remote_port: z.number(),
  first_seen_at: z.number(),
  last_seen_at: z.number(),
  state: z.number(),
  host: HostSchema,
})
export type ConnectionRow = z.infer<typeof ConnectionRowSchema>
const ConnectionPageSchema = z.object({ total: z.number(), rows: z.array(ConnectionRowSchema) })
export type ConnectionPage = z.infer<typeof ConnectionPageSchema>

export type ConnSort = 'app' | 'remote' | 'port' | 'first_seen' | 'last_seen' | 'state'
export interface ConnectionFilter {
  from: number
  to: number
  app_id: number | null
  protocol: 0 | 1 | null
  family: 'v4' | 'v6' | null
  seen_since: number | null
  search: string | null
  sort: ConnSort
  desc: boolean
  limit: number
  offset: number
}

export const getActivity = (edges: number[]) => call('activity', ActivitySchema.nullable(), { edges })
export const getApplications = (edges: number[]) =>
  call('applications', z.array(AppSummarySchema).nullable(), { edges })
export const getAppDetail = (appId: number, edges: number[]) =>
  call('app_detail', AppDetailSchema.nullable(), { appId, edges })
export const getNetwork = (edges: number[]) => call('network', NetworkPageSchema.nullable(), { edges })
export const getConnections = (filter: ConnectionFilter) =>
  call('connections', ConnectionPageSchema.nullable(), { filter })

/* ---- Phase 7: settings, data, alerts, search, analytics, map ------------- */

export const getSettings = () => call('settings_get', z.record(z.string(), z.string()))
const OkSchema = z.object({ ok: z.boolean() }).loose()
export const setSettings = (values: Record<string, string>) => call('settings_set', OkSchema, { values })

export type ClearScope = 'connections' | 'usage' | 'network' | 'alerts' | 'all'
export const clearData = (scope: ClearScope) =>
  call('clear_data', z.object({ ok: z.boolean(), rows_deleted: z.number() }).loose(), { scope })

const BackupFileSchema = z.object({ name: z.string(), bytes: z.number(), modified_ms: z.number() })
export const StorageInfoSchema = z.object({
  data_dir: z.string(),
  db_bytes: z.number(),
  wal_bytes: z.number(),
  backups: z.array(BackupFileSchema),
  log_bytes: z.number(),
  schema_version: z.number().nullable(),
})
export type StorageInfo = z.infer<typeof StorageInfoSchema>
export const getStorageInfo = () => call('storage_info', StorageInfoSchema)
export const openFolder = (folder: 'data' | 'logs' | 'backups') => call('open_folder', z.null(), { folder })
export const backupNow = () => call('backup_now', z.object({ ok: z.boolean(), path: z.string() }).loose())
export const restoreBackup = (source: { kind: 'internal'; name: string } | { kind: 'pick' }) =>
  call(
    'restore_backup',
    z.object({ ok: z.boolean(), cancelled: z.boolean().optional(), rollback: z.string().optional() }).loose(),
    { source },
  )

export type ExportKind = 'usage' | 'network' | 'connections' | 'applications'
export const exportData = (kind: ExportKind, format: 'csv' | 'json', from: number, to: number) =>
  call(
    'export_data',
    z.object({
      ok: z.boolean(),
      cancelled: z.boolean().optional(),
      rows: z.number().optional(),
      path: z.string().optional(),
    }),
    { kind, format, from, to },
  )

export const AlertSchema = z.object({
  id: z.number(),
  kind: z.string(),
  application_id: z.number().nullable(),
  display_name: z.string().nullable(),
  title: z.string(),
  detail: z.string(),
  created_at: z.number(),
  read_at: z.number().nullable(),
})
export type Alert = z.infer<typeof AlertSchema>
export const getAlerts = () =>
  call('alerts_list', z.object({ unread: z.number(), alerts: z.array(AlertSchema) }).nullable())
export const markAlertsRead = () => call('alerts_mark_read', OkSchema)

export const SearchSchema = z.object({
  apps: z.array(z.object({ application_id: z.number(), display_name: z.string(), exe_name: z.string() })),
  hosts: z.array(z.object({ hostname: z.string(), addresses: z.number() })),
  addresses: z.array(z.object({ address: z.string(), connections: z.number() })),
  ports: z.array(z.object({ port: z.number(), connections: z.number() })),
})
export type SearchResults = z.infer<typeof SearchSchema>
export const search = (q: string) => call('search', SearchSchema.nullable(), { q })

const TotalsSchema = z.object({
  active_ms: z.number(),
  bytes_sent: z.number(),
  bytes_recv: z.number(),
  apps: z.number(),
  connections: z.number(),
})
export type Totals = z.infer<typeof TotalsSchema>
const AnalyticsSchema = z.object({
  series: z.array(BucketSchema),
  current: TotalsSchema,
  previous: TotalsSchema,
  top_apps: z.array(AppSummarySchema),
  trends: z.array(
    z.object({ application_id: z.number(), display_name: z.string(), series: z.array(z.number()) }),
  ),
  hours: z.array(z.number()).length(24),
  destinations: z.array(DestinationSchema),
})
export type Analytics = z.infer<typeof AnalyticsSchema>
export const getAnalytics = (edges: number[]) =>
  call('analytics', AnalyticsSchema.nullable(), { edges, tzOffsetMin: -new Date().getTimezoneOffset() })

const MapAppSchema = z.object({
  application_id: z.number(),
  display_name: z.string(),
  connections: z.number(),
  destinations: z.array(DestinationSchema),
})
export type MapApp = z.infer<typeof MapAppSchema>
export const getNetworkMap = (from: number, to: number, maxApps: number, maxDestinations: number) =>
  call('network_map', z.array(MapAppSchema).nullable(), { from, to, maxApps, maxDestinations })

/* ---- Phase 8: window/startup prefs, elevated collector ------------------ */

export const PAGES = [
  'overview',
  'activity',
  'applications',
  'network',
  'connections',
  'map',
  'analytics',
  'alerts',
] as const
export const UiPrefsSchema = z.object({
  launch_at_startup: z.boolean(),
  start_minimized: z.boolean(),
  close_to_tray: z.boolean(),
  startup_page: z.enum(PAGES),
  notify_alerts: z.boolean(),
})
export type UiPrefs = z.infer<typeof UiPrefsSchema>
export const getUiPrefs = () => call('ui_prefs_get', UiPrefsSchema)
export const setUiPrefs = (value: UiPrefs) => call('ui_prefs_set', UiPrefsSchema, { value })
export const getNetworkPermission = () =>
  call('network_permission', z.object({ task_installed: z.boolean() }))
const ElevResult = z.object({ ok: z.boolean(), cancelled: z.boolean().optional() })
export const enableNetworkMeasurement = () => call('enable_network_measurement', ElevResult)
export const disableNetworkMeasurement = () => call('disable_network_measurement', ElevResult)
