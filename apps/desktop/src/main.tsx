import '@fontsource/cinzel/600.css';
import '@fontsource/cinzel/700.css';
import '@fontsource/ibm-plex-sans/400.css';
import '@fontsource/ibm-plex-sans/500.css';
import '@fontsource/ibm-plex-sans/600.css';
import '@fontsource/ibm-plex-sans/700.css';
import '@fontsource/ibm-plex-mono/500.css';
import '@fontsource/ibm-plex-mono/600.css';

import React from 'react';
import ReactDOM from 'react-dom/client';
import { App } from './App';
import { OverlayHud } from './components/OverlayHud';
import { SecondScreenHud } from './components/SecondScreenHud';
import './styles.css';

const viewMode =
  typeof window !== 'undefined' ? new URLSearchParams(window.location.search).get('view') : null;

const RootView =
  viewMode === 'overlay'
    ? OverlayHud
    : viewMode === 'second-screen'
      ? SecondScreenHud
      : App;

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <RootView />
  </React.StrictMode>,
);
