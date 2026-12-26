import { useEffect, useMemo, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { api } from "../api.js";
import { useAuth } from "../auth/AuthContext.jsx";
import "./RoomflowHeader.css";

const ACTIONS = [
  { key: "task", label: "Create task", detail: "Add work to a room", admin: true },
  { key: "employee", label: "Add employee", detail: "Provision a user", admin: true },
  { key: "room", label: "Create room", detail: "Add workspace area", admin: true },
  { key: "table", label: "Add table", detail: "Add a table to a room", admin: true },
  { key: "team", label: "Create team", detail: "Organize employees", admin: true },
];

export default function RoomflowHeader({ rooms, roomId, changeRoom, roomsLoading }) {
  const { user } = useAuth();
  const navigate = useNavigate();
  const [query, setQuery] = useState("");
  const [results, setResults] = useState(null);
  const [searching, setSearching] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [action, setAction] = useState("");
  const [form, setForm] = useState({});
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  const [unread, setUnread] = useState(0);
  const headerRef = useRef(null);

  useEffect(() => {
    if (!query.trim()) {
      setResults(null);
      return undefined;
    }
    setSearching(true);
    const timer = window.setTimeout(() => {
      api("GET", `/search?q=${encodeURIComponent(query.trim())}`)
        .then(setResults)
        .catch(() => setResults(null))
        .finally(() => setSearching(false));
    }, 300);
    return () => window.clearTimeout(timer);
  }, [query]);

  useEffect(() => {
    api("GET", "/notifications")
      .then((items) => setUnread(items.filter((item) => !item[4]).length))
      .catch(() => setUnread(0));
  }, []);

  useEffect(() => {
    function close(event) {
      if (!headerRef.current?.contains(event.target)) setCreateOpen(false);
    }
    function escape(event) {
      if (event.key === "Escape") {
        setCreateOpen(false);
        setAction("");
        setQuery("");
      }
    }
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", escape);
    };
  }, []);

  const resultGroups = useMemo(() => {
    if (!results) return [];
    return [
      { label: "Employees", items: results.employees || [], path: "/users", fields: [1, 2, 3] },
      { label: "Rooms", items: results.rooms || [], path: "/rooms", fields: [1, 2] },
      { label: "Tasks", items: results.tasks || [], path: "/tasks", fields: [1, 2, 3] },
      { label: "Teams", items: results.teams || [], path: "/teams", fields: [1, 2] },
    ].filter((group) => group.items.length);
  }, [results]);

  function openCreate(nextAction) {
    setAction(nextAction);
    setCreateOpen(false);
    setForm({});
  }

  async function submitCreate(event) {
    event.preventDefault();
    setBusy(true);
    setNotice("");
    try {
      if (action === "task") {
        await api("POST", "/tasks", {
          title: form.title,
          description: form.description || "",
          room_id: form.room_id,
          assignment_type: form.assignment_type || "table",
          assigned_table_id: form.assignment_type === "seat" ? undefined : form.table_id,
          assigned_seat_id: form.assignment_type === "seat" ? form.seat_id : undefined,
          priority: form.priority || "medium",
          due_date: form.due_date || null,
        });
      } else if (action === "employee") {
        await api("POST", "/users", {
          username: form.username,
          password: form.password,
          full_name: form.full_name,
          email: form.email || null,
          department: form.department || "",
          role: form.role || "user",
        });
      } else if (action === "room") {
        await api("POST", "/rooms", { name: form.name, description: form.description || "" });
      } else if (action === "table") {
        await api("POST", `/rooms/${form.room_id}/tables`, { name: form.name });
      } else if (action === "team") {
        await api("POST", "/teams", { name: form.name, description: form.description || "" });
      }
      setNotice(`${ACTIONS.find((item) => item.key === action)?.label || "Item"} created.`);
      setAction("");
      setForm({});
      window.dispatchEvent(new Event("roomflow-refresh"));
    } catch (error) {
      setNotice(error.message || "Could not complete the action.");
    } finally {
      setBusy(false);
    }
  }

  function navigateSearch(path) {
    setQuery("");
    setResults(null);
    navigate(path);
  }

  return (
    <header className="topbar roomflow-topbar" ref={headerRef}>
      <div className="topbar-context">
        <span className="context-label">Room</span>
        <select aria-label="Select room" value={roomId} onChange={(event) => changeRoom(event.target.value)} disabled={roomsLoading || rooms.length === 0}>
          {rooms.length === 0 && <option value="">No rooms available</option>}
          {rooms.map((room) => <option key={room.id} value={room.id}>{room.name}</option>)}
        </select>
      </div>

      <div className="global-search">
        <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="m20 20-4-4" /></svg>
        <input
          aria-label="Global search"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && resultGroups[0]?.items[0]) {
              navigateSearch(resultGroups[0].path);
            }
          }}
          placeholder="Search workspace"
        />
        {query && <button className="search-clear" type="button" onClick={() => setQuery("")} aria-label="Clear search">×</button>}
        {query && (
          <div className="search-results" role="dialog" aria-label="Search results">
            {searching && <div className="search-status">Searching…</div>}
            {!searching && resultGroups.length === 0 && <div className="search-status">No results found</div>}
            {resultGroups.map((group) => (
              <section key={group.label}>
                <h3>{group.label}</h3>
                {group.items.slice(0, 5).map((item, index) => (
                  <button type="button" key={item[0] || index} onClick={() => navigateSearch(group.path)}>
                    <strong>{item[group.fields[0]] || item[1]}</strong>
                    <small>{group.fields.slice(1).map((field) => item[field]).filter(Boolean).join(" · ")}</small>
                  </button>
                ))}
              </section>
            ))}
          </div>
        )}
      </div>

      {user.role === "admin" && (
        <div className="quick-create-wrap">
          <button className="button button-primary quick-create" type="button" onClick={() => setCreateOpen((open) => !open)} aria-expanded={createOpen}>
            <span aria-hidden="true">+</span> Create
          </button>
          {createOpen && (
            <div className="quick-create-menu" role="menu">
              {ACTIONS.map((item) => (
                <button type="button" role="menuitem" key={item.key} onClick={() => openCreate(item.key)}>
                  <strong>{item.label}</strong><small>{item.detail}</small>
                </button>
              ))}
            </div>
          )}
        </div>
      )}

      <button className="notification-button" type="button" onClick={() => navigate("/notifications")} aria-label={`${unread} unread notifications`}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M18 8a6 6 0 0 0-12 0c0 7-3 7-3 9h18c0-2-3-2-3-9M10 21h4" /></svg>
        {unread > 0 && <span>{unread > 99 ? "99+" : unread}</span>}
      </button>
      <div className="topbar-user"><div className="user-avatar">{user.username.slice(0, 1).toUpperCase()}</div><div><strong>{user.username}</strong><small>{user.role === "admin" ? "Administrator" : "Team member"}</small></div></div>

      {action && (
        <div className="modal-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setAction(""); }}>
          <form className="quick-modal" onSubmit={submitCreate}>
            <div className="quick-modal-heading"><div><p className="eyebrow">QUICK CREATE</p><h2>{ACTIONS.find((item) => item.key === action)?.label}</h2></div><button type="button" onClick={() => setAction("")} aria-label="Close">×</button></div>
            {notice && <div className="alert alert-info" role="status">{notice}</div>}
            {(action === "task" || action === "employee" || action === "room" || action === "table" || action === "team") && (
              <div className="quick-modal-grid">
                {action === "employee" ? (
                  <>
                    <label>Full name<input required value={form.full_name || ""} onChange={(e) => setForm({...form, full_name:e.target.value})} /></label>
                    <label>Username<input required value={form.username || ""} onChange={(e) => setForm({...form, username:e.target.value})} /></label>
                    <label>Email<input type="email" value={form.email || ""} onChange={(e) => setForm({...form, email:e.target.value})} /></label>
                    <label>Department<input value={form.department || ""} onChange={(e) => setForm({...form, department:e.target.value})} /></label>
                    <label>Password<input type="password" required minLength="12" value={form.password || ""} onChange={(e) => setForm({...form, password:e.target.value})} /><small>12+ characters with uppercase, lowercase, and a number.</small></label>
                    <label>Role<select value={form.role || "user"} onChange={(e) => setForm({...form, role:e.target.value})}><option value="user">Regular user</option><option value="admin">Admin</option></select></label>
                  </>
                ) : (
                  <>
                    <label>{action === "task" ? "Task title" : action === "room" ? "Room name" : action === "table" ? "Table name" : "Team name"}<input required value={form.title || form.name || ""} onChange={(e) => setForm({...form, [action === "task" ? "title":"name"]:e.target.value})} /></label>
                    {(action === "task" || action === "room" || action === "team") && <label>Description<textarea value={form.description || ""} onChange={(e) => setForm({...form, description:e.target.value})} /></label>}
                    {action === "task" && <>
                      <label>Room<select required value={form.room_id || roomId} onChange={(e) => setForm({...form, room_id:e.target.value})}>{rooms.map((room) => <option key={room.id} value={room.id}>{room.name}</option>)}</select></label>
                      <label>Assignment<select value={form.assignment_type || "table"} onChange={(e) => setForm({...form, assignment_type:e.target.value})}><option value="table">Table</option><option value="seat">Seat</option></select></label>
                      <label>Priority<select value={form.priority || "medium"} onChange={(e) => setForm({...form, priority:e.target.value})}><option value="low">Low</option><option value="medium">Medium</option><option value="high">High</option><option value="urgent">Urgent</option></select></label>
                      <label>Due date<input type="date" value={form.due_date || ""} onChange={(e) => setForm({...form, due_date:e.target.value})} /></label>
                    </>}
                    {action === "table" && <label>Room<select required value={form.room_id || roomId} onChange={(e) => setForm({...form, room_id:e.target.value})}>{rooms.map((room) => <option key={room.id} value={room.id}>{room.name}</option>)}</select></label>}
                  </>
                )}
              </div>
            )}
            <div className="quick-modal-actions"><button type="button" className="button" onClick={() => setAction("")}>Cancel</button><button type="submit" className="button button-primary" disabled={busy}>{busy ? "Creating…" : "Create"}</button></div>
          </form>
        </div>
      )}
    </header>
  );
}
