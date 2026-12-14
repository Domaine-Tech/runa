import "./app.css";
import { mount } from "svelte";
import App from "./App.svelte";

if (typeof navigator !== "undefined" && /linux/i.test(navigator.userAgent)) {
  document.documentElement.classList.add("platform-linux");
}

const target = document.getElementById("app");
if (!target) {
  throw new Error("élément #app introuvable");
}

mount(App, { target });
