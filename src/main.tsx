import { getCurrentWindow } from "@tauri-apps/api/window";
import { createRoot } from "react-dom/client";
import { useView } from "./api";
import { Dashboard } from "./Dashboard";
import { Timer } from "./Timer";
import "./styles.css";

const { label } = getCurrentWindow();

function App() {
  const view = useView();
  if (!view) return null;
  return label === "dashboard" ? <Dashboard view={view} /> : <Timer view={view} deep={label === "focus"} />;
}

createRoot(document.getElementById("root")!).render(<App />);
