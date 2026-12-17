import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { getSettings, setSettings } from '../lib/ipc'

/** Settings are read from the DB (read-only) and written through the collector. */
export function useSettings() {
  const qc = useQueryClient()
  const q = useQuery({ queryKey: ['settings'], queryFn: getSettings })
  const m = useMutation({
    mutationFn: setSettings,
    onSettled: () => {
      void qc.invalidateQueries({ queryKey: ['settings'] })
      void qc.invalidateQueries({ queryKey: ['collector'] })
    },
  })
  return { values: q.data ?? {}, loaded: q.isSuccess, save: m.mutate, error: m.error, pending: m.isPending }
}
