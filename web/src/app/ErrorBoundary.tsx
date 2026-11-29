import { Component, type ReactNode } from 'react';
import { Failure } from '../components/Placeholders';
import { Screen } from '../components/Screen';
import { t } from '../i18n';
import { warnError } from '../lib/notices';

interface Props {
  children: ReactNode;
}

interface State {
  error: Error | null;
}

// Without this, a render error unmounts the whole app. And in the iPhone PWA, with no Back on screen, there is no way out.
export class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error) {
    warnError(error);
  }

  render() {
    if (!this.state.error) return this.props.children;
    return (
      <Screen title={t('error.screenTitle')} back="#/" variant="chat-bar">
        <Failure error={this.state.error} />
      </Screen>
    );
  }
}
