// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import {
  createRootRoute,
  Link,
  Outlet,
  useMatch,
  type ErrorComponentProps,
} from '@tanstack/react-router';
import { TanStackRouterDevtools } from '@tanstack/react-router-devtools';
import { ThemeProvider } from '@/contexts/ThemeContext';
import { ThemeToggle } from '@/components/ThemeToggle';
import { NavBarNavigator } from '@/components/NavBarNavigator';
import { QueryStatisticsRankings } from '@/components/QueryStatisticsRankings';
import { QueryStatisticsRow } from '@/components/QueryStatisticsRow';
import { Button, Toaster } from '@quent/components';

function AppNav() {
  const logoUrl = `${import.meta.env.BASE_URL}logo.svg`;
  return (
    <nav className="sticky top-0 z-50 w-full border-b bg-card shadow-sm">
      <div className="w-full flex h-16 items-center justify-between px-4 sm:px-6 lg:px-8">
        <Link to="/" className="focus-ring flex shrink-0 items-center gap-3 rounded-sm">
          <span
            aria-hidden="true"
            className="size-8 shrink-0 bg-current text-foreground"
            style={{
              WebkitMask: `url('${logoUrl}') center / contain no-repeat`,
              mask: `url('${logoUrl}') center / contain no-repeat`,
            }}
          />
          <h1 className="text-2xl font-semibold text-foreground">
            QUENT <span className="font-light text-primary">UI</span>
          </h1>
        </Link>
        <div className="flex min-w-0 flex-1 items-center justify-center overflow-hidden px-4 sm:px-6">
          <NavBarNavigator />
        </div>
        <div className="flex shrink-0 items-center gap-2">
          <ThemeToggle />
        </div>
      </div>
    </nav>
  );
}

function RootErrorComponent({ error }: ErrorComponentProps) {
  const message =
    error instanceof Error && error.message ? error.message : 'An unexpected error occurred.';
  return (
    <div className="flex flex-col items-center justify-center h-full min-h-64 gap-4 p-8 text-center">
      <div className="space-y-1">
        <h2 className="text-base font-semibold text-destructive">Something went wrong</h2>
        <p className="text-sm text-muted-foreground">{message}</p>
      </div>
      <Button variant="outline" size="sm" asChild>
        <Link to="/">Select an engine</Link>
      </Button>
    </div>
  );
}

function RootNotFoundComponent() {
  return (
    <div className="flex flex-col items-center justify-center h-full min-h-64 gap-4 p-8 text-center">
      <div className="space-y-1">
        <h2 className="text-base font-semibold">Page not found</h2>
        <p className="text-sm text-muted-foreground">
          The page you&#39;re looking for doesn&#39;t exist.
        </p>
      </div>
      <Button variant="outline" size="sm" asChild>
        <Link to="/">Select an engine</Link>
      </Button>
    </div>
  );
}

function RootComponent() {
  const queryMatch = useMatch({
    from: '/profile/engine/$engineId/query/$queryId',
    shouldThrow: false,
  });
  const bundle = queryMatch?.status === 'success' ? queryMatch.loaderData?.bundle : undefined;

  return (
    <>
      <ThemeProvider>
        <div className="flex h-screen flex-col overflow-hidden bg-background">
          <AppNav />
          {queryMatch && bundle && (
            <QueryStatisticsRow bundle={bundle}>
              <QueryStatisticsRankings bundle={bundle} params={queryMatch.params} />
            </QueryStatisticsRow>
          )}
          <main className="min-h-0 w-full flex-1">
            <Outlet />
          </main>
        </div>
        <Toaster />
      </ThemeProvider>
      {import.meta.env.VITE_DEBUG && !import.meta.env.TEST && <TanStackRouterDevtools />}
    </>
  );
}

export const Route = createRootRoute({
  component: RootComponent,
  errorComponent: RootErrorComponent,
  notFoundComponent: RootNotFoundComponent,
});
