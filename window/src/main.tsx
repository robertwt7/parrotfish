import '@fontsource-variable/atkinson-hyperlegible-next';
import '@fontsource/dela-gothic-one/latin.css';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import './style.css';

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
