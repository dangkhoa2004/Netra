import { useQuery } from '@tanstack/react-query'
import { getAlerts } from '../lib/ipc'

/** Alerts + unread count; polled every 15 s. */
export function useAlerts() {
  return useQuery({ queryKey: ['alerts'], queryFn: getAlerts, refetchInterval: 15_000 })
}
