import { useState } from "react";
import { History } from "./screens/History";
import { NewCommitment } from "./screens/NewCommitment";
import { SettingsScreen } from "./screens/Settings";
import { Today } from "./screens/Today";
import "./styles.css";

type Screen = "today" | "new" | "history" | "settings";

function App() {
  const [screen, setScreen] = useState<Screen>("today");
  const [todayKey, setTodayKey] = useState(0);

  return (
    <div className="shell">
      <header>
        <p className="brand">You Shall Not Code</p>
        <nav>
          <button className={screen === "today" ? "on" : ""} onClick={() => setScreen("today")}>
            Today
          </button>
          <button className={screen === "new" ? "on" : ""} onClick={() => setScreen("new")}>
            New
          </button>
          <button className={screen === "history" ? "on" : ""} onClick={() => setScreen("history")}>
            History
          </button>
          <button
            className={screen === "settings" ? "on" : ""}
            onClick={() => setScreen("settings")}
          >
            Settings
          </button>
        </nav>
      </header>
      <main>
        {screen === "today" && <Today key={todayKey} />}
        {screen === "new" && (
          <NewCommitment
            onCreated={() => {
              setTodayKey((n) => n + 1);
              setScreen("today");
            }}
          />
        )}
        {screen === "history" && <History />}
        {screen === "settings" && <SettingsScreen />}
      </main>
    </div>
  );
}

export default App;
