import { useCallback, useEffect, useMemo, useState } from "react";
import {
  BrowserRouter,
  Link,
  Navigate,
  Outlet,
  Route,
  Routes,
  useLocation,
  useNavigate,
  useOutletContext,
} from "react-router-dom";
import { api } from "./api.js";
import { AuthProvider, useAuth } from "./auth/AuthContext.jsx";
import Login from "./components/Login.jsx";
import LoadingState from "./components/LoadingState.jsx";
import Kanban from "./components/Kanban.jsx";
import FloorPlan from "./components/FloorPlan.jsx";
import Dashboard from "./pages/Dashboard.jsx";
import RoomsPage from "./pages/RoomsPage.jsx";
import TasksPage from "./pages/TasksPage.jsx";
import TaskDetails from "./pages/TaskDetails.jsx";
import UsersPage from "./pages/UsersPage.jsx";
import "./styles.css";

const ADMIN_LINKS = [
  { to: "/dashboard", label: "Dashboard", icon: "dashboard" },
  { to: "/floor-plan", label: "Floor plan", icon: "floor" },
  { to: "/kanban", label: "Kanban board", icon: "kanban" },
  { to: "/rooms", label: "Rooms", icon: "rooms" },
  { to: "/tables-seats", label: "Tables & seats", icon: "floor" },
  { to: "/tasks", label: "Task management", icon: "tasks" },
  { to: "/users", label: "User management", icon: "users" },
];

const USER_LINKS = [
  { to: "/dashboard", label: "Dashboard", icon: "dashboard" },
  { to: "/floor-plan", label: "Floor plan", icon: "floor" },
  { to: "/kanban", label: "Kanban board", icon: "kanban" },
  { to: "/my-tasks", label: "My tasks", icon: "tasks" },
];

function Icon({ name }) {
  const paths = {
    dashboard: <><rect x="3" y="3" width="7" height="7" rx="1" /><rect x="14" y="3" width="7" height="5" rx="1" /><rect x="14" y="12" width="7" height="9" rx="1" /><rect x="3" y="14" width="7" height="7" rx="1" /></>,
    floor: <><path d="M3 4h18v16H3z" /><path d="M12 4v7h9M3 13h8v7M15 14h3v3h-3z" /></>,
    kanban: <><rect x="3" y="4" width="5" height="16" rx="1" /><rect x="10" y="4" width="5" height="10" rx="1" /><rect x="17" y="4" width="5" height="13" rx="1" /></>,
    rooms: <><path d="M4 21V5l8-2 8 2v16M4 10h16M9 10v4m6-4v4M9 21v-4h6v4" /></>,
    tasks: <><path d="m5 12 4 4L20 5" /><path d="M20 12v7H4V5h11" /></>,
    users: <><circle cx="9" cy="8" r="3" /><path d="M3 20v-1a6 6 0 0 1 12 0v1M16 5.5a3 3 0 0 1 0 5.8M18 14a5 5 0 0 1 3 5v1" /></>,
  };
  return <svg className="nav-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{paths[name]}</svg>;
}

function ProtectedRoute() {
  const { user, loading } = useAuth();
  const location = useLocation();
  if (loading) return <LoadingState label="Restoring your session..." />;
  if (!user) return <Navigate to="/login" state={{ from: location }} replace />;
  return <Outlet />;
}

function AdminRoute() {
  const { user } = useAuth();
  const workspace = useOutletContext();
  return user?.role === "admin" ? <Outlet context={workspace} /> : <Navigate to="/dashboard" replace />;
}

function UserRoute() {
  const { user } = useAuth();
  const workspace = useOutletContext();
  return user?.role === "user" ? <Outlet context={workspace} /> : <Navigate to="/dashboard" replace />;
}

