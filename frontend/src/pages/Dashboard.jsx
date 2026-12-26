import { useEffect, useMemo, useState } from "react";
import { Link, useOutletContext } from "react-router-dom";
import { api } from "../api.js";
import { useAuth } from "../auth/AuthContext.jsx";
import LoadingState from "../components/LoadingState.jsx";
import StatusBadge from "../components/StatusBadge.jsx";
import { getErrorMessage, summarizeTasks } from "../utils.js";
import "./Dashboard.css";

export default function Dashboard() {
  const { user } = useAuth();
  const { rooms, roomId, version } = useOutletContext();
  const [tasks, setTasks] = useState([]);
  const [users, setUsers] = useState([]);
  const [seatLabel, setSeatLabel] = useState("");
  const [analytics, setAnalytics] = useState(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");

  useEffect(() => {
    let active = true;
    setLoading(true);
    const requests = [api("GET", "/me/tasks")];
    if (user.role === "admin") requests.push(api("GET", "/users"));
    Promise.all(requests)
      .then(([taskList, userList = []]) => {
        if (!active) return;
        setTasks(taskList);
        setUsers(userList);
        setError("");
      })
      .catch((requestError) => { if (active) setError(getErrorMessage(requestError)); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [user.role, version]);

  useEffect(() => {
    if (user.role !== "admin") return undefined;
    let active = true;
    api("GET", "/analytics")
      .then((data) => { if (active) setAnalytics(data); })
      .catch((requestError) => { if (active) setError(getErrorMessage(requestError)); });
    return () => { active = false; };
  }, [user.role, version]);

  useEffect(() => {
    if (user.role !== "user" || !roomId || !user.assigned_seat_id) {
      setSeatLabel("");
      return;
    }
    let active = true;
    api("GET", `/rooms/${roomId}/floor-plan`)
      .then((plan) => {
        if (!active) return;
        const table = plan.tables.find((item) => item.seats.some((seat) => seat.id === user.assigned_seat_id));
        const seat = table?.seats.find((item) => item.id === user.assigned_seat_id);
        setSeatLabel(seat ? `${plan.room_name} · ${table.name} · ${seat.name}` : "");
      })
      .catch((requestError) => { if (active) setError(getErrorMessage(requestError)); });
    return () => { active = false; };
  }, [roomId, user.assigned_seat_id, user.role, version]);

  const summary = useMemo(() => summarizeTasks(tasks), [tasks]);
  const recentTasks = tasks.slice(0, 5);

  if (loading) return <LoadingState label="Loading your dashboard..." />;

  return (
    <div className="page-stack">
      <div className="page-heading">
        <div>
          <p className="eyebrow">OVERVIEW</p>
          <h1>{user.role === "admin" ? "Admin dashboard" : "Your workspace"}</h1>
          <p className="page-subtitle">{user.role === "admin" ? "A live overview of rooms, people, and team work." : "A quick look at the work assigned to you."}</p>
        </div>
        <Link className="button button-primary" to={user.role === "admin" ? "/tasks" : "/my-tasks"}>
          {user.role === "admin" ? "Manage tasks" : "View my tasks"}
        </Link>
      </div>

      {error && <div className="alert alert-error" role="alert">{error}</div>}

      {user.role === "admin" ? (
        <section className="stat-grid" aria-label="Workspace statistics">
          <StatCard label="Total rooms" value={analytics?.rooms ?? rooms.length} detail="Available in your workspace" icon="R" />
          <StatCard label="Occupied seats" value={analytics?.occupied_seats ?? 0} detail={`${analytics?.available_seats ?? 0} seats available`} icon="U" />
          <StatCard label="Total tasks" value={analytics?.tasks?.total ?? summary.total} detail={`${analytics?.tasks?.done ?? summary.done} completed`} icon="T" />
          <StatCard label="Overdue" value={analytics?.tasks?.overdue ?? 0} detail={`${analytics?.tasks?.in_progress ?? summary.in_progress} currently in progress`} icon="↗" />
        </section>
      ) : (
        <section className="stat-grid user-stat-grid" aria-label="Your task statistics">
          <StatCard label="Assigned tasks" value={summary.total} detail={seatLabel || "Your current assignment"} icon="T" />
          <StatCard label="To do" value={summary.todo} detail="Ready when you are" icon="○" />
          <StatCard label="In progress" value={summary.in_progress} detail="Currently underway" icon="↗" />
          <StatCard label="Completed" value={summary.done} detail="Tasks marked done" icon="✓" />
        </section>
      )}

      <section className="dashboard-lower">
        <div className="panel recent-panel">
          <div className="panel-heading">
            <div><h2>{user.role === "admin" ? "Recent tasks" : "Your tasks"}</h2><p>Tasks visible through your workspace access</p></div>
            <Link className="text-link" to={user.role === "admin" ? "/tasks" : "/my-tasks"}>View all <span aria-hidden="true">→</span></Link>
          </div>
          {recentTasks.length === 0 ? (
            <EmptyMessage title="No tasks yet" detail={user.role === "admin" ? "Create a task to get your team started." : "Tasks assigned to your seat will appear here."} />
          ) : (
            <ul className="recent-task-list">
              {recentTasks.map((task) => (
                <li key={task.id}>
                  <Link className="recent-task-title" to={`/tasks/${task.id}`}>{task.title}</Link>
                  <span className="recent-task-type">{task.assignment_type === "table" ? "Group task" : "Individual task"}</span>
                  <StatusBadge status={task.status} />
                </li>
              ))}
            </ul>
          )}
        </div>
        <div className="panel quick-panel">
          <div className="panel-heading"><div><h2>Quick access</h2><p>Jump into your workspace</p></div></div>
          <div className="quick-links">
            <QuickLink to="/floor-plan" title="Floor plan" detail="Explore tables and seats" />
            <QuickLink to="/kanban" title="Kanban board" detail="Track work by status" />
            {user.role === "admin" && <QuickLink to="/rooms" title="Rooms" detail="Manage room names and descriptions" />}
            {user.role === "admin" && <QuickLink to="/tables-seats" title="Tables & seats" detail="Manage the selected room layout" />}
            {user.role === "admin" && <QuickLink to="/users" title="User management" detail="Assign people to seats" />}
          </div>
        </div>
      </section>
    </div>
  );
}

function StatCard({ label, value, detail, icon }) {
  return <article className="stat-card"><span className="stat-icon">{icon}</span><p>{label}</p><strong>{value}</strong><small>{detail}</small></article>;
}

function QuickLink({ to, title, detail }) {
  return <Link className="quick-link" to={to}><span><strong>{title}</strong><small>{detail}</small></span><span className="quick-arrow" aria-hidden="true">→</span></Link>;
}

export function EmptyMessage({ title, detail }) {
  return <div className="empty-state"><span className="empty-state-mark" aria-hidden="true">—</span><strong>{title}</strong><p>{detail}</p></div>;
}
