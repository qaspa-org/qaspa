import './components/styles.web.css';
export function setTheme(theme: 'light' | 'dark') { document.documentElement.dataset.theme = theme; }
