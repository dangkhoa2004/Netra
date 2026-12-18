import { describe, expect, it } from 'vitest'
import { buildGraph, neighbours } from './graph'
import type { MapApp } from './ipc'

const dest = (addr: string, host?: { hostname: string; same_app: boolean }) => ({
  remote_address: addr,
  ports: [443],
  connections: 2,
  apps: 1,
  first_seen_at: 0,
  last_seen_at: 0,
  host: host ? { ...host, source: 'dns_etw' } : null,
})

const apps: MapApp[] = [
  {
    application_id: 1,
    display_name: 'chrome',
    connections: 4,
    destinations: [dest('1.1.1.1', { hostname: 'a.example', same_app: true }), dest('2.2.2.2')],
  },
  {
    application_id: 2,
    display_name: 'discord',
    connections: 2,
    destinations: [dest('1.1.1.1', { hostname: 'a.example', same_app: false })],
  },
]

describe('buildGraph', () => {
  it('dedupes shared IPs and hosts and keeps evidence strength', () => {
    const g = buildGraph(apps)
    expect(g.nodes.filter((n) => n.kind === 'ip')).toHaveLength(2)
    expect(g.nodes.filter((n) => n.kind === 'host')).toHaveLength(1)
    expect(g.edges.filter((e) => e.kind === 'conn')).toHaveLength(3)
    // First evidence for the IP→host pair wins; it is never upgraded silently.
    expect(g.edges.filter((e) => e.kind.startsWith('dns'))).toHaveLength(1)
  })
  it('keeps app labels apart vertically', () => {
    const g = buildGraph(apps)
    const [a, b] = g.nodes.filter((n) => n.kind === 'app')
    expect(a).toBeDefined(); expect(b).toBeDefined(); expect(Math.abs((a?.y ?? 0) - (b?.y ?? 0))).toBeGreaterThanOrEqual(34)
  })
  it('neighbours include both directions', () => {
    const g = buildGraph(apps)
    expect(neighbours(g, 'ip:1.1.1.1')).toEqual(new Set(['ip:1.1.1.1', 'app:1', 'app:2', 'host:a.example']))
  })
})
