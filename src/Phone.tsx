import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { View } from "./api";
import { Dashboard } from "./Dashboard";
import { Timer } from "./Timer";

/** Both pages in one window. The address decides which, so Android's back gesture works. */
export function Phone({ view }: { view: View }) {
  const [hash, setHash] = useState(location.hash);
  useEffect(() => {
    const onHash = () => setHash(location.hash);
    const onVisibility = () => void invoke("set_hidden", { hidden: document.hidden });
    window.addEventListener("hashchange", onHash);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("hashchange", onHash);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, []);
  const dashboard = hash === "#dashboard";

  return (
    <>
      {/* Stays mounted: it plays the sounds. */}
      <div className="h-full" hidden={dashboard}>
        <Timer view={view} deep={false} />
      </div>
      {dashboard && <Dashboard view={view} />}
    </>
  );
}
