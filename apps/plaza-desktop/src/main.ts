// SPDX-License-Identifier: AGPL-3.0-only
import { mount } from 'svelte';
import App from './App.svelte';
import './app.css';
import { isMac, isTauri } from './lib/platform';

if (isTauri() && isMac()) document.documentElement.classList.add('vibrancy');

export default mount(App, { target: document.getElementById('app')! });
