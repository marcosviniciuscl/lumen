import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { splashStep } from "./lib/splash";

const app = mount(App, { target: document.getElementById("app")! });
splashStep("ui");

export default app;