function WorkspaceLayout() {
  const { user, logout } = useAuth();
  const navigate = useNavigate();
  const [rooms, setRooms] = useState([]);
  const [roomId, setRoomId] = useState("");
  const [roomsLoading, setRoomsLoading] = useState(true);
  const [roomError, setRoomError] = useState("");
  const [version, setVersion] = useState(0);
  const links = useMemo(() => user.role === "admin" ? ADMIN_LINKS : USER_LINKS, [user.role]);

  const loadRooms = useCallback(async () => {
    setRoomsLoading(true);
    try {
      const availableRooms = await api("GET", "/me/rooms");
      setRooms(availableRooms);
      setRoomId((current) => {
        const saved = localStorage.getItem("rooms_selected_room");
        if (availableRooms.some((room) => room.id === current)) return current;
        if (availableRooms.some((room) => room.id === saved)) return saved;
        return availableRooms[0]?.id || "";
      });
      setRoomError("");
    } catch (error) {
      setRoomError(error.message);
    } finally {
      setRoomsLoading(false);
    }
  }, []);

  useEffect(() => { loadRooms(); }, [loadRooms]);

  function changeRoom(value) {
    setRoomId(value);
    if (value) localStorage.setItem("rooms_selected_room", value);
    else localStorage.removeItem("rooms_selected_room");
  }

  const refresh = useCallback(() => {
    setVersion((current) => current + 1);
    loadRooms();
  }, [loadRooms]);

  const context = useMemo(
    () => ({ rooms, roomId, setRoomId: changeRoom, roomsLoading, roomError, refresh, version }),
    [rooms, roomId, roomsLoading, roomError, refresh, version],
  );
  const activePath = useLocation().pathname;
  const handleLogout = () => {
    logout();
    navigate("/login");
  };

  return (
    <div className="workspace">
      <aside className="sidebar">
        <Link className="sidebar-brand" to="/dashboard">
          <span className="brand-mark brand-mark-small">R</span>
          <span><strong>Rooms</strong><small>Workspace</small></span>
        </Link>
        <p className="nav-caption">WORKSPACE</p>
        <nav className="side-nav" aria-label="Main navigation">
          {links.map((link) => {
            const active = activePath === link.to || (link.to === "/tasks" && activePath.startsWith("/tasks/"));
            return (
              <Link key={link.to} className={active ? "nav-link nav-link-active" : "nav-link"} to={link.to}>
                <Icon name={link.icon} />{link.label}
              </Link>
            );
          })}
        </nav>
        <div className="sidebar-footer">
          <div className="user-avatar">{user.username.slice(0, 1).toUpperCase()}</div>
          <div className="sidebar-user"><strong>{user.username}</strong><small>{user.role === "admin" ? "Administrator" : "Team member"}</small></div>
          <button className="icon-button logout-button" onClick={handleLogout} aria-label="Log out" title="Log out">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M10 17l5-5-5-5M15 12H3M12 3h7a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-7" /></svg>
          </button>
        </div>
      </aside>
      <div className="workspace-main">
        <header className="topbar">
          <div className="mobile-brand"><span className="brand-mark brand-mark-small">R</span><strong>Rooms</strong></div>
          <div className="topbar-context">
            <span className="context-label">Current room</span>
            <select
              aria-label="Select room"
              value={roomId}
              onChange={(event) => changeRoom(event.target.value)}
              disabled={roomsLoading || rooms.length === 0}
            >
              {rooms.length === 0 && <option value="">No rooms available</option>}
              {rooms.map((room) => <option key={room.id} value={room.id}>{room.name}</option>)}
            </select>
          </div>
          <div className="topbar-user">
            <div className="user-avatar">{user.username.slice(0, 1).toUpperCase()}</div>
            <div><strong>{user.username}</strong><small>{user.role === "admin" ? "Administrator" : "Team member"}</small></div>
          </div>
          <button className="icon-button mobile-logout" onClick={handleLogout} aria-label="Log out" title="Log out">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M10 17l5-5-5-5M15 12H3M12 3h7a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-7" /></svg>
          </button>
        </header>
        <nav className="mobile-nav" aria-label="Mobile navigation">
          {links.map((link) => <Link key={link.to} className={activePath === link.to ? "mobile-nav-active" : ""} to={link.to}>{link.label}</Link>)}
        </nav>
        {roomError && <div className="content-alert alert alert-error" role="alert">{roomError}</div>}
        <main className="page-content">
          <Outlet context={context} />
        </main>
      </div>
    </div>
  );
}

function RoutedApp() {
  const { loading } = useAuth();
  if (loading) return <LoadingState label="Restoring your session..." />;
  return (
    <Routes>
      <Route path="/login" element={<Login />} />
      <Route element={<ProtectedRoute />}>
        <Route element={<WorkspaceLayout />}>
          <Route index element={<Navigate to="/dashboard" replace />} />
          <Route path="dashboard" element={<Dashboard />} />
          <Route path="floor-plan" element={<FloorPlan />} />
          <Route path="kanban" element={<Kanban />} />
          <Route path="tasks/:taskId" element={<TaskDetails />} />
          <Route element={<UserRoute />}>
            <Route path="my-tasks" element={<TasksPage personal />} />
          </Route>
          <Route element={<AdminRoute />}>
            <Route path="rooms" element={<RoomsPage />} />
            <Route path="tables-seats" element={<RoomsPage seatingOnly />} />
            <Route path="tasks" element={<TasksPage />} />
            <Route path="users" element={<UsersPage />} />
          </Route>
        </Route>
      </Route>
      <Route path="*" element={<Navigate to={loading ? "/login" : "/dashboard"} replace />} />
    </Routes>
  );
}

export default function App() {
  return (
    <BrowserRouter>
      <AuthProvider>
        <RoutedApp />
      </AuthProvider>
    </BrowserRouter>
  );
}
