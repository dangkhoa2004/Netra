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
