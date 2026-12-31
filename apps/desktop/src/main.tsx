import React from 'react';
import ReactDOM from 'react-dom/client';
import { App } from './App';
import { OverlayHud } from './components/OverlayHud';
import './styles.css';

const params = new URLSearchParams(window.location.search);
const isOverlayView = params.get('view') === 'overlay';

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>{isOverlayView ? <OverlayHud /> : <App />}</React.StrictMode>,
);
