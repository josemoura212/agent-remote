import { createRoot } from 'react-dom/client';
import { App } from './app/App';
import { startRouting } from './app/route';
import { PRODUCT } from './lib/constants';
import './app.css';

document.title = PRODUCT;
createRoot(document.getElementById('root')!).render(<App />);
startRouting();
