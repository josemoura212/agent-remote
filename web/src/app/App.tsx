import { Banners } from '../components/Banners';
import { useStore } from '../lib/store';
import { PairScreen } from '../screens/PairScreen';
import { TerminalScreen } from '../screens/TerminalScreen';
import { UsageScreen } from '../screens/UsageScreen';
import { NewScreen } from '../screens/new/NewScreen';
import { SessionScreen } from '../screens/session/SessionScreen';
import { SessionsScreen } from '../screens/sessions/SessionsScreen';
import { DevicesScreen } from '../screens/settings/DevicesScreen';
import { SettingsScreen } from '../screens/settings/SettingsScreen';
import { ErrorBoundary } from './ErrorBoundary';
import { navigationStore, type Route } from './navigation';

function CurrentScreen({ route, view }: { route: Route; view: number }) {
  switch (route.name) {
    case 'pair':
      return <PairScreen />;
    case 'session':
      return <SessionScreen sessionId={route.id} view={view} />;
    case 'pane':
      return <TerminalScreen pane={route.pane} view={view} />;
    case 'new':
      return <NewScreen view={view} />;
    case 'usage':
      return <UsageScreen view={view} />;
    case 'settings':
      return <SettingsScreen view={view} />;
    case 'devices':
      return <DevicesScreen view={view} />;
    case 'list':
      return <SessionsScreen view={view} />;
  }
}

export function App() {
  const { view, route } = useStore(navigationStore);
  return (
    <>
      <Banners />
      {route ? (
        <ErrorBoundary key={view}>
          <CurrentScreen route={route} view={view} />
        </ErrorBoundary>
      ) : null}
    </>
  );
}
