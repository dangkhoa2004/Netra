import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { controlCollector, getCollectorStatus, getLive, startCollector } from '../lib/ipc'

/** Collector status, polled every 2 s (a cheap in-memory IPC call). */
export function useCollectorStatus() {
  return useQuery({ queryKey: ['collector', 'status'], queryFn: getCollectorStatus, refetchInterval: 2_000 })
}

/** Live rates: ~1 s cadence; the collector measures independently of this. */
export function useLive(enabled = true) {
  return useQuery({ queryKey: ['collector', 'live'], queryFn: getLive, refetchInterval: 1_000, enabled })
}

export function useCollectorControl() {
  const qc = useQueryClient()
  const onSettled = () => qc.invalidateQueries({ queryKey: ['collector'] })
  return {
    pauseResume: useMutation({ mutationFn: controlCollector, onSettled }),
    start: useMutation({ mutationFn: startCollector, onSettled }),
  }
}
