import { mount } from 'svelte';
import '@fontsource-variable/inter';
import '@fontsource-variable/space-grotesk';
import './app.css';
import App from './App.svelte';

const app = mount(App, {
  target: document.getElementById('app')!,
});

export default app;
