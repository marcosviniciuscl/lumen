import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { splashStep } from "./lib/splash";
import { noBrowserMenu } from "./lib/context.svelte";
import { inNet } from "./lib/api";

if (!inNet) noBrowserMenu();

const app = mount(App, { target: document.getElementById("app")! });
splashStep("ui");

export default app;
