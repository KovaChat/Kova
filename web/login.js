new BroadcastChannel("kova-login").postMessage(location.href);
history.replaceState(undefined, "", location.pathname);
window.close();
