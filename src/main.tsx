import { getCurrentWindow } from "@tauri-apps/api/window";
import { createRoot } from "react-dom/client";
import { useView } from "./api";
import { Compact } from "./Compact";
import { Dashboard } from "./Dashboard";
import "./styles.css";

const isDashboard = getCurrentWindow().label === "dashboard";

function App() {
  const view = useView();
  if (!view) return null;
  return isDashboard ? <Dashboard view={view} /> : <Compact view={view} />;
}

createRoot(document.getElementById("root")!).render(<App />);
