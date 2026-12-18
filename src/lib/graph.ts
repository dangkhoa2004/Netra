import type { MapApp } from './ipc'

export type NodeKind = 'app' | 'ip' | 'host'
export interface GNode {
  id: string
  kind: NodeKind
  label: string
  x: number
  y: number
  /** app id for app nodes */
  appId?: number
  weight: number
}
/** conn = observed connection (app→IP). dns = hostname evidence (IP→host). */
export interface GEdge {
  from: string
  to: string
  kind: 'conn' | 'dns_same' | 'dns_other'
  weight: number
}
export interface Graph {
  nodes: GNode[]
  edges: GEdge[]
  width: number
  height: number
}

const COL = { app: 140, ip: 560, host: 960 }
const ROW = 26

/** Pushes sorted y values apart to at least `gap`. */
function spread(ys: { y: number }[], gap: number, top: number) {
  ys.sort((a, b) => a.y - b.y)
  let last = top - gap
  for (const n of ys) {
    n.y = Math.max(n.y, last + gap)
    last = n.y
  }
}

/** Deterministic 3-column layout; apps and hosts sit at the barycentre of their IPs. */
export function buildGraph(apps: MapApp[]): Graph {
  const nodes = new Map<string, GNode>()
  const edges: GEdge[] = []
  const ipNode = (addr: string) => `ip:${addr}`
  const hostNode = (h: string) => `host:${h}`

  // IP order: grouped by the first app that uses them, so lines stay short.
  let row = 0
  for (const a of apps) {
    for (const d of a.destinations) {
      const id = ipNode(d.remote_address)
      if (!nodes.has(id)) {
        nodes.set(id, { id, kind: 'ip', label: d.remote_address, x: COL.ip, y: 40 + row++ * ROW, weight: 0 })
      }
      const node = nodes.get(id); if (node) node.weight += d.connections
      edges.push({ from: `app:${a.application_id}`, to: id, kind: 'conn', weight: d.connections })
      if (d.host) {
        const hid = hostNode(d.host.hostname)
        if (!nodes.has(hid))
          nodes.set(hid, { id: hid, kind: 'host', label: d.host.hostname, x: COL.host, y: 0, weight: 0 })
        if (!edges.some((e) => e.from === id && e.to === hid)) {
          edges.push({ from: id, to: hid, kind: d.host.same_app ? 'dns_same' : 'dns_other', weight: 1 })
        }
      }
    }
  }
  const ys = (target: string, dir: 'from' | 'to') =>
    edges.filter((e) => e[dir === 'from' ? 'to' : 'from'] === target).map((e) => nodes.get(e[dir])?.y ?? 0)
  const mean = (v: number[]) => (v.length ? v.reduce((s, x) => s + x, 0) / v.length : 0)

  const appNodes = apps.map<GNode>((a) => ({
    id: `app:${a.application_id}`,
    kind: 'app',
    label: a.display_name,
    x: COL.app,
    y: mean(edges.filter((e) => e.from === `app:${a.application_id}`).map((e) => nodes.get(e.to)?.y ?? 0)),
    appId: a.application_id,
    weight: a.connections,
  }))
  spread(appNodes, 34, 40)
  const hostNodes = [...nodes.values()].filter((n) => n.kind === 'host')
  for (const h of hostNodes) h.y = mean(ys(h.id, 'from'))
  spread(hostNodes, ROW, 40)
  for (const a of appNodes) nodes.set(a.id, a)

  const all = [...nodes.values()]
  const height = Math.max(200, ...all.map((n) => n.y + 40))
  return { nodes: all, edges, width: 1180, height }
}

/** Node ids directly connected to `id` (for hover highlighting). */
export function neighbours(g: Graph, id: string): Set<string> {
  const s = new Set([id])
  for (const e of g.edges) {
    if (e.from === id) s.add(e.to)
    if (e.to === id) s.add(e.from)
  }
  return s
}
