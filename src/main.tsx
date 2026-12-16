import { getCurrentWindow } from "@tauri-apps/api/window";
import { createRoot } from "react-dom/client";
import { isPhone, useView } from "./api";
import { Dashboard } from "./Dashboard";
import { Phone } from "./Phone";
import { Timer } from "./Timer";
import "./styles.css";

const { label } = getCurrentWindow();

function App() {
  const view = useView();
  if (!view) return null;
  if (isPhone) return <Phone view={view} />;
  return label === "dashboard" ? <Dashboard view={view} /> : <Timer view={view} deep={label === "focus"} />;
}

document.documentElement.toggleAttribute("data-phone", isPhone);
createRoot(document.getElementById("root")!).render(<App />);
