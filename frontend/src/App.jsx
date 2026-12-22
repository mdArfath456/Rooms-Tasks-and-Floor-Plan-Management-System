import { useCallback, useEffect, useState } from "react";
import { api, getToken, setToken } from "./api.js";
import Login from "./components/Login.jsx";
import Kanban from "./components/Kanban.jsx";
import FloorPlan from "./components/FloorPlan.jsx";
import Admin from "./components/Admin.jsx";

export default function App() {
  const [user, setUser] = useState(null);
  const [rooms, setRooms] = useState([]);
  const [roomId, setRoomId] = useState("");
  const [view, setView] = useState("kanban");
  const [version, setVersion] = useState(0);
  const [error, setError] = useState("");

  const logout = useCallback(() => {
    setToken(null);
    setUser(null);
    setRooms([]);
    setRoomId("");
    setView("kanban");
  }, []);

  const loadRooms = useCallback(async () => {
    const list = await api("GET", "/me/rooms");
    setRooms(list);
    setRoomId((current) => (list.some((r) => r.id === current) ? current : list[0]?.id || ""));
  }, []);

  useEffect(() => {
    if (!getToken()) return;
    api("GET", "/me")
      .then((me) => {
        setUser(me);
        return loadRooms();
      })
      .catch(logout);
  }, [loadRooms, logout]);

  const refresh = useCallback(() => {
    setVersion((v) => v + 1);
    loadRooms().catch((e) => setError(e.message));
  }, [loadRooms]);

  async function handleLogin(username, password) {
    const result = await api("POST", "/auth/login", { username, password });
    setToken(result.token);
    setUser(await api("GET", "/me"));
    await loadRooms();
  }

  if (!user) return <Login onLogin={handleLogin} />;

  const isAdmin = user.role === "admin";
  const views = ["kanban", "floor", ...(isAdmin ? ["admin"] : [])];
  const labels = { kanban: "Kanban", floor: "Floor plan", admin: "Admin" };

  return (
    <div className="app">
      <header className="topbar">
        <h1>Rust Rooms</h1>
        <label className="room-picker">
          Room
          <select value={roomId} onChange={(e) => setRoomId(e.target.value)}>
            {rooms.length === 0 && <option value="">No rooms</option>}
            {rooms.map((r) => (
              <option key={r.id} value={r.id}>{r.name}</option>
            ))}
          </select>
        </label>
        <nav aria-label="Views">
          {views.map((v) => (
            <button key={v} className={view === v ? "tab active" : "tab"} onClick={() => setView(v)}>
              {labels[v]}
            </button>
          ))}
        </nav>
        <div className="who">
          <span>{user.username} <small>({user.role})</small></span>
          <button onClick={logout}>Log out</button>
        </div>
      </header>

      {error && (
        <p className="error" role="alert">
          {error} <button onClick={() => setError("")}>Dismiss</button>
        </p>
      )}

      <main>
        {!roomId && view !== "admin" && <p>No room available for your account yet.</p>}
        {roomId && view === "kanban" && (
          <Kanban roomId={roomId} version={version} onChanged={refresh} />
        )}
        {roomId && view === "floor" && <FloorPlan roomId={roomId} version={version} />}
        {view === "admin" && (
          <Admin roomId={roomId} version={version} onChanged={refresh} />
        )}
      </main>
    </div>
  );
}
