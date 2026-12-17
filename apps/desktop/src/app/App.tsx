import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { lazy, Suspense } from 'react'
import { createHashRouter, Navigate, RouterProvider, type RouteObject } from 'react-router'
import { TooltipProvider } from '../components/ui/tooltip'
import { ActivityPage } from '../features/activity/ActivityPage'
import { AlertsPage } from '../features/alerts/AlertsPage'
import { AnalyticsPage } from '../features/analytics/AnalyticsPage'
import { NetworkMapPage } from '../features/map/NetworkMapPage'
import { SettingsPage } from '../features/settings/SettingsPage'
import { AppDetailPage } from '../features/applications/AppDetailPage'
import { ApplicationsPage } from '../features/applications/ApplicationsPage'
import { ConnectionsPage } from '../features/connections/ConnectionsPage'
import { NetworkPage } from '../features/network/NetworkPage'
import { OverviewPage } from '../features/overview/OverviewPage'
import { RouteError } from '../components/RouteError'
import { Layout } from './Layout'
import { ThemeEffect } from './ThemeEffect'

// Dev-only gallery: the dynamic import is dropped from production builds.
const Gallery = import.meta.env.DEV
  ? lazy(() => import('../features/dev/Gallery').then((m) => ({ default: m.Gallery })))
  : null

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 5_000,
      retry: 1,
      refetchOnWindowFocus: true,
    },
  },
})

// Hash routing: the app is served from a custom protocol with no server-side routes.
const devRoutes: RouteObject[] = Gallery
  ? [
      {
        path: '/dev/ui',
        element: (
          <Suspense>
            <div className="h-full overflow-y-auto">
              <Gallery />
            </div>
          </Suspense>
        ),
      },
    ]
  : []

const router = createHashRouter([
  ...devRoutes,
  {
    path: '/',
    element: <Layout />,
    errorElement: <RouteError />,
    children: [
      { index: true, element: <Navigate to="/overview" replace /> },
      { path: 'overview', element: <OverviewPage /> },
      { path: 'activity', element: <ActivityPage /> },
      { path: 'applications', element: <ApplicationsPage /> },
      { path: 'applications/:id', element: <AppDetailPage /> },
      { path: 'network', element: <NetworkPage /> },
      { path: 'connections', element: <ConnectionsPage /> },
      { path: 'map', element: <NetworkMapPage /> },
      { path: 'analytics', element: <AnalyticsPage /> },
      { path: 'alerts', element: <AlertsPage /> },
      { path: 'settings', element: <SettingsPage /> },
      { path: '*', element: <Navigate to="/overview" replace /> },
    ],
  },
])

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <TooltipProvider>
        <ThemeEffect />
        <RouterProvider router={router} />
      </TooltipProvider>
    </QueryClientProvider>
  )
}
