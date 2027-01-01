import start from "./kova.js";

// A page that a link opens gets no hold on this one.
const open = window.open.bind(window);
window.open = (address) => open(address, "_blank", "noopener");

// The field that takes the keys is next to the canvas, and would lose them if only that one was
// shown.
HTMLCanvasElement.prototype.requestFullscreen = () => document.documentElement.requestFullscreen();

start();
